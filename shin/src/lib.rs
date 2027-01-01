//! The game: Umineko no Naku Koro ni Saku on PC, Android and iOS (the Open Catbox Project), built on shin.
//!
//! [`app`] holds the scenes and the frame; [`adv`] is the story screen (the VM's commands, its menus and HUD);
//! [`layer`] and [`wiper`] draw it; [`audio`], [`asset`] and [`savedata`] play, load and save; the title flow and the
//! galleries have a module each; [`ui`] holds the shared gestures, button prompts, touch buttons and touch effect. The
//! port-only parts are [`port_settings`] (the Config screen's Advanced tab), [`bindings`], [`export`], [`capture`],
//! `discord` (the Discord status), `achievements` (RecompLauncher's), `ui::touch_bar`, and on phones `android` and `ios`. The overall architecture is in
//! `research/docs/architecture.md`, the original's behaviour in `research/docs/engine-internals.md`.
//!
//! [`run`] starts it: from `main.rs` on PC, from `android` (through the `shin-android` library) on Android, and from
//! `ios::main` on iOS.

// this is noisy & not well-supported by IDEs
#![allow(clippy::uninlined_format_args)]

extern crate self as shin;

use tracing::error;

mod achievements;
#[expect(unused)]
mod adv;
#[cfg(target_os = "android")]
pub mod android;
#[cfg(target_os = "ios")]
pub mod ios;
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
mod zh;
// mod window;

/// What the game starts once, before its first window: the deadlock check and the task pools (on iOS the launcher
/// can start the game again in the same process)
fn prepare() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(start_once);
}

fn start_once() {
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
}

/// Runs the game until its window closes (on Android, `app` is the activity it runs in)
pub fn run(
    cli: cli::Cli,
    #[cfg(target_os = "android")] app: winit::platform::android::activity::AndroidApp,
) {
    prepare();
    shin_window::run_window::<app::App>(
        cli,
        #[cfg(target_os = "android")]
        app,
    );
}
