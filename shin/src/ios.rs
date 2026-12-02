//! iOS (`research/docs/ios-port.md`): the game, its folder laid out as on Android (`android.rs`) in the app's
//! Documents, which the Files app shows (`UIFileSharingEnabled`). The app opens on the launcher's page in a web view
//! ([`Launcher`]); its Play starts the game in its place, and the title's Exit brings the launcher back
//! (`shin_window::end_game`). Without game data, the launcher shows its setup, whose files are picked with the
//! system's document picker ([`picker`]); NSPs and keys already put in Documents are set up at once instead, with the
//! launcher's setup and English patch download (`launcher/src/setup.rs`, `langs.rs`). A screenshot is shared with the
//! system's share sheet ([`share`]). The music plays on in the background, shown on the lock screen ([`now_playing`]).

pub mod haptics;
pub mod now_playing;
mod picker;
mod share;

use std::{
    borrow::Cow,
    cell::Cell,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

use clap::Parser as _;
use objc2::{MainThreadMarker, rc::Retained};
use objc2_foundation::{NSDictionary, NSString, NSURL};
use objc2_ui_kit::{
    NSTextAlignment, UIApplication, UIColor, UILabel, UIView, UIViewAutoresizing, UIViewController,
};
use tracing::{error, info, warn};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    raw_window_handle::{HasWindowHandle as _, RawWindowHandle},
    window::{Window, WindowId},
};

use open_catbox_launcher_lib::{ios as launcher, langs, setup};

use crate::cli::Cli;

pub fn main() {
    // the app's sandbox; Documents is the folder the Files app shows
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let files = PathBuf::from(home).join("Documents");
    crate::phone::init_logging(&files.join("logs"));
    start_audio_session();

    let data = files.join("data");
    let dumped = (!data.join("data.rom").is_file())
        .then(|| dump(&files))
        .flatten();
    if let Some(input) = dumped {
        let event_loop = EventLoop::<String>::with_user_event().build().unwrap();
        let proxy = event_loop.create_proxy();
        std::thread::spawn(move || {
            set_up(&data, &input, &|text| {
                let _ = proxy.send_event(text);
            })
        });
        // never returns: iOS ends the app itself
        let _ = event_loop.run_app(&mut Message {
            text: "Setting up the game…".to_string(),
            window: None,
            label: None,
        });
        return;
    }
    shin_window::run_window_after::<crate::app::App, _>(Launcher::new());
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
        prod_keys: Some(prod_keys),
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
    let english = langs::install(data, "en", &|done| {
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

/// Settings > Battery > Low Power Mode is on
pub fn low_power_mode() -> bool {
    objc2_foundation::NSProcessInfo::processInfo().isLowPowerModeEnabled()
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

/// The launcher's page (`launcher/ui`, copied next to the app's binary) in a web view, while the game is not running
struct Launcher {
    window: Option<Window>,
    view: Option<wry::WebView>,
    /// Scripts for the page, from the threads that answer its calls; only the main thread may run them
    send: mpsc::Sender<String>,
    scripts: mpsc::Receiver<String>,
    /// The document picker's delegate, kept until the picker answers (the picker holds it weakly)
    picker: Option<Retained<picker::Delegate>>,
}

impl Launcher {
    fn new() -> Self {
        let (send, scripts) = mpsc::channel();
        let page = send.clone();
        launcher::set_page(move |script| {
            let _ = page.send(script);
        });
        Self {
            window: None,
            view: None,
            send,
            scripts,
            picker: None,
        }
    }

    /// The view controller of the launcher's window, to show the system's sheets over
    fn controller(&self) -> Option<(MainThreadMarker, &UIViewController)> {
        let handle = self.window.as_ref()?.window_handle().ok()?;
        let RawWindowHandle::UiKit(handle) = handle.as_raw() else {
            return None;
        };
        // SAFETY: winit's view controller, alive as long as the window
        let controller: &UIViewController = unsafe { handle.ui_view_controller?.cast().as_ref() };
        Some((MainThreadMarker::new()?, controller))
    }

    /// The document picker over the launcher's page; `None` goes back at once without a window to show it over
    fn pick(&mut self, folder: bool, answer: picker::Answer) {
        match self.controller() {
            // not over a sheet still up (a double tap): UIKit would not show it, so it would never answer, and the
            // open picker would lose its delegate
            Some((mtm, controller)) if controller.presentedViewController().is_none() => {
                let delegate = picker::show(mtm, controller, folder, answer);
                self.picker = Some(delegate);
            }
            _ => {
                let _ = answer.send(None);
            }
        }
    }
}

impl shin_window::Prelude<crate::app::App> for Launcher {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let window = event_loop
            .create_window(Window::default_attributes())
            .unwrap();
        let ui = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.join("ui")))
            .unwrap_or_default();
        // answers meant for the last page, from before the game, would go to the new one, and a second Play from it
        // (a double tap) would start the game again at once
        self.scripts.try_iter().for_each(drop);
        drop(launcher::take_requests());
        // the game's "keep the screen on" ends with it
        if let Some(mtm) = MainThreadMarker::new() {
            UIApplication::sharedApplication(mtm).setIdleTimerDisabled(false);
        }
        now_playing::for_launcher(self.send.clone());
        let send = self.send.clone();
        let view = wry::WebViewBuilder::new()
            .with_url("catbox://localhost/index.html")
            .with_initialization_script(launcher::BRIDGE)
            // the music player's <audio> element starts after the tap, once its track is loaded (`music.js`)
            .with_autoplay(true)
            .with_custom_protocol("catbox".into(), move |_, request| {
                serve(&ui, request.uri().path())
            })
            .with_ipc_handler(move |request| {
                // commands take seconds (a download, the setup): never on the main thread
                let send = send.clone();
                std::thread::spawn(move || {
                    let _ = send.send(launcher::call(request.body()));
                });
            })
            .build(&window);
        match view {
            Ok(view) => self.view = Some(view),
            Err(e) => error!("The launcher's page: {e}"),
        }
        self.window = Some(window);
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowEvent) {}

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) -> Option<Cli> {
        // shortcut: the answers are looked for every 30 ms; an event loop proxy would wake it only when one comes
        event_loop.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + Duration::from_millis(30),
        ));
        if let Some(view) = &self.view {
            for script in self.scripts.try_iter() {
                if let Err(e) = view.evaluate_script(&script) {
                    warn!("A script for the launcher's page: {e}");
                }
            }
        }
        let opened = winit::platform::ios::take_opened_files();
        if !opened.is_empty() {
            launcher::opened(opened);
        }
        for request in launcher::take_requests() {
            match request {
                launcher::Request::Open(url) => open_url(&url),
                launcher::Request::Pick { folder, answer } => self.pick(folder, answer),
                launcher::Request::Share(picture) => {
                    if let Some((mtm, controller)) = self.controller() {
                        share::image(mtm, controller, &picture.to_string_lossy());
                    }
                }
                launcher::Request::NowPlaying(track) => now_playing::show(track),
                launcher::Request::Play(args) => {
                    let args = std::iter::once(OsString::from("shin")).chain(args);
                    match Cli::try_parse_from(args) {
                        Ok(cli) => {
                            // a text field's keyboard belongs to the window, not the page: it would stay up over
                            // the game
                            if let Some(view) = self.controller().and_then(|(_, c)| c.view()) {
                                view.endEditing(true);
                            }
                            // the page and its window go before the game's (hidden first: winit leaves a dropped
                            // window on screen)
                            self.view = None;
                            if let Some(window) = self.window.take() {
                                window.set_visible(false);
                            }
                            event_loop.set_control_flow(ControlFlow::Wait);
                            now_playing::for_game();
                            crate::prepare();
                            return Some(cli);
                        }
                        Err(e) => error!("{e}"),
                    }
                }
            }
        }
        None
    }
}

/// A file of the launcher's page
fn serve(ui: &Path, path: &str) -> wry::http::Response<Cow<'static, [u8]>> {
    let path = path.trim_start_matches('/');
    let mime = match path.rsplit('.').next() {
        Some("html") => "text/html",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("woff2") => "font/woff2",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        _ => "text/plain",
    };
    // the page's own files only
    let file = (!path.split('/').any(|part| part == ".."))
        .then(|| fs::read(ui.join(path)).ok())
        .flatten();
    let (status, body) = match file {
        Some(body) => (200, body),
        None => (404, Vec::new()),
    };
    wry::http::Response::builder()
        .status(status)
        .header("Content-Type", mime)
        .body(Cow::Owned(body))
        .unwrap()
}

/// A link from the launcher, in the browser
fn open_url(url: &str) {
    let (Some(mtm), Some(url)) = (
        MainThreadMarker::new(),
        NSURL::URLWithString(&NSString::from_str(url)),
    ) else {
        return;
    };
    // SAFETY: no options and no completion handler, as Apple's documentation allows
    unsafe {
        UIApplication::sharedApplication(mtm).openURL_options_completionHandler(
            &url,
            &NSDictionary::new(),
            None,
        );
    }
}
