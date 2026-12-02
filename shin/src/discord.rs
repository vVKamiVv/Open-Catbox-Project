//! Discord Rich Presence (port-only): shows on the player's Discord profile what they are playing, the piece and the
//! chapter as the save slots name them (`SAVEINFO`), and for how long. It talks to the Discord app on the same
//! computer through its local IPC socket (`\\.\pipe\discord-ipc-N` on Windows, `discord-ipc-N` in the runtime or
//! temporary folder elsewhere, including Flatpak's and Snap's), on a thread of its own so the game never waits on
//! it. Without Discord nothing happens; it tries again every 15 seconds. The Advanced tab's "Discord status" turns it off.
//!
//! The protocol: frames of a little-endian opcode and length, then JSON. A handshake (opcode 0) with the application
//! id, then `SET_ACTIVITY` commands (opcode 1), each answered by Discord; opcode 2 closes, 3 is a ping to answer
//! with 4.

use std::{
    io::{self, Read, Write},
    sync::mpsc::{self, RecvTimeoutError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};
use tracing::{debug, info};

/// The Discord application named on the profile ("Playing …"), whose art assets hold `logo`
const CLIENT_ID: &str = "1576283037090586906";
/// The profile's button
const REPO: &str = "https://github.com/vVKamiVv/Open-Catbox-Project";
const RETRY: Duration = Duration::from_secs(15);
/// Discord's limit for the two lines
const MAX_CHARS: usize = 128;

/// What the profile shows: two lines under the application's name
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub details: String,
    pub state: String,
}

impl Activity {
    /// Both lines as one (RecompLauncher's "now playing")
    pub fn text(&self) -> String {
        if self.state.is_empty() {
            self.details.clone()
        } else {
            format!("{} - {}", self.details, self.state)
        }
    }
}

/// The game's side: hands changes to the thread
pub struct Presence {
    tx: Option<mpsc::Sender<Option<Activity>>>,
    last: Option<Activity>,
    checked: Option<Instant>,
}

impl Presence {
    pub fn start() -> Self {
        let mut presence = Self {
            tx: None,
            last: None,
            checked: None,
        };
        if CLIENT_ID.is_empty() {
            return presence;
        }
        let (tx, rx) = mpsc::channel();
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let spawned = std::thread::Builder::new()
            .name("discord".into())
            .spawn(move || run(rx, CLIENT_ID, started, connect));
        presence.tx = spawned.is_ok().then_some(tx);
        presence
    }

    /// Asks `activity` for what to show at most once a second, as it is called every frame
    pub fn update(&mut self, activity: impl FnOnce() -> Option<Activity>) {
        if self
            .checked
            .is_some_and(|t| t.elapsed() < Duration::from_secs(1))
        {
            return;
        }
        self.checked = Some(Instant::now());
        self.set(activity());
    }

    /// Shows `activity`, or nothing with `None`; repeats are not sent
    fn set(&mut self, activity: Option<Activity>) {
        if self.last != activity {
            self.last = activity.clone();
            if let Some(tx) = &self.tx {
                let _ = tx.send(activity);
            }
        }
    }
}

trait Pipe: Read + Write + Send {}
impl<T: Read + Write + Send + ?Sized> Pipe for T {}

fn run<P: Pipe>(
    rx: mpsc::Receiver<Option<Activity>>,
    client_id: &str,
    started: u64,
    connect: impl Fn(&str) -> io::Result<P>,
) {
    let mut wanted = None;
    let mut pipe: Option<P> = None;
    let mut nonce = 0u64;
    loop {
        let changed = match rx.recv_timeout(RETRY) {
            Ok(activity) => {
                // only the latest matters
                wanted = rx.try_iter().last().unwrap_or(activity);
                true
            }
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if wanted.is_none() && pipe.is_none() {
            continue;
        }
        if pipe.is_none() {
            match connect(client_id) {
                Ok(p) => {
                    info!("Connected to Discord");
                    pipe = Some(p);
                }
                Err(e) => {
                    debug!("Discord is not reachable: {e}");
                    continue;
                }
            }
        } else if !changed {
            continue;
        }
        nonce += 1;
        let result = set_activity(pipe.as_mut().unwrap(), wanted.as_ref(), started, nonce);
        if let Err(e) = result {
            debug!("Lost Discord: {e}");
            pipe = None;
        } else if wanted.is_none() {
            // turned off: the status is cleared and the connection closed
            pipe = None;
        }
    }
}

fn connect(client_id: &str) -> io::Result<Box<dyn Pipe>> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "no Discord socket");
    for path in socket_paths() {
        match open(&path) {
            Ok(mut pipe) => match handshake(&mut pipe, client_id) {
                Ok(()) => return Ok(pipe),
                Err(e) => last = e,
            },
            Err(e) => last = e,
        }
    }
    Err(last)
}

#[cfg(windows)]
fn socket_paths() -> Vec<String> {
    (0..10)
        .map(|i| format!(r"\\.\pipe\discord-ipc-{i}"))
        .collect()
}

#[cfg(windows)]
fn open(path: &str) -> io::Result<Box<dyn Pipe>> {
    Ok(Box::new(
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)?,
    ))
}

#[cfg(unix)]
fn socket_paths() -> Vec<String> {
    let mut dirs: Vec<String> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .collect();
    dirs.push("/tmp".into());
    let mut paths = Vec::new();
    for dir in dirs {
        for sub in ["", "app/com.discordapp.Discord/", "snap.discord/"] {
            for i in 0..10 {
                paths.push(format!(
                    "{}/{sub}discord-ipc-{i}",
                    dir.trim_end_matches('/')
                ));
            }
        }
    }
    paths
}

#[cfg(unix)]
fn open(path: &str) -> io::Result<Box<dyn Pipe>> {
    Ok(Box::new(std::os::unix::net::UnixStream::connect(path)?))
}

fn handshake(pipe: &mut (impl Pipe + ?Sized), client_id: &str) -> io::Result<()> {
    write_frame(pipe, 0, &json!({ "v": 1, "client_id": client_id }))?;
    read_reply(pipe).map(|_| ())
}

fn set_activity(
    pipe: &mut (impl Pipe + ?Sized),
    activity: Option<&Activity>,
    started: u64,
    nonce: u64,
) -> io::Result<()> {
    let activity = activity.map(|a| {
        let mut v = json!({
            "timestamps": { "start": started },
            "assets": { "large_image": "logo", "large_text": "Open Catbox" },
            // others see it on the profile; Discord does not show your own buttons to you
            "buttons": [{ "label": "Github", "url": REPO }],
        });
        // Discord refuses empty lines
        for (key, text) in [("details", &a.details), ("state", &a.state)] {
            if !text.trim().is_empty() {
                v[key] = text.chars().take(MAX_CHARS).collect::<String>().into();
            }
        }
        v
    });
    write_frame(
        pipe,
        1,
        &json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": std::process::id(), "activity": activity },
            "nonce": nonce.to_string(),
        }),
    )?;
    let reply = read_reply(pipe)?;
    if reply["evt"] == "ERROR" {
        // a bad field: the connection is fine, the status is not shown
        debug!("Discord refused the status: {}", reply["data"]);
    }
    Ok(())
}

fn write_frame(pipe: &mut (impl Write + ?Sized), op: u32, body: &Value) -> io::Result<()> {
    let body = body.to_string();
    let mut frame = Vec::with_capacity(8 + body.len());
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(body.as_bytes());
    pipe.write_all(&frame)?;
    pipe.flush()
}

/// The next reply, answering pings on the way; a close is an error
fn read_reply(pipe: &mut (impl Pipe + ?Sized)) -> io::Result<Value> {
    loop {
        let mut header = [0; 8];
        pipe.read_exact(&mut header)?;
        let op = u32::from_le_bytes(header[..4].try_into().unwrap());
        let len = u32::from_le_bytes(header[4..].try_into().unwrap());
        if len > 1 << 20 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "oversized Discord frame",
            ));
        }
        let mut body = vec![0; len as usize];
        pipe.read_exact(&mut body)?;
        let value: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        match op {
            1 => return Ok(value),
            2 => {
                return Err(io::Error::new(
                    io::ErrorKind::ConnectionAborted,
                    value.to_string(),
                ));
            }
            3 => {
                let mut pong = header;
                pong[..4].copy_from_slice(&4u32.to_le_bytes());
                pipe.write_all(&pong)?;
                pipe.write_all(&body)?;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::VecDeque,
        sync::{Arc, Mutex},
    };

    use super::*;

    /// A stand-in for Discord: answers each frame, and records what it was sent
    struct FakeDiscord {
        sent: Arc<Mutex<Vec<(u32, Value)>>>,
        replies: VecDeque<u8>,
        pending: Vec<u8>,
    }

    impl Read for FakeDiscord {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = buf.len().min(self.replies.len());
            for b in buf.iter_mut().take(n) {
                *b = self.replies.pop_front().unwrap();
            }
            Ok(n)
        }
    }

    impl Write for FakeDiscord {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.pending.extend_from_slice(buf);
            while self.pending.len() >= 8 {
                let op = u32::from_le_bytes(self.pending[..4].try_into().unwrap());
                let len = u32::from_le_bytes(self.pending[4..8].try_into().unwrap()) as usize;
                if self.pending.len() < 8 + len {
                    break;
                }
                let body: Value = serde_json::from_slice(&self.pending[8..8 + len]).unwrap();
                self.pending.drain(..8 + len);
                let mut reply = Vec::new();
                write_frame(
                    &mut reply,
                    1,
                    &json!({ "evt": if op == 0 { "READY" } else { "" } }),
                )
                .unwrap();
                self.replies.extend(reply);
                self.sent.lock().unwrap().push((op, body));
            }
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn sends_the_handshake_then_each_change() {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let (tx, rx) = mpsc::channel();
        let fake = {
            let sent = sent.clone();
            move |id: &str| {
                let mut pipe = FakeDiscord {
                    sent: sent.clone(),
                    replies: VecDeque::new(),
                    pending: Vec::new(),
                };
                handshake(&mut pipe, id)?;
                Ok(pipe)
            }
        };
        let thread = std::thread::spawn(move || run(rx, "123", 1000, fake));
        let mut presence = Presence {
            tx: Some(tx),
            last: None,
            checked: None,
        };
        let episode = Activity {
            details: "Episode1 Legend of the golden witch".into(),
            state: String::new(),
        };
        presence.set(Some(episode.clone()));
        std::thread::sleep(Duration::from_millis(200));
        presence.set(Some(episode));
        presence.set(None);
        std::thread::sleep(Duration::from_millis(200));
        drop(presence);
        thread.join().unwrap();

        let sent = sent.lock().unwrap();
        assert_eq!(sent[0], (0, json!({ "v": 1, "client_id": "123" })));
        let activities: Vec<_> = sent[1..]
            .iter()
            .map(|(op, v)| (*op, v["args"]["activity"].clone()))
            .collect();
        // the repeat was not sent; the empty state was left out; None clears
        assert_eq!(activities.len(), 2, "{activities:?}");
        assert_eq!(activities[0].0, 1);
        assert_eq!(
            activities[0].1["details"],
            "Episode1 Legend of the golden witch"
        );
        assert_eq!(activities[0].1.get("state"), None);
        assert_eq!(activities[0].1["timestamps"]["start"], 1000);
        assert_eq!(activities[0].1["buttons"][0]["url"], REPO);
        assert_eq!(activities[1].1, Value::Null);
    }
}
