//! Moving a save to another device on the same network: one launcher sends, showing a 6-digit code; the other
//! receives with that code and asks before replacing its save (which is backed up first, as an import is).
//!
//! The receiver finds senders by a broadcast on UDP port [`DISCOVERY`] (`OCATSAVE1?`), which each sender answers
//! with its TCP port (`OCATSAVE1! <port> <device>`); where the network drops broadcasts, the address the sender shows
//! can be typed instead. The code is never broadcast: over TCP, to each sender that answered, the receiver sends
//! `OCATSAVE1 <code>` and gets `OK <length> <device>` and the save, or `NO`. Senders answer the older query
//! `OCATSAVE1? <code>` (launchers up to 1.2.2) the same way, whatever its code. An offer ends once sent, after five minutes,
//! after five wrong codes, or when cancelled. Devices name themselves only by kind ("Windows PC"), never by their
//! host name, and a name the receiver does not know is shown as "other device".
//!
//! shortcut: a 6-digit code with no key exchange keeps out other people's guesses, not someone on the network who
//! answers the broadcast first; the player's own yes before the save is replaced is what guards that. A real pairing
//! (a PAKE such as SPAKE2) is the upgrade, if transfers ever leave the home network.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

use serde::Serialize;

use crate::saves;

/// The UDP port a sender listens on for receivers looking for it
pub const DISCOVERY: u16 = 47913;
const MAGIC: &str = "OCATSAVE1";
/// A save is about 15 KB; anything far larger is not one
const MAX_SAVE: usize = 1 << 20;
const OFFER_TIME: Duration = Duration::from_secs(5 * 60);
const WRONG_CODES: u32 = 5;
/// How long a receiver has, in all, to send its code line, however slowly it comes
const CODE_TIME: Duration = Duration::from_secs(3);
/// Receivers answered at once; more are turned away until one is done
const MAX_OPEN: usize = 8;

fn device() -> &'static str {
    match std::env::consts::OS {
        "windows" => "Windows PC",
        "android" => "Android device",
        "macos" => "Mac",
        "ios" => "iPhone or iPad",
        _ => "Linux PC",
    }
}

fn new_code() -> String {
    use std::hash::{BuildHasher, Hasher};
    // RandomState is keyed from the system's randomness
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
    format!("{:06}", hasher.finish() % 1_000_000)
}

/// This device's address on the local network: the one a route outwards would leave from (nothing is sent)
fn local_ip() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    Some(socket.local_addr().ok()?.ip()).filter(|ip| !ip.is_unspecified())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SendState {
    Waiting,
    Sent,
    /// Five minutes passed
    Expired,
    /// Too many wrong codes
    Refused,
    Stopped,
}

#[derive(Serialize)]
pub struct Offer {
    pub code: String,
    pub port: u16,
    /// `192.168.1.20:52341`, for typing in where broadcasts do not get through
    pub address: Option<String>,
}

/// An offer: what its loop and the threads answering its receivers share
struct Sending {
    state: Mutex<SendState>,
    stop: AtomicBool,
    code: String,
    save: Vec<u8>,
    /// A receiver gave the right code: the save goes to it alone
    claimed: AtomicBool,
    sent: AtomicBool,
    wrong: AtomicU32,
    /// Receivers being answered, each on a thread of its own
    open: AtomicUsize,
}

static SENDING: Mutex<Option<Arc<Sending>>> = Mutex::new(None);

/// Offers `save` until it is fetched with the code, the time runs out or [`stop`]
pub fn send(save: Vec<u8>) -> Result<Offer, String> {
    // the last offer lets go of the discovery port within its loop's tenth of a second
    stop();
    let until = Instant::now() + Duration::from_millis(500);
    while state() == Some(SendState::Waiting) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    let listener = TcpListener::bind("0.0.0.0:0").map_err(|e| format!("Cannot start sending: {e}"))?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    // without it receivers must type the address in; another launcher sending on this device holds the port
    let discovery = UdpSocket::bind(("0.0.0.0", DISCOVERY)).ok();
    if let Some(socket) = &discovery {
        socket.set_read_timeout(Some(Duration::from_millis(100))).map_err(|e| e.to_string())?;
    }
    let sending = Arc::new(Sending {
        state: Mutex::new(SendState::Waiting),
        stop: AtomicBool::new(false),
        code: new_code(),
        save,
        claimed: AtomicBool::new(false),
        sent: AtomicBool::new(false),
        wrong: AtomicU32::new(0),
        open: AtomicUsize::new(0),
    });
    *SENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(sending.clone());

    let code = sending.code.clone();
    std::thread::spawn(move || {
        let end = serve(&sending, port, &listener, discovery.as_ref());
        // a receiver still giving its code after an expiry or refusal gets nothing (one already sending finishes)
        sending.stop.store(true, Ordering::Relaxed);
        // the ports are let go before the end shows, so a new offer waiting on it can take the discovery port
        drop((listener, discovery));
        *sending.state.lock().unwrap_or_else(|e| e.into_inner()) = end;
    });
    Ok(Offer {
        code,
        port,
        address: local_ip().map(|ip| SocketAddr::new(ip, port).to_string()),
    })
}

/// The offer's loop: answers broadcasts, and hands each receiver to a thread of its own, so a slow one holds up
/// neither Stop nor the others
fn serve(
    sending: &Arc<Sending>,
    port: u16,
    listener: &TcpListener,
    discovery: Option<&UdpSocket>,
) -> SendState {
    let until = Instant::now() + OFFER_TIME;
    let mut buf = [0u8; 64];
    loop {
        if sending.stop.load(Ordering::Relaxed) {
            return SendState::Stopped;
        }
        if sending.sent.load(Ordering::Relaxed) {
            return SendState::Sent;
        }
        if sending.wrong.load(Ordering::Relaxed) >= WRONG_CODES {
            return SendState::Refused;
        }
        // a save already on its way is let finish
        if Instant::now() > until && !sending.claimed.load(Ordering::Relaxed) {
            return SendState::Expired;
        }
        match discovery {
            Some(socket) => {
                if let Ok((n, from)) = socket.recv_from(&mut buf) {
                    // any query is answered alike, with a code or not: a reply only for the right code would let
                    // someone on the network find it by asking for each in turn
                    if buf[..n].starts_with(format!("{MAGIC}?").as_bytes()) {
                        let _ = socket.send_to(format!("{MAGIC}! {port} {}", device()).as_bytes(), from);
                    }
                }
            }
            None => std::thread::sleep(Duration::from_millis(100)),
        }
        let Ok((stream, _)) = listener.accept() else {
            continue;
        };
        // a flood of connections is turned away rather than given a thread each
        if sending.open.fetch_add(1, Ordering::Relaxed) >= MAX_OPEN {
            sending.open.fetch_sub(1, Ordering::Relaxed);
            continue;
        }
        let sending = sending.clone();
        std::thread::spawn(move || {
            let _ = answer(&sending, stream);
            sending.open.fetch_sub(1, Ordering::Relaxed);
        });
    }
}

/// The receiver's first line, given at most [`CODE_TIME`] in all
fn read_code(stream: &mut TcpStream) -> std::io::Result<String> {
    let until = Instant::now() + CODE_TIME;
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    while line.len() < 64 {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        stream.set_read_timeout(Some(left))?;
        if stream.read(&mut byte)? == 0 || byte[0] == b'\n' {
            break;
        }
        line.push(byte[0]);
    }
    Ok(String::from_utf8_lossy(&line).into_owned())
}

/// One receiver: the save for the right code, while the offer stands and no other receiver has it; `NO` otherwise
fn answer(sending: &Sending, mut stream: TcpStream) -> std::io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let line = read_code(&mut stream)?;
    if line.trim_end() != format!("{MAGIC} {}", sending.code) {
        // counted even when the peer is already gone, so guesses cannot dodge the limit by hanging up
        sending.wrong.fetch_add(1, Ordering::Relaxed);
        let _ = stream.write_all(b"NO\n");
        return Ok(());
    }
    if sending.stop.load(Ordering::Relaxed) || sending.claimed.swap(true, Ordering::Relaxed) {
        return stream.write_all(b"NO\n");
    }
    let sent = (|| {
        stream.write_all(format!("OK {} {}\n", sending.save.len(), device()).as_bytes())?;
        stream.write_all(&sending.save)?;
        stream.flush()
    })();
    match sent {
        Ok(()) => sending.sent.store(true, Ordering::Relaxed),
        // the receiver went away: the save is free for another try with the code
        Err(_) => sending.claimed.store(false, Ordering::Relaxed),
    }
    sent
}

/// Where the last offer stands; `None` when there was none
pub fn state() -> Option<SendState> {
    let sending = SENDING.lock().unwrap_or_else(|e| e.into_inner());
    sending.as_ref().map(|s| *s.state.lock().unwrap_or_else(|e| e.into_inner()))
}

pub fn stop() {
    if let Some(sending) = SENDING.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        sending.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Serialize)]
pub struct Received {
    /// The kind of device it came from
    pub from: String,
    pub summary: saves::Summary,
}

/// The save received last, kept until the player accepts it (or receives another)
static RECEIVED: Mutex<Option<Vec<u8>>> = Mutex::new(None);

/// Fetches the save offered with `code`, from `address` (`host:port`, as the sender shows it) or, without one, from
/// the device that answers a broadcast for the code
pub fn receive(code: &str, address: Option<&str>) -> Result<Received, String> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Err("The code has 6 digits.".into());
    }
    let addresses = match address.map(str::trim).filter(|a| !a.is_empty()) {
        Some(typed) => vec![typed.parse::<SocketAddr>().map_err(
            |_| "Enter the address as the other device shows it, with the number after the colon.",
        )?],
        None => find()?,
    };
    // each device sending here is asked in turn, for 30 seconds at most; the one whose code it is answers OK
    let until = Instant::now() + Duration::from_secs(30);
    let mut last = Err(String::new());
    for address in addresses {
        last = fetch(&code, address);
        if last.is_ok() || Instant::now() > until {
            break;
        }
    }
    let (save, from) = last?;
    let summary = saves::summary(&save).ok_or("That is not a save the game can read.")?;
    *RECEIVED.lock().unwrap_or_else(|e| e.into_inner()) = Some(save);
    Ok(Received { from, summary })
}

/// A device's kind as this launcher names it: what another device sent is shown to the player, so only a known name
fn known_device(name: &str) -> String {
    let known = [
        "Windows PC",
        "Android device",
        "Mac",
        "iPhone or iPad",
        "Linux PC",
    ];
    known
        .iter()
        .find(|&&k| k == name)
        .unwrap_or(&"other device")
        .to_string()
}

/// The save the device at `address` offers with `code`, and that device's kind
fn fetch(code: &str, address: SocketAddr) -> Result<(Vec<u8>, String), String> {
    let unreachable = |_| "The other device cannot be reached. Check it is still sending.".to_string();
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(5)).map_err(unreachable)?;
    stream.set_read_timeout(Some(Duration::from_secs(10))).map_err(|e| e.to_string())?;
    stream.write_all(format!("{MAGIC} {code}\n").as_bytes()).map_err(unreachable)?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.by_ref().take(128).read_line(&mut line).map_err(unreachable)?;
    let header = line.trim_end();
    let Some((len, from)) = header.strip_prefix("OK ").and_then(|rest| rest.split_once(' ')) else {
        return Err("The code is wrong, or that device stopped sending.".into());
    };
    let len: usize = len.parse().map_err(|_| "That device sent something else than a save.")?;
    if len > MAX_SAVE {
        return Err("That device sent something else than a save.".into());
    }
    let mut save = vec![0; len];
    reader.read_exact(&mut save).map_err(unreachable)?;
    Ok((save, known_device(from)))
}

/// The devices sending on this network: all that answer within the first half second anyone does
fn find() -> Result<Vec<SocketAddr>, String> {
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    socket.set_broadcast(true).map_err(|e| e.to_string())?;
    socket.set_read_timeout(Some(Duration::from_millis(500))).map_err(|e| e.to_string())?;
    let ask = format!("{MAGIC}?");
    let mut found = Vec::new();
    let mut buf = [0u8; 128];
    for _ in 0..6 {
        let _ = socket.send_to(ask.as_bytes(), (Ipv4Addr::BROADCAST, DISCOVERY));
        // and this device itself, for a second launcher here (broadcasts do not always come back)
        let _ = socket.send_to(ask.as_bytes(), (Ipv4Addr::LOCALHOST, DISCOVERY));
        let until = Instant::now() + Duration::from_millis(500);
        while Instant::now() < until {
            // not `break`: on Windows the port-unreachable from the loopback copy fails the next receive at once
            let Ok((n, from)) = socket.recv_from(&mut buf) else {
                continue;
            };
            let reply = String::from_utf8_lossy(&buf[..n]);
            let port = reply
                .strip_prefix(&format!("{MAGIC}! "))
                .and_then(|rest| rest.split(' ').next())
                .and_then(|port| port.parse().ok());
            if let Some(port) = port {
                let address = SocketAddr::new(from.ip(), port);
                // a few at most: a flood of answers (not all senders) would hold the receiver up
                if !found.contains(&address) && found.len() < 8 {
                    found.push(address);
                }
            }
        }
        if !found.is_empty() {
            return Ok(found);
        }
    }
    Err("No device is sending here. Check both are on the same network, or enter the address the other device \
         shows."
        .into())
}

/// The save received last, once (the player accepted it)
pub fn take_received() -> Option<Vec<u8>> {
    RECEIVED.lock().unwrap_or_else(|e| e.into_inner()).take()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Vec<u8> {
        shin_core::format::save::SaveData::new().encode()
    }

    fn wait_for(state: SendState) {
        let until = Instant::now() + Duration::from_secs(5);
        while super::state() != Some(state) {
            assert!(Instant::now() < until, "still {:?}", super::state());
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    // one test, since an offer is global
    #[test]
    fn sends_with_the_right_code_only() {
        let offer = send(save()).unwrap();
        let here = format!("127.0.0.1:{}", offer.port);

        let wrong = if offer.code == "000000" { "000001" } else { "000000" };
        assert!(receive(wrong, Some(&here)).is_err());
        assert!(receive("12345", Some(&here)).is_err());
        assert_eq!(state(), Some(SendState::Waiting));

        let received = receive(&offer.code, Some(&here)).unwrap();
        assert_eq!(received.from, device());
        assert_eq!(known_device("<b>evil</b>"), "other device");
        assert_eq!(take_received(), Some(save()));
        assert_eq!(take_received(), None);
        wait_for(SendState::Sent);

        // a new offer, found by the broadcast's loopback copy, then cancelled
        let offer = send(save()).unwrap();
        // the query of launchers up to 1.2.2, with a code in it, is answered whatever the code, so asking cannot
        // find it out
        let old = UdpSocket::bind("127.0.0.1:0").unwrap();
        old.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        old.send_to(
            format!("{MAGIC}? {wrong}").as_bytes(),
            ("127.0.0.1", DISCOVERY),
        )
        .unwrap();
        let mut reply = [0u8; 128];
        let n = old.recv(&mut reply).unwrap();
        assert!(reply[..n].starts_with(format!("{MAGIC}! {} ", offer.port).as_bytes()));
        assert!(receive(&offer.code, None).is_ok());
        let offer = send(save()).unwrap();
        stop();
        wait_for(SendState::Stopped);
        assert!(receive(&offer.code, Some(&format!("127.0.0.1:{}", offer.port))).is_err());

        // a receiver that never finishes its code holds up neither the right one nor Stop
        let offer = send(save()).unwrap();
        let here = format!("127.0.0.1:{}", offer.port);
        let mut slow = TcpStream::connect(&here).unwrap();
        slow.write_all(b"OCAT").unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let started = Instant::now();
        assert!(receive(&offer.code, Some(&here)).is_ok());
        assert!(started.elapsed() < Duration::from_secs(2));
        wait_for(SendState::Sent);

        // and the right code sent after Stop, on a connection made before it, gets nothing
        let offer = send(save()).unwrap();
        let mut late = TcpStream::connect(("127.0.0.1", offer.port)).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        stop();
        wait_for(SendState::Stopped);
        late.write_all(format!("{MAGIC} {}\n", offer.code).as_bytes()).unwrap();
        let mut reply = String::new();
        BufReader::new(late).read_line(&mut reply).unwrap();
        assert_eq!(reply, "NO\n");
        drop(slow);
    }
}
