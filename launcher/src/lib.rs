//! Open Catbox launcher: first-run setup from the player's own dump, translation downloads, and starting the game.

#[cfg(target_os = "android")]
mod android;
mod history;
mod home;
mod install;
#[cfg(target_os = "ios")]
pub mod ios;
// the game's app on iOS also sets the game up itself, before the launcher (shin/src/ios.rs)
pub mod langs;
mod mods;
mod music;
mod nx;
mod progress;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod recomp;
mod saves;
mod screenshots;
mod transfer;
pub mod setup;
/// iOS: the few pieces of Tauri the commands use, without Tauri (see `ios.rs`)
#[cfg(target_os = "ios")]
#[path = "ios_tauri.rs"]
mod tauri;

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

/// The workspace root, for finding shin.exe when running from a source checkout. Not in release builds, which
/// must not carry this PC's paths.
#[cfg(not(feature = "installer"))]
fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// The data folder when it is not `<home>\data`; a relative path is relative to the home.
    pub data_dir: Option<PathBuf>,
    pub language: Option<String>,
    pub fullscreen: bool,
    /// Game log at debug level for shin's own crates instead of warnings only.
    pub debug_logging: bool,
    /// The save to play with: a profile's name (see `saves.rs`), or the main save when `None`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_profile: Option<String>,
    /// The installed mods' order, top first, and which are on (see `mods.rs`)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mods: Vec<mods::Entry>,
    /// The `%APPDATA%\OpenCatbox` this portable home's settings, data and saves were brought in from (once).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub migrated_from: Option<PathBuf>,
    /// The title picture picked in Settings (a row of shin-core's title table); the save's own when `None`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_picture: Option<usize>,
    /// The launcher's own language, `"en"` or `"zh"`; the system's when `None` (ui/i18n.js picks it)
    #[serde(
        default,
        deserialize_with = "known_ui_language",
        skip_serializing_if = "Option::is_none"
    )]
    pub ui_language: Option<String>,
}

/// `None` for anything but a language the launcher has, of whatever type: an error would lose every other setting
fn known_ui_language<'de, D: serde::Deserializer<'de>>(
    value: D,
) -> Result<Option<String>, D::Error> {
    let value = serde_json::Value::deserialize(value)?;
    Ok(value
        .as_str()
        .filter(|id| ["en", "zh"].contains(id))
        .map(String::from))
}

#[derive(Serialize)]
struct State {
    settings: Settings,
    data_dir: PathBuf,
    data_ready: bool,
    languages: std::collections::HashMap<String, Option<String>>,
    shin: Option<PathBuf>,
    program: Program,
    /// Where launcher.json, data\ and saves\ live (see `home.rs`).
    home: PathBuf,
    portable: bool,
    savedata: PathBuf,
    /// Settings, data and saves to bring in from `%APPDATA%` before anything else (first start of a portable home).
    migration: Option<home::Plan>,
    /// Android graphics backend override read from `graphics.txt` (`"auto"`, `"gl"`, or `"vulkan"`).
    graphics: String,
}

/// The launcher's own installation (see `install/`).
#[derive(Serialize)]
struct Program {
    /// This is the installed copy, `Open Catbox.exe`.
    installed: bool,
    /// Not installed, but able to install itself (a release build with shin.exe inside).
    can_install: bool,
    /// Where it is installed, or would be.
    folder: PathBuf,
    /// Started with `--uninstall` (from Installed apps).
    uninstall: bool,
    /// Started by an update that could not finish, with the reason.
    update_error: Option<String>,
    /// Started by RecompLauncher, which installs, updates and removes it (see `recomp.rs`).
    managed: bool,
}

/// The languages the game can be played in, in the order the launcher offers them
const LANGUAGES: [&str; 4] = ["en", "enx", "ja", "zh"];

#[derive(Serialize, Clone)]
struct ProgressEvent {
    task: String,
    label: String,
    fraction: f64,
}

fn load_settings() -> Settings {
    fs::read_to_string(home::get().settings())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn store_settings(settings: &Settings) -> Result<(), String> {
    write_settings(&home::get().settings(), settings)
}

pub fn write_settings(path: &Path, settings: &Settings) -> Result<(), String> {
    write_safely(path, &serde_json::to_string_pretty(settings).unwrap())
}

/// Writes `data` through `<name>.tmp`, flushed and renamed over `path`, so a power cut never leaves an empty file.
/// Windows refuses the rename while another program (an antivirus) has the file open: it is then written in place.
pub(crate) fn write_safely(path: &Path, data: impl AsRef<[u8]>) -> Result<(), String> {
    let data = data.as_ref();
    if replace_file(path, data).is_ok() {
        return Ok(());
    }
    fs::write(path, data).map_err(|e| e.to_string())
}

/// Writes `data` through `<name>.tmp`, flushed and renamed over `path`; on any failure `path` is left as it was
pub(crate) fn replace_file(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    fs::create_dir_all(path.parent().unwrap())?;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let written = fs::File::create(&tmp)
        .and_then(|mut file| {
            file.write_all(data)?;
            file.sync_all()
        })
        .and_then(|_| fs::rename(&tmp, path));
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

fn data_dir(settings: &Settings) -> PathBuf {
    home::get().data(settings)
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_default()
}

fn find_shin() -> Option<PathBuf> {
    let name = format!("shin{}", std::env::consts::EXE_SUFFIX);
    // a debug launcher sits in target/debug next to a debug shin, which overflows its stack at startup; a package
    // (AppImage, .deb, .rpm, the macOS app) puts shin next to the launcher
    let beside = (!cfg!(debug_assertions)).then(|| exe_dir().join(&name));
    #[cfg(not(feature = "installer"))]
    let beside = beside
        .into_iter()
        .chain([repo_root().join("target").join("release").join(&name)]);
    beside.into_iter().find(|p| p.is_file())
}

fn start_mode() -> install::Mode {
    install::mode(&std::env::args_os().skip(1).collect::<Vec<OsString>>())
}

fn emit(app: &AppHandle, task: &str, label: &str, fraction: f64) {
    let _ = app.emit(
        "progress",
        ProgressEvent {
            task: task.into(),
            label: label.into(),
            fraction,
        },
    );
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn get_state() -> State {
    let settings = load_settings();
    let data = data_dir(&settings);
    let home = home::get();
    let languages = LANGUAGES
        .iter()
        .map(|id| (id.to_string(), langs::installed(&data, id)))
        .collect();
    let managed = home.managed;
    let installed = install::is_installed() && !managed;
    let mode = start_mode();
    let program = Program {
        installed,
        can_install: install::SHIN.is_some() && !managed,
        folder: if installed {
            exe_dir()
        } else {
            install::default_folder()
        },
        uninstall: mode == install::Mode::Uninstall,
        update_error: match mode {
            install::Mode::UpdateFailed(e) => Some(e),
            _ => None,
        },
        managed,
    };
    State {
        program,
        data_ready: data.join("data.rom").is_file(),
        shin: find_shin(),
        languages,
        data_dir: data,
        settings,
        home: home.dir.clone(),
        portable: home.portable,
        savedata: home.savedata(),
        migration: home::plan(home),
        graphics: read_graphics(&home.dir),
    }
}

fn read_graphics(dir: &Path) -> String {
    match fs::read_to_string(dir.join("graphics.txt"))
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "gl" => "gl".into(),
        "vulkan" => "vulkan".into(),
        _ => "auto".into(),
    }
}

fn write_graphics(dir: &Path, backend: &str) -> Result<(), String> {
    let file = dir.join("graphics.txt");
    match backend {
        "gl" | "vulkan" => write_safely(&file, backend),
        "auto" => match fs::remove_file(&file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        },
        other => Err(format!("Unknown graphics backend: {other}")),
    }
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn set_graphics(backend: String) -> Result<(), String> {
    write_graphics(&home::get().dir, &backend)
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn save_settings(mut settings: Settings) -> Result<(), String> {
    // the page's copy of these may be older than what other commands (mods, moving the data) stored since
    let stored = load_settings();
    settings.mods = stored.mods;
    settings.data_dir = stored.data_dir;
    settings.migrated_from = stored.migrated_from;
    store_settings(&settings)
}

/// Brings settings, data and saves in from `%APPDATA%` (see `home::plan`); returns what to tell the player.
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn migrate(app: AppHandle) -> Result<Vec<String>, String> {
    let home = home::get();
    let Some(plan) = home::plan(home) else {
        return Ok(Vec::new());
    };
    tauri::async_runtime::spawn_blocking(move || {
        home::migrate(home, plan, &|label, f| emit(&app, "migrate", label, f))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Checks a game folder chosen on the setup screen: true if its data.rom is the known dump.
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn check_game_folder(app: AppHandle, folder: PathBuf) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        home::check_game_folder(&folder, &|label, f| emit(&app, "setup", label, f))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Uses a checked game folder: copied into `<home>\data`, or as the data folder where it is.
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn use_game_folder(app: AppHandle, folder: PathBuf, copy: bool) -> Result<(), String> {
    if !copy && home::get().managed {
        return Err(RECOMP_DATA.into());
    }
    not_while_playing()?;
    let home_data = home::get().dir.join("data");
    // the same folder written another way (letter case, a link) would be copied onto itself and emptied
    let same = folder == home_data
        || matches!(
            (fs::canonicalize(&folder), fs::canonicalize(&home_data)),
            (Ok(a), Ok(b)) if a == b
        );
    if copy && !same {
        let to = home_data.clone();
        let from = folder.clone();
        tauri::async_runtime::spawn_blocking(move || {
            home::copy_game_folder(&from, &to, &|label, f| emit(&app, "setup", label, f))
        })
        .await
        .map_err(|e| e.to_string())??;
    }
    // read after the copy, so changes made meanwhile are kept
    let mut settings = load_settings();
    settings.data_dir = (!copy && !same).then_some(folder);
    store_settings(&settings)
}

/// A release's notes (markdown) as one string per bullet, hard-wrapped lines joined.
#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn release_notes(body: String) -> Vec<String> {
    history::notes(&body)
}

/// The kind of game file picked on the setup screen ("nsp", "xci", "nup"), read from its contents; null for anything else
#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn game_kind(path: PathBuf) -> Option<&'static str> {
    setup::game_kind(&path)
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn run_setup(
    app: AppHandle,
    base: PathBuf,
    update: Option<PathBuf>,
    prod_keys: Option<PathBuf>,
    title_keys: Option<PathBuf>,
) -> Result<Vec<String>, String> {
    not_while_playing()?;
    let data = data_dir(&load_settings());
    fs::create_dir_all(&data)
        .map_err(|e| format!("Cannot create the data folder {}: {e}", data.display()))?;
    let input = setup::Input {
        base,
        update,
        prod_keys,
        title_keys,
    };
    tauri::async_runtime::spawn_blocking(move || {
        setup::run(&data, &input, &|label, f| emit(&app, "setup", label, f))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn install_language(app: AppHandle, id: String) -> Result<String, String> {
    // the old files are deleted first, which fails half way on those the game has open
    not_while_playing()?;
    let data = data_dir(&load_settings());
    tauri::async_runtime::spawn_blocking(move || {
        let task = if id == "zh-restored" { "zh" } else { &id };
        langs::install(&data, &id, &|f| emit(&app, task, "Downloading", f))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Imports a translation (`langs::LOCAL`) from the player's copy of its patch: its
/// `.zip`, or a folder with it unpacked.
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn install_language_from(app: AppHandle, id: String, from: PathBuf) -> Result<String, String> {
    // the old files are deleted first, which fails half way on those the game has open
    not_while_playing()?;
    let data = data_dir(&load_settings());
    tauri::async_runtime::spawn_blocking(move || {
        langs::install_from(&data, &id, &from, &|f| emit(&app, &id, "Installing", f))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Latest release of each translation; errors are reported per language.
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn check_updates() -> Vec<(&'static str, Result<langs::Release, String>)> {
    let data = data_dir(&load_settings());
    tauri::async_runtime::spawn_blocking(move || {
        let zh = langs::installed(&data, "zh").unwrap_or_default();
        // A manually imported folder name cannot be compared to a published version.
        let edition = if zh.starts_with("Restored v") {
            Some("zh-restored")
        } else if zh.starts_with("Basic v") || zh.is_empty() {
            Some("zh")
        } else {
            None
        };
        langs::PATCHES
            .iter()
            .map(|&(id, _)| id)
            .map(|id| (id, langs::latest(id)))
            .chain(edition.map(|id| ("zh", langs::latest(id))))
            .collect()
    })
    .await
    .unwrap_or_default()
}

/// This project's releases, from the embedded CHANGELOG.md and, if `online`, GitHub.
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn version_history(online: bool) -> history::History {
    tauri::async_runtime::spawn_blocking(move || history::history(online))
        .await
        .unwrap_or_else(|_| history::history(false))
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn launch(lang: String) -> Result<u32, String> {
    launch_with(lang, None, false)
}

/// `fullscreen`: for this start only, over the launcher's setting. `tied`: the game ends with the launcher (RecompLauncher's
/// Play, whose Stop ends only the process it started; see `start_game`)
fn launch_with(lang: String, fullscreen: Option<bool>, tied: bool) -> Result<u32, String> {
    let mut settings = load_settings();
    let data = data_dir(&settings);
    if !data.join("data.rom").is_file() {
        return Err("Game data missing. Run setup again.".into());
    }
    if langs::installed(&data, &lang).is_none() {
        return Err("This language is not installed yet.".into());
    }
    #[cfg(not(target_os = "android"))]
    if game_running() {
        return Err("The game is already running.".into());
    }
    // the picked save (the main one if it was deleted meanwhile), and a backup of it when it changed since the last
    let main = home::get().savedata();
    let savedata =
        saves::profile_save(&main, settings.save_profile.as_deref()).unwrap_or_else(|_| {
            settings.save_profile = None;
            main.clone()
        });
    saves::back_up(&savedata, true)?;
    let lang_dir = data.join("languages").join(&lang);
    let mut args: Vec<OsString> = vec![
        "--assets-dir".into(),
        data.clone().into(),
        "--patch-dir".into(),
        lang_dir.clone().into(),
        "--exefs".into(),
        lang_dir.join("exefs").into(),
        "--savedata".into(),
        savedata.clone().into(),
        // one settings file for all the saves
        "--settings".into(),
        main.with_file_name("settings.json").into(),
        "--screenshot-dir".into(),
        screenshots::dir(&home::get().dir).into(),
    ];
    if fullscreen.unwrap_or(settings.fullscreen) {
        args.push("--fullscreen".into());
    }
    for dir in mods::enabled(&data, &settings.mods) {
        args.push("--mod".into());
        args.push(dir.into());
    }
    // the story mods this save is now played with (see `story_check`); before the start, which can replace this
    // process (`tied` on Linux and macOS)
    let story = mods::story_mods(&data, &settings.mods, || script_hash(&data, &lang));
    let record = mods::story_record(&savedata);
    if story.is_empty() {
        let _ = fs::remove_file(record);
    } else {
        let _ = fs::write(record, story);
    }
    let debug_logging = settings.debug_logging;
    settings.language = Some(lang);
    store_settings(&settings)?;
    start_game(&data, &args, debug_logging, tied)
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
/// Keeps the last 5 runs' logs: `shin.log` is the newest, then `shin.1.log` to `shin.4.log`
fn rotate_logs(logs: &Path) {
    for i in (1..4).rev() {
        let _ = fs::rename(logs.join(format!("shin.{i}.log")), logs.join(format!("shin.{}.log", i + 1)));
    }
    let _ = fs::rename(logs.join("shin.log"), logs.join("shin.1.log"));
}

/// Puts the game in a job Windows ends when the launcher ends, its handle being closed then
#[cfg(windows)]
fn end_with_launcher(child: &Child) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    // SAFETY: plain Win32 calls on a job made here and the child's live process handle; the job handle is kept open
    // on purpose until the process ends
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size = std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
        if SetInformationJobObject(job, JobObjectExtendedLimitInformation, &info as *const _ as *const _, size) != 0 {
            AssignProcessToJobObject(job, child.as_raw_handle() as _);
        }
    }
}

/// What an AppImage's `AppRun` sets for the libraries packed in it, for itself and every program it starts
#[cfg(target_os = "linux")]
const APPRUN_SETS: [&str; 18] = [
    "APPDIR", "GDK_PIXBUF_MODULE_FILE", "GIO_MODULE_DIR", "GI_TYPELIB_PATH", "GSETTINGS_SCHEMA_DIR",
    "GST_PLUGIN_SYSTEM_PATH", "GST_PLUGIN_SYSTEM_PATH_1_0", "GTK_DATA_PREFIX", "GTK_EXE_PREFIX", "GTK_IM_MODULE_FILE",
    "GTK_PATH", "LD_LIBRARY_PATH", "PATH", "PERLLIB", "PYTHONHOME", "PYTHONPATH", "QT_PLUGIN_PATH", "XDG_DATA_DIRS",
];

/// The variables to change to take the AppImage's folders back out: what is left of each, or `None`. Nothing outside an
/// AppImage. The system's own programs break with the packed libraries: Arch's ffmpeg, `gio open` and others quit at
/// once.
#[cfg(target_os = "linux")]
fn without_appimage(var: impl Fn(&str) -> Option<OsString>) -> Vec<(&'static str, Option<OsString>)> {
    let packed = |dir: &PathBuf| dir.is_absolute() && dir.ancestors().any(|d| d.join("AppRun").is_file());
    let mut changed = Vec::new();
    for name in APPRUN_SETS {
        let Some(value) = var(name) else { continue };
        let (gone, kept): (Vec<_>, Vec<_>) = std::env::split_paths(&value).partition(packed);
        if !gone.is_empty() {
            let kept = std::env::join_paths(kept.iter().filter(|dir| !dir.as_os_str().is_empty()));
            changed.push((name, kept.ok().filter(|kept| !kept.is_empty())));
        }
    }
    if !changed.is_empty() {
        // no folder, but AppRun's too: it replaces the player's own theme
        changed.push(("GTK_THEME", None));
    }
    changed
}

/// Has `cmd` start as it would without the AppImage around the launcher; whether there is one
#[cfg(target_os = "linux")]
fn leave_appimage(cmd: &mut std::process::Command) -> bool {
    let changed = without_appimage(|name| std::env::var_os(name));
    for (name, value) in &changed {
        match value {
            Some(value) => cmd.env(name, value),
            None => cmd.env_remove(name),
        };
    }
    !changed.is_empty()
}

/// The folder of the system's GStreamer, when all the game needs of it is there. `/usr/lib` itself is not looked at: it
/// holds 32-bit libraries on Fedora, and on Arch `/usr/lib64` is a link to it.
#[cfg(target_os = "linux")]
fn system_gstreamer() -> Option<PathBuf> {
    [format!("/usr/lib/{}-linux-gnu", std::env::consts::ARCH).as_str(), "/usr/lib64"]
        .map(PathBuf::from)
        .into_iter()
        .find(|dir| ["app", "video"].iter().all(|lib| dir.join(format!("libgst{lib}-1.0.so.0")).is_file()))
}

/// Linux: opens a link in the browser. From an AppImage, the opener plugin would start it with the packed libraries.
#[cfg(target_os = "linux")]
#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Only web links can be opened.".into());
    }
    use std::process::{Command, Stdio};
    let mut cmd = Command::new("xdg-open");
    cmd.arg(&url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if leave_appimage(&mut cmd) {
        if let Ok(mut child) = cmd.spawn() {
            // some systems' xdg-open runs as long as the browser it started
            std::thread::spawn(move || child.wait());
            return Ok(());
        }
    }
    tauri_plugin_opener::open_url(&url, None::<&str>).map_err(|e| e.to_string())
}

/// Starts shin with `args`. It is a console app: it runs hidden, so its output goes to a log for diagnosing problems.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn start_game(data: &Path, args: &[OsString], debug_logging: bool, tied: bool) -> Result<u32, String> {
    let shin = find_shin().ok_or("The game (shin) was not found next to the launcher.")?;
    let logs = data.join("logs");
    fs::create_dir_all(&logs).map_err(|e| e.to_string())?;
    rotate_logs(&logs);
    use std::{fs::File, process::{Command, Stdio}};
    let log = File::create(logs.join("shin.log")).map_err(|e| e.to_string())?;
    let mut cmd = Command::new(&shin);
    cmd.args(args)
        .current_dir(shin.parent().unwrap())
        .env("RUST_LOG", log_filter(debug_logging, "warn"))
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log);
    setup::no_window(&mut cmd);
    // from an AppImage, the game finds the packed libraries by its own run path. The packed GStreamer can't load the
    // system's plugins, where the H.264 decoder is, so the system's GStreamer goes first when it is installed
    #[cfg(target_os = "linux")]
    if leave_appimage(&mut cmd) {
        if let Some(dir) = system_gstreamer() {
            let own = match cmd.get_envs().find(|(name, _)| *name == "LD_LIBRARY_PATH") {
                Some((_, value)) => value.map(OsString::from),
                None => std::env::var_os("LD_LIBRARY_PATH"),
            };
            let mut paths = own.unwrap_or_default();
            if !paths.is_empty() {
                paths.push(":");
            }
            paths.push(dir);
            cmd.env("LD_LIBRARY_PATH", paths);
        }
    }
    // tied: the game takes this process's place, so ending it ends the game; returns only on failure
    #[cfg(unix)]
    if tied {
        use std::os::unix::process::CommandExt;
        return Err(format!("Cannot start the game: {}", cmd.exec()));
    }
    let child = cmd
        .spawn()
        .map_err(|e| format!("Cannot start the game: {e}"))?;
    #[cfg(windows)]
    if tied {
        end_with_launcher(&child);
    }
    let id = child.id();
    *GAME.lock().unwrap() = Some(child);
    Ok(id)
}

/// Waits for the game `launch` started and returns its exit code (1 when it was ended by a signal)
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn wait_for_game() -> i32 {
    let child = GAME.lock().unwrap().take();
    match child.map(|mut child| child.wait()) {
        Some(Ok(status)) => status.code().unwrap_or(1),
        _ => 1,
    }
}

/// The game's log filter (`RUST_LOG`): `normal`, or the game's own crates at debug level for the "Debug logging" setting
fn log_filter(debug_logging: bool, normal: &str) -> String {
    if debug_logging {
        format!("{normal},shin=debug,shin_core=debug,shin_video=debug,shin_audio=debug,shin_render=debug,shin_tasks=debug")
    } else {
        normal.to_string()
    }
}

/// Android: the game is an activity of this app; its command line goes in `launch.txt` (one argument a line) in the
/// home, where it reads it, and the "Debug logging" setting's filter in `log-filter.txt` (none: its own, `info`). It
/// writes its own log (`logs/shin.log` in the home). When RecompLauncher opened the app, its achievements channel
/// (`RL_SESSION`, from the intent: MainActivity.kt) goes in `rl-session.txt`, as the game's process is its own.
#[cfg(target_os = "android")]
fn start_game(_data: &Path, args: &[OsString], debug_logging: bool, _tied: bool) -> Result<u32, String> {
    let home = &home::get().dir;
    let lines: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    fs::write(home.join("launch.txt"), lines.join("\n") + "\n").map_err(|e| e.to_string())?;
    let session = home.join("rl-session.txt");
    // not `managed`: that is fixed at the first start, and RecompLauncher may open the app after a normal one
    match std::env::var("RL_SESSION").ok().filter(|s| !s.is_empty()) {
        Some(s) => fs::write(&session, s).map_err(|e| e.to_string())?,
        None => {
            let _ = fs::remove_file(&session);
        }
    }
    let filter = home.join("log-filter.txt");
    if debug_logging {
        fs::write(&filter, log_filter(true, "info")).map_err(|e| e.to_string())?;
    } else {
        let _ = fs::remove_file(&filter);
    }
    android::start_game()?;
    Ok(0)
}

/// iOS: the game runs in this same app; the app starts it with `args` once the command returns (see `ios.rs`)
#[cfg(target_os = "ios")]
fn start_game(_data: &Path, args: &[OsString], _debug_logging: bool, _tied: bool) -> Result<u32, String> {
    ios::start_game(args.to_vec());
    Ok(0)
}

/// Opens a file to read: one the player picked on Android through its descriptor (see `android::content_path`),
/// else from its path
pub fn open_picked(path: &Path) -> std::io::Result<std::fs::File> {
    #[cfg(target_os = "android")]
    if let Some(file) = android::picked_file(path, false) {
        return file;
    }
    std::fs::File::open(path)
}

/// Opens a file to replace: one the player picked to save to on Android (opened for writing, emptied), else
/// created at its path
pub fn create_picked(path: &Path) -> std::io::Result<std::fs::File> {
    #[cfg(target_os = "android")]
    if let Some(file) = android::picked_file(path, true) {
        return file;
    }
    std::fs::File::create(path)
}

/// A file the player picked, as a path the other commands can open: on Android the picker gives `content://` links
/// (see `android::content_path`); elsewhere it already is a path.
#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn picked_path(picked: String, write: bool) -> Result<PathBuf, String> {
    #[cfg(target_os = "android")]
    if picked.starts_with("content://") {
        return android::content_path(&picked, write);
    }
    let _ = write;
    Ok(PathBuf::from(picked))
}

/// RecompLauncher's setup and folders expect the data in the folder it gives (see `recomp.rs`)
const RECOMP_DATA: &str = "RecompLauncher keeps the game data in its own folder.";

/// Moves the data folder (rename, or copy + check + delete across drives) and remembers the new place.
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn move_data_dir(app: AppHandle, target: PathBuf) -> Result<(), String> {
    if home::get().managed {
        return Err(RECOMP_DATA.into());
    }
    let old = data_dir(&load_settings());
    if target == old {
        return Ok(());
    }
    not_while_playing()?;
    // a folder inside the data would be copied into itself without end
    if target.starts_with(&old) {
        return Err("Choose a folder outside the game data.".into());
    }
    if !home::is_empty(&target) {
        return Err("Choose an empty folder.".into());
    }
    if old.is_dir() {
        let (from, to) = (old.clone(), target.clone());
        tauri::async_runtime::spawn_blocking(move || {
            home::move_dir(&from, &to, &|label, f| emit(&app, "move", label, f))
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("The game data was not moved. {e}"))?;
    }
    // read after the move, so changes made meanwhile (language, mods) are kept
    let mut settings = load_settings();
    settings.data_dir = (target != home::get().dir.join("data")).then_some(target);
    store_settings(&settings)
}

/// The Music Box's tracks in `lang`, from the game data.
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn music_tracks(lang: String) -> Result<Vec<music::Track>, String> {
    let data = data_dir(&load_settings());
    tauri::async_runtime::spawn_blocking(move || music::tracks(&data, &lang))
        .await
        .map_err(|e| e.to_string())?
}

/// One track's loop points and Ogg Opus stream, as raw bytes (see `music::track`).
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn music_track(lang: String, file: String) -> Result<tauri::ipc::Response, String> {
    let data = data_dir(&load_settings());
    let bytes = tauri::async_runtime::spawn_blocking(move || music::track(&data, &lang, &file))
        .await
        .map_err(|e| e.to_string())??;
    Ok(tauri::ipc::Response::new(bytes))
}

/// The music player's own settings (`music.json`).
#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn music_settings() -> music::Settings {
    music::Settings::load(&home::get().settings())
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn save_music_settings(settings: music::Settings) -> Result<(), String> {
    settings.store(&home::get().settings())
}

// --- The save manager (see saves.rs) ---

/// The game this launcher started, while it runs: the save is not replaced under it (it would write its own back)
#[cfg(not(target_os = "android"))]
static GAME: Mutex<Option<Child>> = Mutex::new(None);

fn game_running() -> bool {
    // Android starts the game as an activity in its own process, not as a child
    #[cfg(target_os = "android")]
    return android::game_running();
    #[cfg(not(target_os = "android"))]
    {
        let mut game = GAME.lock().unwrap();
        let running = matches!(game.as_mut().map(|child| child.try_wait()), Some(Ok(None)));
        if !running {
            *game = None;
        }
        running
    }
}

fn not_while_playing() -> Result<(), String> {
    if game_running() {
        return Err("Close the game first.".into());
    }
    Ok(())
}

/// The save file of `profile` (`None`: the main one)
fn save_of(profile: Option<String>) -> Result<PathBuf, String> {
    saves::profile_save(&home::get().savedata(), profile.as_deref())
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn saves_state(profile: Option<String>) -> Result<saves::State, String> {
    Ok(saves::state(&save_of(profile)?))
}

// --- Moving a save to another device (see transfer.rs) ---

/// Offers the picked save to another device on this network, with a code
#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn send_save(profile: Option<String>) -> Result<transfer::Offer, String> {
    let save = fs::read(save_of(profile)?).map_err(|_| "There is no save to send yet.".to_string())?;
    transfer::send(save)
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn send_status() -> Option<transfer::SendState> {
    transfer::state()
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn stop_send() {
    transfer::stop();
}

/// Fetches a save another device offers with `code` (from `address` when broadcasts do not get through)
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn receive_save(code: String, address: Option<String>) -> Result<transfer::Received, String> {
    tauri::async_runtime::spawn_blocking(move || transfer::receive(&code, address.as_deref()))
        .await
        .map_err(|e| e.to_string())?
}

/// Puts the save just received in place of the picked one, backing that up first
#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn accept_received(profile: Option<String>) -> Result<(), String> {
    not_while_playing()?;
    let save = transfer::take_received().ok_or("Receive the save again.")?;
    saves::replace(&save_of(profile)?, &save)
}

// --- Screenshots (see screenshots.rs) ---

fn screenshots_dir() -> PathBuf {
    screenshots::dir(&home::get().dir)
}

/// The screenshots, newest first, and their folder
#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn screenshots_list() -> (PathBuf, Vec<String>) {
    let dir = screenshots_dir();
    let names = screenshots::list(&dir);
    (dir, names)
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn screenshot_thumb(name: String) -> Result<tauri::ipc::Response, String> {
    let bytes = tauri::async_runtime::spawn_blocking(move || screenshots::read_thumb(&screenshots_dir(), &name))
        .await
        .map_err(|e| e.to_string())??;
    Ok(tauri::ipc::Response::new(bytes))
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn screenshot_image(name: String) -> Result<tauri::ipc::Response, String> {
    let bytes = tauri::async_runtime::spawn_blocking(move || screenshots::read(&screenshots_dir(), &name))
        .await
        .map_err(|e| e.to_string())??;
    Ok(tauri::ipc::Response::new(bytes))
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn delete_screenshot(name: String) -> Result<(), String> {
    screenshots::delete(&screenshots_dir(), &name)
}

/// Android: the share sheet for a screenshot
#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn share_screenshot(name: String) -> Result<(), String> {
    let path = screenshots::path(&screenshots_dir(), &name)?;
    #[cfg(target_os = "android")]
    return android::share_image(&path);
    #[cfg(target_os = "ios")]
    {
        ios::share(path);
        Ok(())
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let _ = path;
        Err("Sharing is only on phones.".into())
    }
}

/// How far a save has got in `lang` (see progress.rs); `None` when there is no save yet
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn save_progress(profile: Option<String>, lang: String) -> Result<Option<progress::Progress>, String> {
    let data = data_dir(&load_settings());
    let save = save_of(profile)?;
    tauri::async_runtime::spawn_blocking(move || progress::progress(&save, &data, &lang))
        .await
        .map_err(|e| e.to_string())?
}

/// The title picture's row the save has reached (see `progress::title_reached`); `None` when there is no save yet
#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn save_title(profile: Option<String>) -> Result<Option<usize>, String> {
    progress::title_reached(&save_of(profile)?)
}

/// Title picture `row` as a JPEG `width` pixels wide, as raw bytes (see `progress::title_picture`).
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn title_picture(lang: String, row: usize, width: u32) -> Result<tauri::ipc::Response, String> {
    let data = data_dir(&load_settings());
    let bytes = tauri::async_runtime::spawn_blocking(move || progress::title_picture(&data, &lang, row, width))
        .await
        .map_err(|e| e.to_string())??;
    Ok(tauri::ipc::Response::new(bytes))
}

/// `None` when there was nothing new to back up
#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn back_up_save(profile: Option<String>) -> Result<Option<String>, String> {
    saves::back_up(&save_of(profile)?, false)
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn restore_save(profile: Option<String>, name: String) -> Result<(), String> {
    not_while_playing()?;
    saves::restore(&save_of(profile)?, &name)
}

/// Replaces a save with a file the player picked (a Switch SAVEDATA), backing up the current one.
#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn import_save(profile: Option<String>, file: PathBuf) -> Result<(), String> {
    not_while_playing()?;
    saves::import(&save_of(profile)?, &file)
}

/// A save (`name: None`) or one of its backups, to a file the player picked
#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn export_save(profile: Option<String>, name: Option<String>, to: PathBuf) -> Result<(), String> {
    saves::export(&save_of(profile)?, name.as_deref(), &to)
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn delete_backup(profile: Option<String>, name: String) -> Result<(), String> {
    saves::delete(&save_of(profile)?, &name)
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn save_profiles() -> Vec<saves::Profile> {
    saves::profiles(&home::get().savedata())
}

/// Each returns the profile's name as stored (trimmed); the picked save in launcher.json follows a rename or delete
#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn create_profile(name: String) -> Result<String, String> {
    saves::create(&home::get().savedata(), &name)
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn rename_profile(name: String, to: String) -> Result<String, String> {
    not_while_playing()?;
    let new = saves::rename(&home::get().savedata(), &name, &to)?;
    let mut settings = load_settings();
    if settings.save_profile.as_deref() == Some(name.as_str()) {
        settings.save_profile = Some(new.clone());
        store_settings(&settings)?;
    }
    Ok(new)
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn delete_profile(name: String) -> Result<(), String> {
    not_while_playing()?;
    saves::remove(&home::get().savedata(), &name)?;
    let mut settings = load_settings();
    if settings.save_profile.as_deref() == Some(name.as_str()) {
        settings.save_profile = None;
        store_settings(&settings)?;
    }
    Ok(())
}

/// The mods, each story patch with the installed languages it was made for
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn mods_list() -> Vec<mods::Mod> {
    tauri::async_runtime::spawn_blocking(|| {
        let settings = load_settings();
        let data = data_dir(&settings);
        // (reading and hashing a script is only worth it when a mod has a story patch)
        let story = mods::any_story(&data, &settings.mods);
        let scripts: Vec<(String, String)> = LANGUAGES
            .into_iter()
            .filter(|_| story)
            .filter(|lang| langs::installed(&data, lang).is_some())
            .filter_map(|lang| Some((lang.to_string(), script_hash(&data, lang)?)))
            .collect();
        mods::list(&data, &settings.mods, &scripts)
    })
    .await
    .unwrap_or_default()
}

/// The hash of a language's script, which story patches name (`script_text::script_hash`)
fn script_hash(data: &Path, lang: &str) -> Option<String> {
    let script = music::script(data, lang)?;
    Some(shin_core::format::scenario::script_text::script_hash(&script))
}

/// A warning when the picked save was last played with other story mods than the ones now on for `lang`
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn story_check(lang: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let settings = load_settings();
        let data = data_dir(&settings);
        let main = home::get().savedata();
        let savedata =
            saves::profile_save(&main, settings.save_profile.as_deref()).unwrap_or(main);
        let now = mods::story_mods(&data, &settings.mods, || script_hash(&data, &lang));
        mods::story_warning(&savedata, &now)
    })
    .await
    .ok()
    .flatten()
}

/// The order and on/off of every mod, top first, as the Mods tab shows them
#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn save_mods(order: Vec<mods::Entry>) -> Result<(), String> {
    let mut settings = load_settings();
    settings.mods = order;
    store_settings(&settings)
}

/// Copies a mod from a folder or a `.zip` and puts it on top, turned on; returns its name
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn add_mod(from: PathBuf) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let data = data_dir(&load_settings());
        let id = mods::add(&data, &from)?;
        // read after the copy, so mods turned on or off and settings changed meanwhile are kept
        let mut settings = load_settings();
        settings.mods = mods::order(&data, &settings.mods);
        settings.mods.retain(|e| e.id != id);
        settings.mods.insert(
            0,
            mods::Entry {
                id: id.clone(),
                on: true,
            },
        );
        store_settings(&settings)?;
        Ok(id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn remove_mod(id: String) -> Result<(), String> {
    // the game may have its files open
    not_while_playing()?;
    let mut settings = load_settings();
    mods::remove(&data_dir(&settings), &id)?;
    settings.mods.retain(|e| e.id != id);
    store_settings(&settings)
}

/// The mods folder, made if missing, for "Show folder"
#[cfg_attr(not(target_os = "ios"), tauri::command)]
fn mods_folder() -> Result<PathBuf, String> {
    let dir = mods::folder(&data_dir(&load_settings()));
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

#[cfg(not(target_os = "ios"))]
/// Installs the launcher (this program) and starts the installed copy, which takes over from here.
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn install_program(
    app: AppHandle,
    folder: PathBuf,
    menu: bool,
    desktop: bool,
) -> Result<(), String> {
    if home::get().managed {
        return Err("RecompLauncher installed Open Catbox.".into());
    }
    let choices = install::Choices {
        folder,
        menu,
        desktop,
    };
    let handle = app.clone();
    let exe = tauri::async_runtime::spawn_blocking(move || {
        install::install(&choices, &|label, f| emit(&handle, "install", label, f))
    })
    .await
    .map_err(|e| e.to_string())??;
    install::start(&exe, &[])?;
    app.exit(0);
    Ok(())
}

#[cfg(not(target_os = "ios"))]
/// Removes the installed launcher (once it has exited) and, if asked, the game data, languages, saves and settings.
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn uninstall_program(app: AppHandle, delete_data: bool) -> Result<(), String> {
    if home::get().managed {
        return Err("Remove Open Catbox in RecompLauncher.".into());
    }
    if !install::is_installed() {
        return Err("Only the installed Open Catbox can uninstall itself.".into());
    }
    let home = home::get();
    if delete_data {
        not_while_playing()?;
        home::delete_user_data(home, &data_dir(&load_settings()))?;
    }
    // the web view's data: in a portable home, and Tauri's default %LOCALAPPDATA%\<identifier>
    let webview: Vec<PathBuf> = home
        .webview()
        .into_iter()
        .chain(app.path().app_local_data_dir().ok())
        .collect();
    tauri::async_runtime::spawn_blocking(move || install::uninstall(&exe_dir(), &webview))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(not(target_os = "ios"))]
/// Downloads the new version through the updater, which checks its signature, and puts it in place. On Windows the
/// download is the new Setup, run with `--update <folder>`, which waits for this launcher to exit; on Linux and macOS
/// the updater replaces the AppImage, package or app itself, and the launcher restarts.
#[cfg_attr(not(target_os = "ios"), tauri::command)]
async fn install_update(app: AppHandle) -> Result<(), String> {
    // it installs every release itself, and keeps track of which one is installed
    if home::get().managed {
        return Err("RecompLauncher keeps Open Catbox up to date.".into());
    }
    use tauri_plugin_updater::UpdaterExt;
    let update = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?
        .ok_or("You have the latest version.")?;
    let mut done = 0;
    let progress = |chunk: usize, total: Option<u64>| {
        done += chunk;
        if let Some(total) = total {
            let fraction = done as f64 / total.max(1) as f64;
            emit(&app, "app-update", "Downloading", fraction);
        }
    };
    #[cfg(not(windows))]
    {
        update
            .download_and_install(progress, || {})
            .await
            .map_err(|e| e.to_string())?;
        app.restart();
    }
    #[cfg(windows)]
    {
        let bytes = update
            .download(progress, || {})
            .await
            .map_err(|e| e.to_string())?;
        run_setup_update(&app, &update.version, bytes)
    }
}

/// Windows: saves the downloaded Setup and starts it to replace this launcher
#[cfg(windows)]
fn run_setup_update(app: &AppHandle, version: &str, bytes: Vec<u8>) -> Result<(), String> {
    let update_version = version;
    let dir = std::env::temp_dir().join(format!("OpenCatbox-update-{update_version}"));
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let setup = dir.join("OpenCatbox-Setup.exe");
    fs::write(&setup, bytes).map_err(|e| format!("Cannot save the update: {e}"))?;
    // not installed (e.g. Setup run directly): the new Setup shows its install screen instead
    let args: Vec<OsString> = if install::is_installed() {
        vec!["--update".into(), exe_dir().into()]
    } else {
        vec![]
    };
    install::start(&setup, &args)?;
    app.exit(0);
    Ok(())
}

#[cfg(not(target_os = "ios"))]
/// The launcher: `main.rs` on PC, and the Android app's entry point (Tauri's mobile entry)
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // RecompLauncher's setup step and Play: no window
    #[cfg(not(target_os = "android"))]
    if let Some(code) = recomp::run(&std::env::args_os().skip(1).collect::<Vec<_>>()) {
        std::process::exit(code);
    }
    if let install::Mode::Update(folder) = start_mode() {
        install::run_update(folder);
        return;
    }
    // WebKitGTK's DMA-BUF renderer leaves the window blank on many systems (NVIDIA drivers, virtual machines,
    // WSL); the older path draws everywhere. Set before any thread starts, unless the player chose otherwise
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            // made here ("create": false in tauri.conf.json) so a portable home also holds the WebView2 data
            let config = app.config().app.windows[0].clone();
            let mut window = tauri::WebviewWindowBuilder::from_config(app.handle(), &config)?;
            if let Some(dir) = home::get().webview() {
                window = window.data_directory(dir);
            }
            window.build()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            #[cfg(target_os = "linux")]
            open_link,
            get_state,
            save_settings,
            set_graphics,
            migrate,
            check_game_folder,
            use_game_folder,
            release_notes,
            game_kind,
            run_setup,
            install_language,
            install_language_from,
            check_updates,
            version_history,
            launch,
            picked_path,
            move_data_dir,
            saves_state,
            save_progress,
            save_title,
            title_picture,
            send_save,
            send_status,
            stop_send,
            receive_save,
            accept_received,
            screenshots_list,
            screenshot_thumb,
            screenshot_image,
            delete_screenshot,
            share_screenshot,
            back_up_save,
            restore_save,
            import_save,
            export_save,
            delete_backup,
            save_profiles,
            create_profile,
            rename_profile,
            delete_profile,
            mods_list,
            save_mods,
            add_mod,
            remove_mod,
            mods_folder,
            story_check,
            music_tracks,
            music_track,
            music_settings,
            save_music_settings,
            install_program,
            uninstall_program,
            install_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running the launcher");
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    /// The AppImage's folders go, wherever in a list and however deep; what is not the AppImage's stays as it is, and so
    /// does the data folder that RecompLauncher keeps inside the unpacked AppImage
    #[test]
    fn programs_start_without_the_appimages_folders() {
        let app = std::env::temp_dir().join(format!("oc-appdir-{}", std::process::id()));
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(app.join("AppRun"), "").unwrap();
        let a = app.display();
        let clean = |set: &str, value: String| super::without_appimage(|name| (name == set).then(|| value.clone().into()));
        assert_eq!(
            clean("LD_LIBRARY_PATH", format!("{a}/usr/lib/:/opt/mine:{a}/usr/lib/x86_64-linux-gnu/::/usr/lib:")),
            [("LD_LIBRARY_PATH", Some("/opt/mine:/usr/lib".into())), ("GTK_THEME", None)]
        );
        assert_eq!(clean("GTK_PATH", format!("{a}//usr/lib/gtk-3.0")), [("GTK_PATH", None), ("GTK_THEME", None)]);
        assert_eq!(clean("LD_LIBRARY_PATH", "/opt/mine::usr/lib".into()), []);
        assert_eq!(clean("RECOMPLAUNCHER_DATA", format!("{a}/recompdata")), []);
        std::fs::remove_dir_all(app).unwrap();
    }
}

#[cfg(test)]
mod settings_tests {
    use super::Settings;

    #[test]
    fn the_launchers_language_is_kept() {
        // a launcher.json from before the setting: the system's language, and the rest as it was
        let old: Settings = serde_json::from_str(
            r#"{ "language": "enx", "fullscreen": true, "title_picture": 3 }"#,
        )
        .unwrap();
        assert_eq!(old.ui_language, None);
        assert_eq!(
            (old.language.as_deref(), old.fullscreen, old.title_picture),
            (Some("enx"), true, Some(3))
        );
        assert!(!serde_json::to_string(&old).unwrap().contains("ui_language"));

        // the page sends null for the system's
        let system: Settings = serde_json::from_str(r#"{ "ui_language": null }"#).unwrap();
        assert_eq!(system, Settings::default());

        for picked in ["en", "zh"] {
            let settings = Settings {
                ui_language: Some(picked.into()),
                ..old.clone()
            };
            let json = serde_json::to_value(&settings).unwrap();
            assert_eq!(json["ui_language"], picked);
            assert_eq!(serde_json::from_value::<Settings>(json).unwrap(), settings);
        }
    }

    /// A launcher.json edited by hand, or from a launcher with more languages: only this setting is dropped
    #[test]
    fn a_bad_launcher_language_leaves_the_other_settings() {
        let whole = Settings {
            data_dir: Some("D:/games/catbox".into()),
            language: Some("zh".into()),
            fullscreen: true,
            debug_logging: true,
            save_profile: Some("Second".into()),
            mods: vec![crate::mods::Entry {
                id: "Red menus".into(),
                on: true,
            }],
            migrated_from: Some("C:/old".into()),
            title_picture: Some(3),
            ui_language: Some("zh".into()),
        };
        let kept = Settings {
            ui_language: None,
            ..whole.clone()
        };
        for bad in [
            "false",
            "1",
            "1.5",
            "{}",
            r#"{ "id": "zh" }"#,
            r#"["zh"]"#,
            r#""fr""#,
            r#""""#,
            r#""ZH""#,
            "null",
        ] {
            let mut json = serde_json::to_value(&whole).unwrap();
            json["ui_language"] = serde_json::from_str(bad).unwrap();
            // as `load_settings` reads the file
            let read: Settings = serde_json::from_str(&json.to_string()).unwrap();
            assert_eq!(read, kept, "{bad}");
        }
    }
}

#[cfg(test)]
mod graphics_tests {
    use super::{read_graphics, write_graphics};

    #[test]
    fn graphics_backend_round_trip() {
        let dir = std::env::temp_dir().join(format!("oc-graphics-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("graphics.txt");

        assert_eq!(read_graphics(&dir), "auto");

        write_graphics(&dir, "gl").unwrap();
        assert_eq!(read_graphics(&dir), "gl");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "gl");

        write_graphics(&dir, "vulkan").unwrap();
        assert_eq!(read_graphics(&dir), "vulkan");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "vulkan");

        write_graphics(&dir, "auto").unwrap();
        assert_eq!(read_graphics(&dir), "auto");
        assert!(!file.exists());
        // Removing again when already absent stays ok
        write_graphics(&dir, "auto").unwrap();

        assert!(write_graphics(&dir, "invalid").is_err());

        std::fs::write(&file, "  GL \n").unwrap();
        assert_eq!(read_graphics(&dir), "gl");

        std::fs::write(&file, "unknown").unwrap();
        assert_eq!(read_graphics(&dir), "auto");

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
