//! iOS: there is no Tauri. The game's app (`shin/src/ios.rs`) shows this launcher's page (`ui/`) in a web view, with
//! `ui/ios-bridge.js` standing in for the `window.__TAURI__` the page uses, and passes each of the page's calls to
//! [`call`] on a thread of its own. The commands are `lib.rs`'s own, built without Tauri through `ios_tauri.rs`;
//! installing and updating the launcher are not among them (AltStore or SideStore install the app).
//!
//! What only the app can do on its main thread, starting the game, opening a link, showing the document picker or
//! the share sheet and showing the music player's track on the lock screen, waits in [`take_requests`].

use std::ffi::OsString;
use std::future::Future;
use std::path::PathBuf;
use std::sync::{mpsc, Mutex, OnceLock};

use base64::Engine as _;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

use super::*;
use crate::tauri::{ipc::Response, AppHandle};

/// The page's script for its web view
pub const BRIDGE: &str = include_str!("../ui/ios-bridge.js");

/// For the app to do on its main thread
#[derive(Debug)]
pub enum Request {
    /// Start the game with this command line (without the program's name)
    Play(Vec<OsString>),
    /// Open this link in the browser
    Open(String),
    /// Show the document picker for a file (or a folder), and send its path, `None` if cancelled
    Pick {
        folder: bool,
        answer: mpsc::Sender<Option<String>>,
    },
    /// Show the share sheet for this picture
    Share(PathBuf),
    /// Show the music player's track on the lock screen, or none
    NowPlaying(Option<NowPlaying>),
}

/// The track the music player plays (`ui/music.js`'s `showNowPlaying`)
#[derive(Debug, serde::Deserialize)]
pub struct NowPlaying {
    pub title: String,
    pub playing: bool,
    /// Seconds played, through its loops
    pub at: f64,
    /// How long it plays; none while it repeats
    pub length: Option<f64>,
}

static REQUESTS: Mutex<Vec<Request>> = Mutex::new(Vec::new());
/// Files opened in the app from another, until the page takes them (`opened_files`)
static OPENED: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
/// Where scripts for the page go (the app runs them in its web view)
static PAGE: OnceLock<Box<dyn Fn(String) + Send + Sync>> = OnceLock::new();

/// The app's way to run a script in the page, for the progress events sent while a command runs
pub fn set_page(page: impl Fn(String) + Send + Sync + 'static) {
    let _ = PAGE.set(Box::new(page));
}

pub fn take_requests() -> Vec<Request> {
    std::mem::take(&mut *REQUESTS.lock().unwrap())
}

/// Files opened in the app from another (Files, Messages, Mail, AirDrop): the page imports them (`ui/app.js`'s
/// `openFiles`), asked to by an event, or when it loads
pub fn opened(files: Vec<PathBuf>) {
    OPENED.lock().unwrap().extend(files);
    event("files-opened", ());
}

pub(crate) fn share(picture: PathBuf) {
    REQUESTS.lock().unwrap().push(Request::Share(picture));
}

pub(crate) fn start_game(args: Vec<OsString>) {
    REQUESTS.lock().unwrap().push(Request::Play(args));
}

/// An event for the page's `listen` (Tauri's `emit`)
pub(crate) fn event(name: &str, payload: impl Serialize) {
    if let Some(page) = PAGE.get() {
        let payload = serde_json::to_string(&payload).unwrap_or_else(|_| "null".into());
        page(format!("window.__catbox.event({},{payload})", json!(name)));
    }
}

/// One call from the page, `{"id": 1, "cmd": "get_state", "args": {...}}`: runs it and gives the script that answers
/// it (`window.__catbox.reply(id, ok, value, bytes)`)
pub fn call(message: &str) -> String {
    let message: Value = serde_json::from_str(message).unwrap_or_default();
    let id = message["id"].as_u64().unwrap_or(0);
    let cmd = message["cmd"].as_str().unwrap_or_default();
    let (ok, value, bytes) = match run(cmd, &message["args"]) {
        Ok(Reply::Json(value)) => (true, value, false),
        Ok(Reply::Bytes(bytes)) => (
            true,
            json!(base64::engine::general_purpose::STANDARD.encode(bytes)),
            true,
        ),
        Err(e) => (false, json!(e), false),
    };
    format!("window.__catbox.reply({id},{ok},{value},{bytes})")
}

enum Reply {
    Json(Value),
    Bytes(Vec<u8>),
}

fn json(value: impl Serialize) -> Result<Reply, String> {
    serde_json::to_value(value)
        .map(Reply::Json)
        .map_err(|e| e.to_string())
}

fn bytes(response: Response) -> Result<Reply, String> {
    Ok(Reply::Bytes(response.0))
}

/// The argument `name` (snake_case, as the command has it; the page sends camelCase, as Tauri expects)
fn arg<T: DeserializeOwned>(args: &Value, name: &str) -> Result<T, String> {
    let mut camel = String::new();
    let mut upper = false;
    for c in name.chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            camel.extend(c.to_uppercase());
            upper = false;
        } else {
            camel.push(c);
        }
    }
    serde_json::from_value(args.get(&camel).cloned().unwrap_or(Value::Null))
        .map_err(|e| format!("Bad argument {camel}: {e}"))
}

/// An async command run to its end: on iOS they never wait (`ios_tauri::async_runtime` runs the work in place)
fn now<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match future.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(output) => output,
        std::task::Poll::Pending => unreachable!("a launcher command waited on iOS"),
    }
}

fn run(cmd: &str, a: &Value) -> Result<Reply, String> {
    let app = AppHandle;
    match cmd {
        "open_url" => {
            REQUESTS.lock().unwrap().push(Request::Open(arg(a, "url")?));
            json(())
        }
        "app_version" => json(env!("CARGO_PKG_VERSION")),
        "opened_files" => json(std::mem::take(&mut *OPENED.lock().unwrap())),
        "now_playing" => {
            let track = arg(a, "track")?;
            REQUESTS.lock().unwrap().push(Request::NowPlaying(track));
            json(())
        }
        // the page's dialog.open and dialog.save (`ui/ios-bridge.js`); this call's own thread waits for the player
        "pick" => {
            let (answer, picked) = mpsc::channel();
            REQUESTS.lock().unwrap().push(Request::Pick {
                folder: arg(a, "folder")?,
                answer,
            });
            json(picked.recv().ok().flatten())
        }
        "get_state" => json(get_state()),
        "save_settings" => json(save_settings(arg(a, "settings")?)?),
        "migrate" => json(now(migrate(app))?),
        "check_game_folder" => json(now(check_game_folder(app, arg(a, "folder")?))?),
        "use_game_folder" => json(now(use_game_folder(
            app,
            arg(a, "folder")?,
            arg(a, "copy")?,
        ))?),
        "release_notes" => json(release_notes(arg(a, "body")?)),
        "game_kind" => json(game_kind(arg(a, "path")?)),
        "run_setup" => json(now(run_setup(
            app,
            arg(a, "base")?,
            arg(a, "update")?,
            arg(a, "prod_keys")?,
            arg(a, "title_keys")?,
        ))?),
        "install_language" => json(now(install_language(app, arg(a, "id")?))?),
        "install_language_from" => json(now(install_language_from(
            app,
            arg(a, "id")?,
            arg(a, "from")?,
        ))?),
        "check_updates" => json(now(check_updates())),
        "version_history" => json(now(version_history(arg(a, "online")?))),
        "launch" => json(launch(arg(a, "lang")?)?),
        "picked_path" => json(picked_path(arg(a, "picked")?, arg(a, "write")?)?),
        "move_data_dir" => json(now(move_data_dir(app, arg(a, "target")?))?),
        "saves_state" => json(saves_state(arg(a, "profile")?)?),
        "save_progress" => json(now(save_progress(arg(a, "profile")?, arg(a, "lang")?))?),
        "save_title" => json(save_title(arg(a, "profile")?)?),
        "title_picture" => bytes(now(title_picture(
            arg(a, "lang")?,
            arg(a, "row")?,
            arg(a, "width")?,
        ))?),
        "send_save" => json(send_save(arg(a, "profile")?)?),
        "send_status" => json(send_status()),
        "stop_send" => json(stop_send()),
        "receive_save" => json(now(receive_save(arg(a, "code")?, arg(a, "address")?))?),
        "accept_received" => json(accept_received(arg(a, "profile")?)?),
        "screenshots_list" => json(screenshots_list()),
        "screenshot_thumb" => bytes(now(screenshot_thumb(arg(a, "name")?))?),
        "screenshot_image" => bytes(now(screenshot_image(arg(a, "name")?))?),
        "delete_screenshot" => json(delete_screenshot(arg(a, "name")?)?),
        "share_screenshot" => json(share_screenshot(arg(a, "name")?)?),
        "back_up_save" => json(back_up_save(arg(a, "profile")?)?),
        "restore_save" => json(restore_save(arg(a, "profile")?, arg(a, "name")?)?),
        "import_save" => json(import_save(arg(a, "profile")?, arg(a, "file")?)?),
        "export_save" => json(export_save(
            arg(a, "profile")?,
            arg(a, "name")?,
            arg(a, "to")?,
        )?),
        "delete_backup" => json(delete_backup(arg(a, "profile")?, arg(a, "name")?)?),
        "save_profiles" => json(save_profiles()),
        "create_profile" => json(create_profile(arg(a, "name")?)?),
        "rename_profile" => json(rename_profile(arg(a, "name")?, arg(a, "to")?)?),
        "delete_profile" => json(delete_profile(arg(a, "name")?)?),
        "mods_list" => json(now(mods_list())),
        "save_mods" => json(save_mods(arg(a, "order")?)?),
        "add_mod" => json(now(add_mod(arg(a, "from")?))?),
        "remove_mod" => json(remove_mod(arg(a, "id")?)?),
        "mods_folder" => json(mods_folder()?),
        "story_check" => json(now(story_check(arg(a, "lang")?))),
        "music_tracks" => json(now(music_tracks(arg(a, "lang")?))?),
        "music_track" => bytes(now(music_track(arg(a, "lang")?, arg(a, "file")?))?),
        "music_settings" => json(music_settings()),
        "save_music_settings" => json(save_music_settings(arg(a, "settings")?)?),
        _ => Err(format!("{cmd} is not on iPhone yet.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_read_by_their_camel_case_names() {
        let args = json!({ "prodKeys": "/keys", "lang": "en" });
        assert_eq!(arg::<String>(&args, "prod_keys").unwrap(), "/keys");
        assert_eq!(arg::<String>(&args, "lang").unwrap(), "en");
        assert_eq!(arg::<Option<String>>(&args, "title_keys").unwrap(), None);
    }

    #[test]
    fn an_unknown_command_is_answered_with_an_error() {
        let script = call(r#"{"id": 7, "cmd": "no_such", "args": {}}"#);
        assert_eq!(
            script,
            r#"window.__catbox.reply(7,false,"no_such is not on iPhone yet.",false)"#
        );
    }
}
