//! Android (`research/docs/android-port.md`): the game started from `android_main` (the `shin-android` library), with
//! the folders the PC launcher would pass on its command line taken from the app's own storage:
//!
//! ```text
//! <files>/                       the app's external files folder (Android/data/<package>/files)
//!   data/                        the game data, laid out as the PC launcher's (data.rom, languages/<lang>/...)
//!   launch.txt                   the launcher's command line for the game, one argument a line; without it:
//!   language.txt                 the language to play (en, enx, ja); else the first one installed
//!   saves/SAVEDATA, settings.json
//!   log-filter.txt               the log filter, when the launcher's debug logging is on (else "info")
//!   graphics.txt                 the wgpu backend to use (gl after Vulkan lost the device; see choose_graphics)
//!   exports/                     gallery exports, until MediaStore moves them to Pictures, Music and Movies
//!   logs/shin.log                this run's log (Android shows programs no console)
//! ```
//!
//! The launcher (the same app) sets the folder up and writes `launch.txt`; for testing, a data folder the PC launcher
//! set up can be copied there by hand (`adb push`) instead.

use std::{
    fs,
    path::Path,
    sync::{Mutex, OnceLock},
};

use clap::Parser as _;
use tracing::error;
use tracing_subscriber::{
    EnvFilter, Layer as _, layer::SubscriberExt as _, util::SubscriberInitExt as _,
};
use winit::platform::android::activity::AndroidApp;

use crate::cli::Cli;
use jni::objects::{JObject, JValue};

/// The app, for the settings that live outside the game ([`apply_settings`])
static APP: OnceLock<AndroidApp> = OnceLock::new();

pub fn main(app: AndroidApp) {
    let _ = APP.set(app.clone());
    let Some(files) = app
        .external_data_path()
        .or_else(|| app.internal_data_path())
    else {
        return;
    };
    init_logging(&files.join("logs"));
    choose_graphics(&files.join("graphics.txt"));

    let data = files.join("data");
    let saves = files.join("saves");
    let _ = fs::create_dir_all(&saves);
    let chosen = fs::read_to_string(files.join("language.txt")).ok();
    let language = chosen
        .as_deref()
        .map(str::trim)
        // an empty file would name the `languages` folder itself
        .filter(|lang| !lang.is_empty())
        .into_iter()
        .chain(["en", "enx", "ja"])
        .map(|lang| data.join("languages").join(lang))
        .find(|dir| dir.is_dir());

    let mut args: Vec<std::ffi::OsString> = vec!["shin".into()];
    // the launcher's command line, one argument a line
    if let Ok(launch) = fs::read_to_string(files.join("launch.txt")) {
        args.extend(launch.lines().filter(|l| !l.is_empty()).map(Into::into));
    } else {
        args.extend(["--assets-dir".into(), data.into_os_string()]);
        if let Some(language) = language {
            args.extend(["--patch-dir".into(), language.clone().into_os_string()]);
            args.extend(["--exefs".into(), language.join("exefs").into_os_string()]);
        }
        args.extend(["--savedata".into(), saves.join("SAVEDATA").into_os_string()]);
        args.extend([
            "--settings".into(),
            saves.join("settings.json").into_os_string(),
        ]);
    }
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) => {
            error!("{e}");
            return;
        }
    };
    crate::run(cli, app);
    // the game's process (`:game`) is its own: ended here, the next Play starts a fresh one. Android would keep it
    // cached instead, and a second start in it cannot set up the log or winit's event loop again (a black window)
    std::process::exit(0);
}

/// The graphics backend: `graphics.txt` holds `gl` (OpenGL ES) or `vulkan` when one is chosen; else wgpu picks,
/// Vulkan where the phone has it. Some phones' Vulkan drivers fail on the first frames (an Adreno 610 lost its device
/// on the opening movie), so when the driver gives up under Vulkan, the panic hook writes `gl` for the next start
fn choose_graphics(file: &Path) {
    let chosen = fs::read_to_string(file).unwrap_or_default();
    let chosen = chosen.trim().to_ascii_lowercase();
    if !chosen.is_empty() {
        tracing::info!("Graphics: {chosen} (graphics.txt)");
        // SAFETY: before any other thread of the game starts; wgpu reads it when it starts (`Backends::from_env`)
        unsafe { std::env::set_var("WGPU_BACKEND", &chosen) };
    }
    if chosen == "gl" {
        return;
    }
    let file = file.to_path_buf();
    let log = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log(info);
        let message = info.to_string();
        if message.contains("device is lost") || message.contains("Device lost") || message.contains("DeviceLost") {
            let _ = fs::write(&file, "gl");
            error!("The graphics driver failed under Vulkan: the next start uses OpenGL ES (graphics.txt)");
        }
    }));
}

/// Logs to `logs/shin.log` (a new one each run), panics included
fn init_logging(logs: &Path) {
    let _ = fs::create_dir_all(logs);
    let Ok(file) = fs::File::create(logs.join("shin.log")) else {
        return;
    };
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(Mutex::new(file))
                // the launcher's "Debug logging" setting writes `log-filter.txt` next to `logs/`
                .with_filter(EnvFilter::new(
                    fs::read_to_string(logs.with_file_name("log-filter.txt"))
                        .map(|f| f.trim().to_string())
                        .unwrap_or_else(|_| "info".into()),
                )),
        )
        .init();
    std::panic::set_hook(Box::new(|info| error!("{info}")));
}

/// The Advanced tab's phone settings that Android applies: the screen staying on and the status bar, both by
/// `GameActivity.applySettings` (Java). Called when the settings are loaded and when they change.
// (not `AndroidApp::set_window_flags`: it takes a write lock on the app, which winit holds for reading while it
// hands the game events, so from the game it never returns)
pub fn apply_settings(settings: &crate::port_settings::PortSettings) {
    let Some(app) = APP.get() else {
        return;
    };
    // SAFETY: android-activity's pointers to the JavaVM and the activity live as long as the app
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let args = [
        JValue::Bool(settings.keep_screen_on.into()),
        JValue::Bool(settings.status_bar.into()),
    ];
    if let Err(e) = env.call_method(&activity, "applySettings", "(ZZ)V", &args) {
        // e.g. started as Android's plain NativeActivity (testing by hand), which has no such method
        let _ = env.exception_clear();
        tracing::warn!("Cannot apply the phone settings: {e}");
    }
}

/// Where the galleries' exports are written first: `exports/` in the app's files folder, then moved to the shared
/// folders by [`publish`]
pub fn export_dir() -> Option<std::path::PathBuf> {
    Some(APP.get()?.external_data_path()?.join("exports"))
}

/// Moves an exported file (under [`export_dir`]) into the phone's shared Pictures, Music or Movies folder through
/// Android's MediaStore, where the Gallery and Files apps show it, and returns that folder as they name it
/// ("Pictures/Umineko/..."). Where MediaStore refuses (Android 9 has no folders for it), the file stays where it is.
pub fn publish(file: &Path) -> anyhow::Result<std::path::PathBuf> {
    use anyhow::Context as _;
    let kept = || file.parent().unwrap_or(file).to_path_buf();
    let rel = file
        .strip_prefix(export_dir().context("no export folder")?)
        .context("not an export")?;
    let ext = file
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let (collection, top, mime) = match ext.as_str() {
        "png" => (
            "android/provider/MediaStore$Images$Media",
            "Pictures",
            "image/png",
        ),
        "wav" => (
            "android/provider/MediaStore$Audio$Media",
            "Music",
            "audio/wav",
        ),
        "mp4" => (
            "android/provider/MediaStore$Video$Media",
            "Movies",
            "video/mp4",
        ),
        _ => return Ok(kept()),
    };
    let dir = Path::new(top).join(rel.parent().unwrap_or(Path::new("")));
    let name = file
        .file_name()
        .context("no name")?
        .to_string_lossy()
        .into_owned();
    let (fd, item) = match media_store_file(collection, &dir, &name, mime) {
        Ok(created) => created,
        Err(e) => {
            tracing::warn!(
                "MediaStore refused {}: {e}; kept in the app's folder",
                file.display()
            );
            return Ok(kept());
        }
    };
    // SAFETY: detachFd handed this process the descriptor to own
    let mut out = std::fs::File::from(unsafe {
        <std::os::fd::OwnedFd as std::os::fd::FromRawFd>::from_raw_fd(fd)
    });
    std::io::copy(&mut fs::File::open(file)?, &mut out)
        .context("copying into the shared folder")?;
    drop(out);
    // written: MediaStore reads the finished file now (its size, its length), which writing through the
    // descriptor does not tell it
    if let Err(e) = with_resolver(|env, resolver| {
        let values = content_values(env, &[], &[("is_pending", 0)])?;
        env.call_method(
            resolver,
            "update",
            "(Landroid/net/Uri;Landroid/content/ContentValues;Ljava/lang/String;[Ljava/lang/String;)I",
            &[
                JValue::Object(item.as_obj()),
                JValue::Object(&values),
                JValue::Object(&JObject::null()),
                JValue::Object(&JObject::null()),
            ],
        )?;
        Ok(())
    }) {
        tracing::warn!("MediaStore did not take {name} as finished: {e}");
    }
    let _ = fs::remove_file(file);
    tracing::info!("Saved {} to {}", name, dir.display());
    Ok(dir)
}

/// Runs `f` with the app's ContentResolver on this thread
fn with_resolver<R>(
    f: impl FnOnce(&mut jni::JNIEnv, &JObject) -> jni::errors::Result<R>,
) -> anyhow::Result<R> {
    let app = APP.get().ok_or_else(|| anyhow::anyhow!("no app"))?;
    // SAFETY: android-activity's pointers to the JavaVM and the activity live as long as the app
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }?;
    let mut env = vm.attach_current_thread()?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result = env
        .call_method(
            &activity,
            "getContentResolver",
            "()Landroid/content/ContentResolver;",
            &[],
        )
        .and_then(|r| r.l())
        .and_then(|resolver| f(&mut env, &resolver));
    if result.is_err() {
        let _ = env.exception_clear();
    }
    Ok(result?)
}

/// A ContentValues of text and number columns
fn content_values<'a>(
    env: &mut jni::JNIEnv<'a>,
    texts: &[(&str, &str)],
    numbers: &[(&str, i32)],
) -> jni::errors::Result<JObject<'a>> {
    let values = env.new_object("android/content/ContentValues", "()V", &[])?;
    for &(key, value) in texts {
        let (key, value) = (env.new_string(key)?, env.new_string(value)?);
        env.call_method(
            &values,
            "put",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[JValue::Object(&key), JValue::Object(&value)],
        )?;
    }
    for &(key, value) in numbers {
        let key = env.new_string(key)?;
        let value = env
            .call_static_method(
                "java/lang/Integer",
                "valueOf",
                "(I)Ljava/lang/Integer;",
                &[JValue::Int(value)],
            )?
            .l()?;
        env.call_method(
            &values,
            "put",
            "(Ljava/lang/String;Ljava/lang/Integer;)V",
            &[JValue::Object(&key), JValue::Object(&value)],
        )?;
    }
    Ok(values)
}

/// A new, pending file in a MediaStore collection, in `dir` (relative to the shared storage), open for writing, and
/// its entry (to mark it finished)
fn media_store_file(
    collection: &str,
    dir: &Path,
    name: &str,
    mime: &str,
) -> anyhow::Result<(i32, jni::objects::GlobalRef)> {
    let relative = format!("{}/", dir.to_string_lossy());
    with_resolver(|env, resolver| {
        let values = content_values(
            env,
            &[
                ("_display_name", name),
                ("mime_type", mime),
                ("relative_path", relative.as_str()),
            ],
            &[("is_pending", 1)],
        )?;
        let collection = env
            .get_static_field(collection, "EXTERNAL_CONTENT_URI", "Landroid/net/Uri;")?
            .l()?;
        let item = env
            .call_method(
                resolver,
                "insert",
                "(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;",
                &[JValue::Object(&collection), JValue::Object(&values)],
            )?
            .l()?;
        let mode = env.new_string("w")?;
        let pfd = env
            .call_method(
                resolver,
                "openFileDescriptor",
                "(Landroid/net/Uri;Ljava/lang/String;)Landroid/os/ParcelFileDescriptor;",
                &[JValue::Object(&item), JValue::Object(&mode)],
            )?
            .l()?;
        let fd = env.call_method(&pfd, "detachFd", "()I", &[])?.i()?;
        Ok((fd, env.new_global_ref(item)?))
    })
}
