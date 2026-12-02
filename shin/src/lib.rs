//! The game: Umineko no Naku Koro ni Saku on PC and Android (the Open Catbox Project), built on shin.
//!
//! [`app`] holds the scenes and the frame; [`adv`] is the story screen (the VM's commands, its menus and HUD);
//! [`layer`] and [`wiper`] draw it; [`audio`], [`asset`] and [`savedata`] play, load and save; the title flow and the
//! galleries have a module each; [`ui`] holds the shared gestures, button prompts, touch buttons and touch effect. The
//! port-only parts are [`port_settings`] (the Config screen's Advanced tab), [`bindings`], [`export`], [`capture`],
//! `discord` (the Discord status), `ui::touch_bar` and, on Android, `android`. The overall architecture is in
//! `research/docs/architecture.md`, the original's behaviour in `research/docs/engine-internals.md`.
//!
//! [`run`] starts it: from `main.rs` on PC, from `android` (through the `shin-android` library) on Android.

// this is noisy & not well-supported by IDEs
#![allow(clippy::uninlined_format_args)]

extern crate self as shin;

use tracing::error;

#[expect(unused)]
mod adv;
#[cfg(target_os = "android")]
pub mod android;
#[cfg(target_os = "ios")]
pub mod ios;
// iOS sets the game up itself (`ios.rs`), with the launcher's own files.
// shortcut: compiled in by path, not shared as a crate; goes when the launcher itself comes to iOS (ios-port.md)
#[cfg(target_os = "ios")]
#[path = "../../launcher/src/langs.rs"]
#[allow(dead_code)]
mod langs;
#[cfg(target_os = "ios")]
#[path = "../../launcher/src/nx/mod.rs"]
#[allow(dead_code)]
mod nx;
#[cfg(target_os = "ios")]
#[path = "../../launcher/src/setup.rs"]
#[allow(dead_code)]
mod setup;
/// The launcher's way to open a file the player chose (`nx`, `setup`); on iOS a plain path
#[cfg(target_os = "ios")]
fn open_picked(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    std::fs::File::open(path)
}
mod app;
mod asset;
mod audio;
mod bindings;
mod capture;
mod character_box;
pub mod cli;
mod discord;
mod export;
mod fps_counter;
mod layer;
mod random;
mod movie_box;
#[cfg(any(target_os = "android", target_os = "ios"))]
mod phone;
mod picture_box;
mod music_box;
mod port_settings;
mod render;
mod scenario_select;
mod savedata;
mod title;
mod title_demo;
mod ui;
mod update;
mod wiper;
// mod window;

/// Runs the game until its window closes (on Android, `app` is the activity it runs in)
pub fn run(
    cli: cli::Cli,
    #[cfg(target_os = "android")] app: winit::platform::android::activity::AndroidApp,
) {
    // Create a background thread which checks for deadlocks every 10s
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(10));
            let deadlocks = parking_lot::deadlock::check_deadlock();
            if deadlocks.is_empty() {
                continue;
            }

            error!("{} deadlocks detected", deadlocks.len());
            for (i, threads) in deadlocks.iter().enumerate() {
                error!("Deadlock #{}", i);
                for t in threads {
                    error!("Thread Id {:#?}", t.thread_id());
                    error!("{:#?}", t.backtrace());
                }
            }
        }
    });

    shin_tasks::create_task_pools();

    shin_window::run_window::<app::App>(
        cli,
        #[cfg(target_os = "android")]
        app,
    );
}
