//! RecompLauncher (recomplauncher.com) installs and updates ports from their GitHub releases and sets them up from
//! the player's own copy, as the `recomplauncher.json` in each release describes. It starts this program with
//! `RECOMPLAUNCHER=1` and a data folder of the game's own, `RECOMPLAUNCHER_DATA`, which is then the launcher's home
//! (see `home.rs`); the updater, installing, uninstalling and moving the data out of that folder are off. Two command
//! lines have no window:
//!
//! - `--prepare --game=<base NSP, XCI or .nup> [--update=<1.0.3 update NSP>] [--prod-keys=<file>]
//!   [--title-keys=<file>] [--translation=<id>]...`, its setup step: what a stopped run left is removed, then the
//!   setup screen's setup (`setup.rs`), then the translations ticked. It prints `progress <0 to 1> <text>` lines,
//!   `wrong-input <input> <reason>` for a file of the player's that is wrong, and the reason last when it fails.
//!   When the game is already unpacked it needs no copy, except to add Japanese (from the update, or from the game
//!   file when it holds the update).
//! - `--play [--lang=<id>] [--fullscreen]`: the Play button's start (`launch`), waiting for the game and exiting with
//!   its code; 2 when the game or a language isn't set up, 1 when it can't start. Full screen too in RecompLauncher's
//!   Big Picture mode. RecompLauncher's Stop ends only this process, so the game ends with it: on Windows through a
//!   job object, on Linux and macOS by taking this process's place.

use std::cell::RefCell;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::PathBuf;

use crate::{langs, setup};

/// Started by RecompLauncher
pub fn active() -> bool {
    std::env::var_os("RECOMPLAUNCHER").is_some_and(|v| v == "1")
}

/// The game's data folder RecompLauncher gives (`<install>/recompdata`)
pub fn data_dir() -> Option<PathBuf> {
    std::env::var_os("RECOMPLAUNCHER_DATA")
        .filter(|v| active() && !v.is_empty())
        .map(PathBuf::from)
}

/// Runs `--prepare` or `--play` and returns the exit code; `None` for any other command line (the window)
pub fn run(args: &[OsString]) -> Option<i32> {
    match args.first().and_then(|a| a.to_str()) {
        Some("--prepare") => Some(prepare(&args[1..])),
        Some("--play") => Some(play(&args[1..])),
        _ => None,
    }
}

/// The values of `--name=<value>` arguments (empty ones left out)
fn values<'a>(args: &'a [OsString], name: &'a str) -> impl Iterator<Item = &'a OsStr> + 'a {
    args.iter().filter_map(move |a| {
        let rest = a
            .as_encoded_bytes()
            .strip_prefix(name.as_bytes())?
            .strip_prefix(b"=")?;
        // SAFETY: split right after an ASCII '=', where the encoding allows it
        Some(unsafe { OsStr::from_encoded_bytes_unchecked(rest) }).filter(|v| !v.is_empty())
    })
}

fn value(args: &[OsString], name: &str) -> Option<PathBuf> {
    values(args, name).next().map(PathBuf::from)
}

/// Prints `reason` (last, where RecompLauncher's short log shows it) and returns the failure code
fn fail(reason: impl std::fmt::Display) -> i32 {
    println!("{reason}");
    1
}

/// Progress lines, one per change of the text or of the percentage, rather than one per block copied
fn progress_printer() -> impl Fn(&str, f64) {
    let last = RefCell::new((String::new(), -1i64));
    move |label: &str, fraction: f64| {
        let percent = (fraction.clamp(0.0, 1.0) * 100.0) as i64;
        let mut last = last.borrow_mut();
        if last.0 != label || last.1 != percent {
            println!("progress {:.2} {label}", percent as f64 / 100.0);
            *last = (label.to_string(), percent);
        }
    }
}

fn prepare(args: &[OsString]) -> i32 {
    let data = crate::data_dir(&crate::load_settings());
    if let Err(e) = fs::create_dir_all(&data) {
        return fail(format!(
            "Cannot create the data folder {}: {e}",
            data.display()
        ));
    }
    // what a stopped run left (RecompLauncher ends the whole process); the steps below clear only their own
    let _ = fs::remove_dir_all(data.join(".setup"));
    for id in crate::LANGUAGES {
        let _ = fs::remove_file(data.join("languages").join(format!("{id}.zip.part")));
        let _ = fs::remove_dir_all(data.join("languages").join(format!("{id}.new")));
    }
    let progress = progress_printer();
    let update = value(args, "--update");
    let mut changed = false;

    // the setup runs again after every release of RecompLauncher's: what it unpacked before is still good
    let unpacked = data.join("data.rom").is_file();
    let (game, prod_keys) = (value(args, "--game"), value(args, "--prod-keys"));
    // the update picked on its own, or one inside the game file (a .nup or a merged dump)
    let japanese_missing = langs::installed(&data, "ja").is_none()
        && (update.is_some()
            || game
                .as_deref()
                .is_some_and(|g| setup::holds_update(g, prod_keys.as_deref())));
    if !unpacked || japanese_missing {
        let Some(base) = game else {
            if unpacked {
                // the update was added after RecompLauncher let go of the copy: Japanese is built from both
                println!("wrong-input game Japanese is unpacked from the base game and the update together.");
                return fail("Choose your copy of the game again to add Japanese.");
            }
            return fail("The game isn't unpacked yet: choose your copy of the game.");
        };
        // (prod.keys missing for an .nsp or .xci is setup's error, which names prod.keys)
        let input = setup::Input {
            base,
            update,
            prod_keys,
            title_keys: value(args, "--title-keys"),
        };
        let step = RefCell::new(String::new());
        let result = setup::run(&data, &input, &|label, fraction| {
            *step.borrow_mut() = label.to_string();
            progress(label, fraction);
        });
        match result {
            Ok(warnings) => warnings.iter().for_each(|w| println!("{w}")),
            Err(e) => {
                if let Some(id) = wrong_input(&e, &step.borrow()) {
                    println!("wrong-input {id} {e}");
                }
                return fail(e);
            }
        }
        changed = true;
    }

    for id in values(args, "--translation") {
        let id = id.to_string_lossy();
        if let Err(e) = langs::repo(&id) {
            return fail(e);
        }
        let label = format!("Downloading the {id} translation");
        let download = || langs::install(&data, &id, &|f| progress(&label, f));
        match langs::installed(&data, &id) {
            None => match download() {
                Ok(_) => changed = true,
                Err(e) => {
                    return fail(format!("The {id} translation could not be downloaded: {e}"))
                }
            },
            // a newer release of the translation; without one (offline), the installed one stays
            Some(tag) => match langs::latest(&id) {
                Ok(latest) if latest.tag != tag => match download() {
                    Ok(_) => changed = true,
                    Err(e) => println!("The {id} translation stays at {tag}: {e}"),
                },
                _ => {}
            },
        }
    }

    if crate::LANGUAGES
        .iter()
        .all(|id| langs::installed(&data, id).is_none())
    {
        return fail(
            "No language is set up: tick a translation, or add the 1.0.3 update for Japanese.",
        );
    }
    println!(
        "progress 1 {}",
        if changed { "Ready" } else { "Already built" }
    );
    0
}

/// Which of the player's files an error of the setup is about: by what it names, else by the step it stopped in
/// (only the reading steps, which also read an update inside the game file: a failed extraction is the disk's, not
/// the file's, unless the game file is damaged)
fn wrong_input(error: &str, step: &str) -> Option<&'static str> {
    if error.contains("prod.keys") {
        Some("prod")
    } else if error.contains("title.keys") {
        Some("title")
    } else if error.starts_with("The game file") || step == "Reading the base game" {
        Some("game")
    } else if error.starts_with("The update file was not found") || step == "Reading the update" {
        Some("update")
    } else {
        None
    }
}

fn play(args: &[OsString]) -> i32 {
    let settings = crate::load_settings();
    let data = crate::data_dir(&settings);
    let installed = |id: &str| langs::installed(&data, id).is_some();
    // the language picked on RecompLauncher's page, else the last one played, else the first set up
    let lang = values(args, "--lang")
        .map(|l| l.to_string_lossy().into_owned())
        .chain(settings.language.clone())
        .chain(crate::LANGUAGES.iter().map(|l| l.to_string()))
        .find(|l| installed(l));
    let Some(lang) = lang.filter(|_| data.join("data.rom").is_file()) else {
        eprintln!("The game or its language isn't set up: set the game up again.");
        return 2;
    };
    let fullscreen = args.iter().any(|a| a == "--fullscreen")
        || std::env::var_os("RECOMPLAUNCHER_MODE").is_some_and(|m| m == "bigpicture");
    match crate::launch_with(lang, fullscreen.then_some(true), true) {
        Ok(_) => crate::wait_for_game(),
        // not 2: RecompLauncher's message for 2 tells the player to set the game up again
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_and_wrong_inputs() {
        let args: Vec<OsString> = [
            "--game=C:\\a b\\x.nsp",
            "--update=",
            "--translation=en",
            "--translation=enx",
        ]
        .map(OsString::from)
        .to_vec();
        assert_eq!(
            value(&args, "--game"),
            Some(PathBuf::from("C:\\a b\\x.nsp"))
        );
        assert_eq!(value(&args, "--update"), None, "an empty value is no value");
        assert_eq!(value(&args, "--gam"), None, "the whole name only");
        assert_eq!(
            values(&args, "--translation").collect::<Vec<_>>(),
            ["en", "enx"]
        );

        assert_eq!(
            wrong_input("This prod.keys has no header_key.", "Reading the update"),
            Some("prod")
        );
        assert_eq!(
            wrong_input(
                "prod.keys is needed for an .nsp or .xci file.",
                "Reading the base game"
            ),
            Some("prod")
        );
        assert_eq!(
            wrong_input("This is the 1.0.3 update.", "Reading the base game"),
            Some("game")
        );
        assert_eq!(
            wrong_input("This is the base game.", "Reading the update"),
            Some("update")
        );
        // an update inside the game file is read in the base game's step
        assert_eq!(
            wrong_input(
                "The update's RomFS has no patch.rom.",
                "Reading the base game"
            ),
            Some("game")
        );
        assert_eq!(
            wrong_input(
                "The game file is damaged: its data.rom doesn't match its checksum. Copy it again.",
                "Extracting data.rom"
            ),
            Some("game")
        );
        assert_eq!(
            wrong_input(
                "Extracting data.rom failed: disk full",
                "Extracting data.rom"
            ),
            None
        );
        assert_eq!(wrong_input("Not enough free space in D:\\.", ""), None);
    }
}
