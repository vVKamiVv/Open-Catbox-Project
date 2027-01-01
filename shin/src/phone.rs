//! What Android and iOS share: the app's folder, laid out as in `android.rs` (on iOS in the app's Documents), and the
//! log file in it. On Android the game's command line is made from that folder; on iOS the launcher gives it.

use std::{fs, path::Path, sync::Mutex};

use tracing::error;
use tracing_subscriber::{
    EnvFilter, Layer as _, layer::SubscriberExt as _, util::SubscriberInitExt as _,
};

/// The command line the PC launcher would give the game, for the app folder `files`
#[cfg(target_os = "android")]
pub fn args(files: &Path) -> Vec<std::ffi::OsString> {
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
        .chain(["en", "enx", "ja", "zh"])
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
    args
}

/// Logs to `logs/shin.log` (a new one each run, the last 4 kept), panics included: phones show programs no console
pub fn init_logging(logs: &Path) {
    let _ = fs::create_dir_all(logs);
    // the last 5 runs' logs: shin.log is the newest, then shin.1.log to shin.4.log
    for i in (1..4).rev() {
        let _ = fs::rename(logs.join(format!("shin.{i}.log")), logs.join(format!("shin.{}.log", i + 1)));
    }
    let _ = fs::rename(logs.join("shin.log"), logs.join("shin.1.log"));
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
