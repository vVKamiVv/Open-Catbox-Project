//! Recomp Achievements (port-only): when RecompLauncher starts the game (through our launcher), it sets `RL_SESSION`
//! to a local channel, and the game reports the PS4 version's trophies to it as achievement events. The script still
//! holds the PS4's `TROPHY` calls (`trophy_<id>`), and the three galleries at 100% stand in for the ones the
//! executable gave (30 to 32); see `research/docs/achievements.md` for the list. Without `RL_SESSION` (most players)
//! every call does nothing.
//!
//! The channel, version 1 of <https://github.com/elripalda/RecompAchievements> (Recomp Achievements License 1.0, see
//! `third_party/recomp-achievements`): one JSON object a line both ways, over the named pipe
//! `\\.\pipe\RecompLauncher-<session>` on Windows or the Unix socket at that path elsewhere. A thread of its own
//! connects and writes, so the game never waits on it; a failed connection only turns it off. What the launcher sends
//! (`quiet`, `list`) is read and dropped: the launcher shows the toasts, and events need no rules.
//!
//! shortcut: Android's `tcp:<port>:<key>` channel (the session in the intent that opens the game) is not handled;
//! needed once RecompLauncher for Android starts the game.

use std::{
    collections::HashSet,
    ffi::OsString,
    io::{self, Read, Write},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tracing::{debug, info};

/// Our id in RecompLauncher's catalog, sent in `hello` once it is known (the game is not listed there yet); empty
/// leaves it out, which the launcher accepts
const GAME: &str = "";
/// The release version, which the list says it was checked on (see `build.rs`)
const VERSION: &str = env!("OPEN_CATBOX_VERSION");
/// How often the thread reads what the launcher sent, when the game has nothing to send
const DRAIN: Duration = Duration::from_secs(1);
/// The least time between two `presence` messages (the channel's rule)
const PRESENCE: Duration = Duration::from_secs(5);

static CHANNEL: Mutex<Option<Channel>> = Mutex::new(None);
/// The frames played, which each message carries; the launcher uses them to judge an unlock's pace
static FRAME: AtomicU64 = AtomicU64::new(0);

/// The game's side: hands lines to the thread
struct Channel {
    tx: mpsc::Sender<String>,
    /// The events already sent: a chapter replayed fires its trophy again
    fired: HashSet<String>,
    presence: String,
    /// When `presence` was last sent: the channel takes it at most about every 5 seconds
    presence_sent: Option<Instant>,
}

impl Channel {
    fn send(&self, message: Value) {
        let mut line = message.to_string();
        line.push('\n');
        // a closed channel (no launcher after all) drops it
        let _ = self.tx.send(line);
    }

    fn event(&mut self, name: &str) {
        if self.fired.insert(name.to_owned()) {
            self.send(json!({ "t": "event", "name": name, "frame": frame() }));
        }
    }

    /// A change held back by the 5 seconds goes out on a later call (the game calls once a second)
    fn presence(&mut self, text: &str) {
        if self.presence != text && self.presence_sent.is_none_or(|t| t.elapsed() >= PRESENCE) {
            self.presence_sent = Some(Instant::now());
            text.clone_into(&mut self.presence);
            self.send(json!({ "t": "presence", "text": text }));
        }
    }
}

/// Connects when RecompLauncher started the game; once, at start
pub fn start() {
    let mut channel = CHANNEL.lock().unwrap();
    if channel.is_none() {
        *channel = open(std::env::var_os("RL_SESSION"));
    }
}

/// A trophy of the PS4 version, as the script or a gallery gives it
pub fn trophy(id: i32) {
    debug!("Trophy {id}");
    with(|c| c.event(&format!("trophy_{id}")));
}

/// A save was loaded: unlocks right after one count as Casual
pub fn save_loaded() {
    with(|c| c.send(json!({ "t": "save_loaded", "frame": frame() })));
}

/// Unlocks from now on count as Casual (mods, debugging options, the scenario select's "unlock all")
pub fn casual(reason: &str) {
    info!("Achievements from now on are Casual: {reason}");
    with(|c| c.send(json!({ "t": "casual", "reason": reason })));
}

/// What the player is doing (the Discord status's text); repeats are not sent
pub fn presence(text: &str) {
    with(|c| c.presence(text));
}

/// Counts a frame, once per update
pub fn next_frame() {
    FRAME.fetch_add(1, Ordering::Relaxed);
}

fn frame() -> u64 {
    FRAME.load(Ordering::Relaxed)
}

fn with(f: impl FnOnce(&mut Channel)) {
    if let Some(channel) = CHANNEL.lock().unwrap().as_mut() {
        f(channel);
    }
}

/// The channel to `session`, with `hello` queued first; `None` without one
fn open(session: Option<OsString>) -> Option<Channel> {
    let session = session?.into_string().ok().filter(|s| !s.is_empty())?;
    if session.starts_with("tcp:") {
        debug!("RecompLauncher's Android channel is not supported");
        return None;
    }
    let (tx, rx) = mpsc::channel();
    let channel = Channel {
        tx,
        fired: HashSet::new(),
        presence: String::new(),
        presence_sent: None,
    };
    channel.send(hello());
    std::thread::Builder::new()
        .name("achievements".into())
        .spawn(move || match connect(&session) {
            Ok(conn) => {
                info!("Connected to RecompLauncher");
                run(conn, rx);
            }
            Err(e) => info!("RecompLauncher is not reachable: {e}"),
        })
        .ok()?;
    Some(channel)
}

fn hello() -> Value {
    let mut hello = json!({ "t": "hello", "sdk": 1, "console": "", "memory": false });
    for (key, value) in [("game", GAME), ("version", VERSION)] {
        if !value.is_empty() {
            hello[key] = value.into();
        }
    }
    hello
}

/// The connection: written to, and emptied of what the launcher sent without waiting for more
trait Conn: Write + Send {
    fn drain(&mut self) -> io::Result<()>;
}

fn run(mut conn: impl Conn, rx: mpsc::Receiver<String>) {
    loop {
        let result = match rx.recv_timeout(DRAIN) {
            Ok(line) => conn.write_all(line.as_bytes()).and_then(|()| conn.drain()),
            Err(RecvTimeoutError::Timeout) => conn.drain(),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if let Err(e) = result {
            info!("Lost RecompLauncher: {e}");
            return;
        }
    }
}

#[cfg(windows)]
fn connect(session: &str) -> io::Result<std::fs::File> {
    let path = if session.starts_with(r"\\.\pipe\") {
        session.to_owned()
    } else {
        format!(r"\\.\pipe\{session}")
    };
    let mut tries = 0;
    loop {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
        {
            // the launcher keeps a spare instance ready, busy for a moment while it swaps
            Err(e)
                if e.raw_os_error()
                    == Some(windows_sys::Win32::Foundation::ERROR_PIPE_BUSY as i32)
                    && tries < 4 =>
            {
                tries += 1;
                std::thread::sleep(Duration::from_millis(250));
            }
            result => return result,
        }
    }
}

#[cfg(windows)]
impl Conn for std::fs::File {
    fn drain(&mut self) -> io::Result<()> {
        use std::os::windows::io::AsRawHandle;
        let mut buf = [0; 4096];
        loop {
            let mut waiting = 0u32;
            // SAFETY: the pipe's own handle; only the count of bytes waiting is written
            let peeked = unsafe {
                windows_sys::Win32::System::Pipes::PeekNamedPipe(
                    self.as_raw_handle(),
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                    &mut waiting,
                    std::ptr::null_mut(),
                )
            };
            if peeked == 0 {
                return Err(io::Error::last_os_error());
            }
            if waiting == 0 {
                return Ok(());
            }
            // a blocking read on this handle would hold up the writes too, so only what is waiting
            let n = (waiting as usize).min(buf.len());
            self.read_exact(&mut buf[..n])?;
        }
    }
}

#[cfg(unix)]
fn connect(session: &str) -> io::Result<std::os::unix::net::UnixStream> {
    let stream = std::os::unix::net::UnixStream::connect(session)?;
    stream.set_read_timeout(Some(Duration::from_millis(1)))?;
    Ok(stream)
}

#[cfg(unix)]
impl Conn for std::os::unix::net::UnixStream {
    fn drain(&mut self) -> io::Result<()> {
        let mut buf = [0; 4096];
        loop {
            match self.read(&mut buf) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(_) => {}
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                            | io::ErrorKind::Interrupted
                    ) =>
                {
                    return Ok(());
                }
                Err(e) => return Err(e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};

    use super::*;

    fn lines(rx: &mpsc::Receiver<String>) -> Vec<Value> {
        rx.try_iter()
            .map(|line| {
                assert_eq!(line.matches('\n').count(), 1, "{line:?}");
                assert!(line.ends_with('\n'));
                serde_json::from_str(&line).unwrap()
            })
            .collect()
    }

    fn channel() -> (Channel, mpsc::Receiver<String>) {
        let (tx, rx) = mpsc::channel();
        let channel = Channel {
            tx,
            fired: HashSet::new(),
            presence: String::new(),
            presence_sent: None,
        };
        (channel, rx)
    }

    #[test]
    fn events_and_presence_are_sent_once_each() {
        let (mut c, rx) = channel();
        c.event("trophy_1");
        c.event("trophy_1");
        c.presence("Episode1 - Tea party");
        c.presence("Episode1 - Tea party");
        // held back until 5 seconds have passed
        c.presence("In the menus");
        c.presence_sent = c.presence_sent.map(|t| t - PRESENCE);
        c.presence("In the menus");
        c.event("trophy_2");
        let sent = lines(&rx);
        let kinds: Vec<_> = sent.iter().map(|m| m["t"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["event", "presence", "presence", "event"]);
        assert_eq!(sent[0]["name"], "trophy_1");
        assert!(sent[0]["frame"].is_u64());
        assert_eq!(sent[1]["text"], "Episode1 - Tea party");
        assert_eq!(sent[2]["text"], "In the menus");
        assert_eq!(sent[3]["name"], "trophy_2");
    }

    #[test]
    fn hello_has_the_version_and_no_memory() {
        let hello = hello();
        assert_eq!(hello["t"], "hello");
        assert_eq!(hello["sdk"], 1);
        assert_eq!(hello["console"], "");
        assert_eq!(hello["memory"], false);
        assert_eq!(hello.get("game").is_some(), !GAME.is_empty());
        assert!(!VERSION.is_empty());
        assert_eq!(hello["version"], VERSION);
    }

    #[test]
    fn nothing_without_a_session() {
        assert!(open(None).is_none());
        assert!(open(Some(OsString::new())).is_none());
        // the game's calls with no channel
        trophy(1);
        save_loaded();
        presence("In the menus");
    }

    /// The launcher's side of a connection: reads the game's lines, and sends `quiet` in between
    fn talk_to_launcher(conn: impl Read + Write) {
        let read = |reader: &mut BufReader<_>| {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        };
        let mut reader = BufReader::new(conn);
        assert_eq!(read(&mut reader)["t"], "hello");
        assert_eq!(read(&mut reader)["name"], "trophy_30");
        reader.get_mut().write_all(b"{\"t\":\"quiet\"}\n").unwrap();
        let next = read(&mut reader);
        assert_eq!(
            (next["t"].as_str(), next["reason"].as_str()),
            (Some("casual"), Some("mods"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn talks_over_a_unix_socket() {
        let dir = std::env::temp_dir().join(format!("shin-achievements-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session.sock");
        let _ = std::fs::remove_file(&path);
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let mut c = open(Some(path.clone().into())).unwrap();
        c.event("trophy_30");
        let (stream, _) = listener.accept().unwrap();
        let launcher = std::thread::spawn(move || talk_to_launcher(stream));
        std::thread::sleep(Duration::from_millis(1500));
        c.send(json!({ "t": "casual", "reason": "mods" }));
        launcher.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn talks_over_a_named_pipe() {
        use std::os::windows::{
            ffi::OsStrExt,
            io::{AsRawHandle, FromRawHandle},
        };
        use windows_sys::Win32::{
            Foundation::{ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE},
            Storage::FileSystem::PIPE_ACCESS_DUPLEX,
            System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_TYPE_BYTE, PIPE_WAIT},
        };
        let name = format!(r"\\.\pipe\RecompLauncher-shin-test-{}", std::process::id());
        let wide: Vec<u16> = std::ffi::OsStr::new(&name)
            .encode_wide()
            .chain([0])
            .collect();
        // SAFETY: a NUL-terminated name; the handle is checked, then owned by the `File`
        let server = unsafe {
            let pipe = CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_WAIT,
                1,
                4096,
                4096,
                0,
                std::ptr::null(),
            );
            assert_ne!(pipe, INVALID_HANDLE_VALUE);
            std::fs::File::from_raw_handle(pipe)
        };
        let mut c = open(Some(name.clone().into())).unwrap();
        c.event("trophy_30");
        // SAFETY: the pipe's own handle, without overlapped I/O
        let connected = unsafe { ConnectNamedPipe(server.as_raw_handle(), std::ptr::null_mut()) };
        assert!(connected != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED);
        let launcher = std::thread::spawn(move || talk_to_launcher(server));
        std::thread::sleep(Duration::from_millis(1500));
        c.send(json!({ "t": "casual", "reason": "mods" }));
        launcher.join().unwrap();
    }
}
