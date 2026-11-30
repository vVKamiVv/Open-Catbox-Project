//! Android (`research/docs/android-port.md`): the game started from `android_main` (the `shin-android` library), with
//! the folders the PC launcher would pass on its command line taken from the app's own storage:
//!
//! ```text
//! <files>/                       the app's external files folder (Android/data/<package>/files)
//!   data/                        the game data, laid out as the PC launcher's (data.rom, languages/<lang>/...)
//!   launch.txt                   the launcher's command line for the game, one argument a line; without it:
//!   language.txt                 the language to play (en, enx, ja); else the first one installed
//!   saves/SAVEDATA, settings.json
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
use tracing_subscriber::{EnvFilter, Layer as _, layer::SubscriberExt as _, util::SubscriberInitExt as _};
use winit::platform::android::activity::AndroidApp;

use crate::cli::Cli;

/// The app, for the settings that live outside the game ([`apply_settings`])
static APP: OnceLock<AndroidApp> = OnceLock::new();

pub fn main(app: AndroidApp) {
    let _ = APP.set(app.clone());
    let Some(files) = app.external_data_path().or_else(|| app.internal_data_path()) else {
        return;
    };
    init_logging(&files.join("logs"));

    let data = files.join("data");
    let saves = files.join("saves");
    let _ = fs::create_dir_all(&saves);
    let chosen = fs::read_to_string(files.join("language.txt")).ok();
    let language = chosen
        .as_deref()
        .map(str::trim)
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
        args.extend(["--settings".into(), saves.join("settings.json").into_os_string()]);
    }
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) => {
            error!("{e}");
            return;
        }
    };
    crate::run(cli, app);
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
                .with_filter(EnvFilter::new("info")),
        )
        .init();
    std::panic::set_hook(Box::new(|info| error!("{info}")));
}

/// The Advanced tab's phone settings that Android applies: the screen staying on (a window flag) and the status bar
/// (`GameActivity.setStatusBarShown`, in Java). Called when the settings are loaded and when they change.
pub fn apply_settings(settings: &crate::port_settings::PortSettings) {
    use winit::platform::android::activity::WindowManagerFlags as Flags;
    let Some(app) = APP.get() else {
        return;
    };
    let keep = Flags::KEEP_SCREEN_ON;
    if settings.keep_screen_on {
        app.set_window_flags(keep, Flags::empty());
    } else {
        app.set_window_flags(Flags::empty(), keep);
    }

    // SAFETY: android-activity's pointers to the JavaVM and the activity live as long as the app
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };
    let activity = unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr().cast()) };
    let shown = jni::objects::JValue::Bool(settings.status_bar.into());
    if let Err(e) = env.call_method(&activity, "setStatusBarShown", "(Z)V", &[shown]) {
        // e.g. started as Android's plain NativeActivity (testing by hand), which has no such method
        let _ = env.exception_clear();
        tracing::warn!("Cannot show or hide the status bar: {e}");
    }
}
