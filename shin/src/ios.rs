//! iOS (`research/docs/ios-port.md`): the game alone, its folder laid out as on Android (`android.rs`) in the app's
//! Documents, which the Files app shows (`UIFileSharingEnabled`), so a data folder and save set up on a PC can be
//! copied in. The launcher is a later step.

use std::path::PathBuf;

use clap::Parser as _;
use objc2::MainThreadMarker;
use objc2_foundation::NSString;
use objc2_ui_kit::{NSTextAlignment, UIApplication, UIColor, UILabel, UIView, UIViewAutoresizing};
use tracing::{error, warn};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    raw_window_handle::{HasWindowHandle as _, RawWindowHandle},
    window::{Window, WindowId},
};

use crate::cli::Cli;

const NO_DATA: &str = "No game data found.\n\nIn the Files app, copy the data folder from your PC into \
On My iPhone > Open Catbox, then open the app again.";

pub fn main() {
    // the app's sandbox; Documents is the folder the Files app shows
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let files = PathBuf::from(home).join("Documents");
    crate::phone::init_logging(&files.join("logs"));
    start_audio_session();

    if !files.join("data").join("data.rom").is_file() {
        error!("No data.rom in {}", files.join("data").display());
        // never returns: iOS ends the app itself
        let _ = EventLoop::new().unwrap().run_app(&mut Message(None));
        return;
    }
    match Cli::try_parse_from(crate::phone::args(&files)) {
        Ok(cli) => crate::run(cli),
        Err(e) => error!("{e}"),
    }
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

/// A window with [`NO_DATA`] in it
struct Message(Option<Window>);

impl ApplicationHandler for Message {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.0.is_some() {
            return;
        }
        let window = event_loop
            .create_window(Window::default_attributes())
            .unwrap();
        if let (Ok(handle), Some(mtm)) = (window.window_handle(), MainThreadMarker::new()) {
            if let RawWindowHandle::UiKit(handle) = handle.as_raw() {
                // SAFETY: winit's view, alive as long as the window
                let view: &UIView = unsafe { handle.ui_view.cast().as_ref() };
                let label = UILabel::new(mtm);
                label.setText(Some(&NSString::from_str(NO_DATA)));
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
            }
        }
        self.0 = Some(window);
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}
