//! iOS (`research/docs/ios-port.md`): the game, its folder laid out as on Android (`android.rs`) in the app's
//! Documents, which the Files app shows (`UIFileSharingEnabled`). Without game data there, the app sets the game up
//! from the player's NSPs and keys put in the same folder, with the launcher's setup and English patch download
//! (`launcher/src/setup.rs`, `langs.rs`), or a data folder set up on a PC can be copied in instead. The launcher
//! itself is a later step.

use std::{
    cell::Cell,
    fs,
    path::{Path, PathBuf},
};

use clap::Parser as _;
use objc2::{MainThreadMarker, rc::Retained};
use objc2_foundation::NSString;
use objc2_ui_kit::{NSTextAlignment, UIApplication, UIColor, UILabel, UIView, UIViewAutoresizing};
use tracing::{error, info, warn};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    raw_window_handle::{HasWindowHandle as _, RawWindowHandle},
    window::{Window, WindowId},
};

use crate::{cli::Cli, setup};

const NO_DATA: &str = "No game found.\n\nIn the Files app, put the game's .nsp files (the base game and its 1.0.3 \
update), prod.keys and title.keys in On My iPhone > Open Catbox, then open the app again.";

pub fn main() {
    // the app's sandbox; Documents is the folder the Files app shows
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let files = PathBuf::from(home).join("Documents");
    crate::phone::init_logging(&files.join("logs"));
    start_audio_session();

    let data = files.join("data");
    if !data.join("data.rom").is_file() {
        let event_loop = EventLoop::<String>::with_user_event().build().unwrap();
        let text = match dump(&files) {
            Some(input) => {
                let proxy = event_loop.create_proxy();
                std::thread::spawn(move || {
                    set_up(&data, &input, &|text| {
                        let _ = proxy.send_event(text);
                    })
                });
                "Setting up the game…".to_string()
            }
            None => {
                error!(
                    "No data.rom in {}, and no NSP and prod.keys",
                    data.display()
                );
                NO_DATA.to_string()
            }
        };
        // never returns: iOS ends the app itself
        let _ = event_loop.run_app(&mut Message {
            text,
            window: None,
            label: None,
        });
        return;
    }
    match Cli::try_parse_from(crate::phone::args(&files)) {
        Ok(cli) => crate::run(cli),
        Err(e) => error!("{e}"),
    }
}

/// The player's dump in `files`: the largest NSP is the base game, the next the update; prod.keys is required
fn dump(files: &Path) -> Option<setup::Input> {
    let mut nsps: Vec<(u64, PathBuf)> = fs::read_dir(files)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("nsp"))
        })
        .map(|path| (path.metadata().map_or(0, |m| m.len()), path))
        .collect();
    nsps.sort();
    let (_, base) = nsps.pop()?;
    let prod_keys = files.join("prod.keys");
    let title_keys = files.join("title.keys");
    prod_keys.is_file().then(|| setup::Input {
        base,
        update: nsps.pop().map(|(_, path)| path),
        prod_keys,
        title_keys: title_keys.is_file().then_some(title_keys),
    })
}

/// The launcher's setup, then its English patch, telling the screen how far it got
fn set_up(data: &Path, input: &setup::Input, show: &dyn Fn(String)) {
    let _ = fs::create_dir_all(data);
    let last = Cell::new(String::new());
    let step = |label: &str, done: f64| {
        let text = format!(
            "Setting up the game. Keep the app open.\n\n{label}: {}%",
            (done * 100.0) as u32
        );
        // the setup reports every few MB; the screen only needs a new percent
        if last.replace(text.clone()) != text {
            show(text);
        }
    };
    let started = std::time::Instant::now();
    match setup::run(data, input, &step) {
        Ok(warnings) => {
            info!("Setup took {:?}", started.elapsed());
            warnings.iter().for_each(|w| warn!("{w}"));
        }
        Err(e) => {
            error!("Setup failed: {e}");
            return show(format!("Setup failed.\n\n{e}"));
        }
    }
    let started = std::time::Instant::now();
    let english = crate::langs::install(data, "en", &|done| {
        step("Downloading the English patch", done)
    });
    let english = match english {
        Ok(tag) => {
            info!(
                "The English patch {tag} is installed, in {:?}",
                started.elapsed()
            );
            ""
        }
        Err(e) => {
            warn!("The English patch, after {:?}: {e}", started.elapsed());
            "\n\nThe English patch could not be downloaded, so the game is in Japanese."
        }
    };
    show(format!(
        "The game is set up.{english}\n\nClose the app (swipe it away) and open it again. The .nsp files can be \
         deleted now."
    ));
}

/// Playback: the sound plays with the ring switch on silent, as in a video player
fn start_audio_session() {
    use objc2_avf_audio::{AVAudioSession, AVAudioSessionCategoryPlayback};
    // SAFETY: the shared session and its category constant, as Apple's documentation uses them
    unsafe {
        let session = AVAudioSession::sharedInstance();
        if let Some(category) = AVAudioSessionCategoryPlayback {
            if let Err(e) = session.setCategory_error(category) {
                warn!("Setting the audio session's category failed: {e:?}");
            }
        }
        if let Err(e) = session.setActive_error(true) {
            warn!("Starting the audio session failed: {e:?}");
        }
    }
}

/// The Advanced tab's "Keep screen on"; called on the main thread, where the game runs
pub fn apply_settings(settings: &crate::port_settings::PortSettings) {
    if let Some(mtm) = MainThreadMarker::new() {
        UIApplication::sharedApplication(mtm).setIdleTimerDisabled(settings.keep_screen_on);
    }
}

/// A window with a message in it: no game, or the setup's progress (sent as user events from its thread)
struct Message {
    text: String,
    window: Option<Window>,
    label: Option<Retained<UILabel>>,
}

impl ApplicationHandler<String> for Message {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let window = event_loop
            .create_window(Window::default_attributes())
            .unwrap();
        if let (Ok(handle), Some(mtm)) = (window.window_handle(), MainThreadMarker::new()) {
            // the screen stays on through a setup of several minutes
            UIApplication::sharedApplication(mtm).setIdleTimerDisabled(true);
            if let RawWindowHandle::UiKit(handle) = handle.as_raw() {
                // SAFETY: winit's view, alive as long as the window
                let view: &UIView = unsafe { handle.ui_view.cast().as_ref() };
                let label = UILabel::new(mtm);
                label.setText(Some(&NSString::from_str(&self.text)));
                label.setNumberOfLines(0);
                label.setTextAlignment(NSTextAlignment::Center);
                // SAFETY: a plain colour
                unsafe { label.setTextColor(Some(&UIColor::whiteColor())) };
                label.setBackgroundColor(Some(&UIColor::blackColor()));
                label.setFrame(view.bounds());
                label.setAutoresizingMask(
                    UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight,
                );
                view.addSubview(&label);
                self.label = Some(label);
            }
        }
        self.window = Some(window);
    }

    fn user_event(&mut self, _: &ActiveEventLoop, text: String) {
        if let Some(label) = &self.label {
            label.setText(Some(&NSString::from_str(&text)));
        }
        self.text = text;
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}
