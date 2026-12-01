//! Moving a save to another device on the same network: one launcher sends, showing a 6-digit code; the other
//! receives with that code and asks before replacing its save (which is backed up first, as an import is).
//!
//! The receiver finds the sender by a broadcast on UDP port [`DISCOVERY`] (`OCATSAVE1? <code>`), which the sender
//! answers with its TCP port (`OCATSAVE1! <port> <device>`); where the network drops broadcasts, the address the
//! sender shows can be typed instead. Over TCP the receiver sends `OCATSAVE1 <code>` and gets `OK <length> <device>`
//! and the save, or `NO`. An offer ends once sent, after five minutes, after five wrong codes, or when cancelled.
//! Devices name themselves only by kind ("Windows PC"), never by their host name.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::{
        atomic::{AtomicBool, Ordering},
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

struct Sending {
    state: Mutex<SendState>,
    stop: AtomicBool,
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
    let code = new_code();
    let sending = Arc::new(Sending {
        state: Mutex::new(SendState::Waiting),
        stop: AtomicBool::new(false),
    });
    *SENDING.lock().unwrap_or_else(|e| e.into_inner()) = Some(sending.clone());

    let offered = code.clone();
    std::thread::spawn(move || {
        let end = serve(&offered, &save, port, &listener, discovery.as_ref(), &sending.stop);
        *sending.state.lock().unwrap_or_else(|e| e.into_inner()) = end;
    });
    Ok(Offer {
        code,
        port,
        address: local_ip().map(|ip| SocketAddr::new(ip, port).to_string()),
    })
}

fn serve(
    code: &str,
    save: &[u8],
    port: u16,
    listener: &TcpListener,
    discovery: Option<&UdpSocket>,
    stop: &AtomicBool,
) -> SendState {
    let until = Instant::now() + OFFER_TIME;
    let mut wrong = 0;
    let mut buf = [0u8; 64];
    loop {
        if stop.load(Ordering::Relaxed) {
            return SendState::Stopped;
        }
        if Instant::now() > until {
            return SendState::Expired;
        }
        match discovery {
            Some(socket) => {
                if let Ok((n, from)) = socket.recv_from(&mut buf) {
                    if buf[..n] == *format!("{MAGIC}? {code}").as_bytes() {
                        let _ = socket.send_to(format!("{MAGIC}! {port} {}", device()).as_bytes(), from);
                    }
                }
            }
            None => std::thread::sleep(Duration::from_millis(100)),
        }
        let Ok((stream, _)) = listener.accept() else {
            continue;
        };
        match answer(stream, code, save) {
            Ok(true) => return SendState::Sent,
            Ok(false) => {
                wrong += 1;
                if wrong >= WRONG_CODES {
                    return SendState::Refused;
                }
            }
            Err(_) => {}
        }
    }
}

/// One receiver: the save for the right code (true), `NO` for a wrong one (false)
fn answer(stream: TcpStream, code: &str, save: &[u8]) -> std::io::Result<bool> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut line = String::new();
    BufReader::new(stream.try_clone()?.take(64)).read_line(&mut line)?;
    let mut stream = stream;
    if line.trim_end() != format!("{MAGIC} {code}") {
        // counted even when the peer is already gone, so guesses cannot dodge the limit by hanging up
        let _ = stream.write_all(b"NO\n");
        return Ok(false);
    }
    stream.write_all(format!("OK {} {}\n", save.len(), device()).as_bytes())?;
    stream.write_all(save)?;
    stream.flush()?;
    Ok(true)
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
    let address = match address.map(str::trim).filter(|a| !a.is_empty()) {
        Some(typed) => typed
            .parse::<SocketAddr>()
            .map_err(|_| "Enter the address as the other device shows it, with the number after the colon.")?,
        None => find(&code)?,
    };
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
    let summary = saves::summary(&save).ok_or("That is not a save the game can read.")?;
    *RECEIVED.lock().unwrap_or_else(|e| e.into_inner()) = Some(save);
    Ok(Received { from: from.to_string(), summary })
}

/// The device sending `code` on this network
fn find(code: &str) -> Result<SocketAddr, String> {
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    socket.set_broadcast(true).map_err(|e| e.to_string())?;
    socket.set_read_timeout(Some(Duration::from_millis(500))).map_err(|e| e.to_string())?;
    let ask = format!("{MAGIC}? {code}");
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
                return Ok(SocketAddr::new(from.ip(), port));
            }
        }
    }
    Err("No device is sending with that code here. Check both are on the same network, or enter the address the \
         other device shows."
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
        assert_eq!(take_received(), Some(save()));
        assert_eq!(take_received(), None);
        wait_for(SendState::Sent);

        // a new offer, found by the broadcast's loopback copy, then cancelled
        let offer = send(save()).unwrap();
        assert!(receive(&offer.code, None).is_ok());
        let offer = send(save()).unwrap();
        stop();
        wait_for(SendState::Stopped);
        assert!(receive(&offer.code, Some(&format!("127.0.0.1:{}", offer.port))).is_err());
    }
}
