//! iOS: the lock screen's and Control Center's player. It shows the track playing, from the launcher's music player
//! (`launcher/ui/music.js`) or the game's BGM (`audio/bgm_player.rs`), and its buttons work whichever is open: in the
//! launcher they press the player's own (`window.__catboxMedia`); in the game, while it is not in front, play and pause
//! start and stop its sound (`shin_audio::pause_output`). Either keeps playing in the background through
//! `UIBackgroundModes` `audio` (`ios/Info.plist`).

use std::{
    cell::RefCell,
    ptr::NonNull,
    sync::{Mutex, Once, mpsc},
};

use block2::RcBlock;
use objc2::{MainThreadMarker, rc::Retained, runtime::AnyObject};
use objc2_foundation::{NSDictionary, NSNumber, NSString};
use objc2_media_player::{
    MPMediaItemPropertyAlbumTitle, MPMediaItemPropertyPlaybackDuration, MPMediaItemPropertyTitle,
    MPNowPlayingInfoCenter, MPNowPlayingInfoPropertyElapsedPlaybackTime,
    MPNowPlayingInfoPropertyPlaybackRate, MPRemoteCommand, MPRemoteCommandCenter,
    MPRemoteCommandEvent, MPRemoteCommandHandlerStatus,
};
use objc2_ui_kit::{UIApplication, UIApplicationState};
use open_catbox_launcher_lib::ios::NowPlaying;

/// Where the buttons go
enum Target {
    /// The launcher's page, through scripts for it
    Page(mpsc::Sender<String>),
    Game,
}

static TARGET: Mutex<Option<Target>> = Mutex::new(None);
/// What is shown, to show again as paused or playing
static SHOWN: Mutex<Option<NowPlaying>> = Mutex::new(None);

/// The launcher is open: its player's tracks are shown (`show`), and all the buttons go to it
pub fn for_launcher(page: mpsc::Sender<String>) {
    start(Target::Page(page), true);
}

/// The game is open: its BGM is shown, with play and pause
pub fn for_game() {
    SILENCE.with_borrow_mut(|silence| *silence = None);
    start(Target::Game, false);
}

thread_local! {
    /// While the launcher's player plays: an output of the app's own playing silence. The music plays in the web
    /// view's process, and iOS gives the lock screen's player to an app that plays itself
    static SILENCE: RefCell<Option<shin_audio::AudioManager>> = const { RefCell::new(None) };
}

/// The launcher's player's track (`launcher/ui/music.js`), or none
pub fn show_launcher_track(track: Option<NowPlaying>) {
    let playing = track.as_ref().is_some_and(|track| track.playing);
    SILENCE.with_borrow_mut(|silence| {
        if playing && silence.is_none() {
            *silence = Some(shin_audio::AudioManager::new());
        }
        // stopped while nothing plays, so the app can sleep in the background
        if silence.is_some() {
            shin_audio::pause_output(!playing);
        }
    });
    show(track);
}

fn start(target: Target, skips: bool) {
    *TARGET.lock().unwrap() = Some(target);
    show(None);
    static BUTTONS: Once = Once::new();
    // SAFETY: the shared command center, its commands and their handler, as Apple's documentation uses them
    unsafe {
        let center = MPRemoteCommandCenter::sharedCommandCenter();
        BUTTONS.call_once(|| {
            for (command, name) in [
                (center.playCommand(), "play"),
                (center.pauseCommand(), "pause"),
                (center.togglePlayPauseCommand(), "toggle"),
                (center.nextTrackCommand(), "next"),
                (center.previousTrackCommand(), "previous"),
            ] {
                let handler = RcBlock::new(move |_: NonNull<MPRemoteCommandEvent>| press(name));
                // the command keeps its handler for the app's life
                let _: Retained<AnyObject> = command.addTargetWithHandler(&handler);
            }
        });
        let set = |command: Retained<MPRemoteCommand>| command.setEnabled(skips);
        set(center.nextTrackCommand());
        set(center.previousTrackCommand());
    }
}

/// A button on the lock screen or in Control Center
fn press(button: &str) -> MPRemoteCommandHandlerStatus {
    match &*TARGET.lock().unwrap() {
        Some(Target::Page(page)) => {
            let _ = page.send(format!("window.__catboxMedia?.({button:?})"));
        }
        Some(Target::Game) => {
            // in front the game runs on, and a stopped output would hold its sounds and every wait on them (an
            // AirPod taken out sends pause); behind Control Center or the lock screen it stands still
            let in_front = MainThreadMarker::new().is_none_or(|mtm| {
                UIApplication::sharedApplication(mtm).applicationState()
                    == UIApplicationState::Active
            });
            if in_front {
                return MPRemoteCommandHandlerStatus::CommandFailed;
            }
            let paused = match button {
                "play" => false,
                "pause" => true,
                "toggle" => !shin_audio::output_paused(),
                _ => return MPRemoteCommandHandlerStatus::CommandFailed,
            };
            shin_audio::pause_output(paused);
            set_playing(!paused);
        }
        None => return MPRemoteCommandHandlerStatus::NoActionableNowPlayingItem,
    }
    MPRemoteCommandHandlerStatus::Success
}

/// The game's BGM started (with its title) or stopped
pub fn game_track(title: Option<&str>) {
    show(title.map(|title| NowPlaying {
        title: title.to_string(),
        playing: !shin_audio::output_paused(),
        at: 0.0,
        length: None,
    }));
}

/// The game's sound stopped or started again: the track shown with it
pub fn set_playing(playing: bool) {
    let shown = SHOWN.lock().unwrap().take();
    if let Some(track) = shown {
        show(Some(NowPlaying { playing, ..track }));
    }
}

/// The track on the lock screen, or none
pub fn show(track: Option<NowPlaying>) {
    let info = track.as_ref().map(|track| {
        // SAFETY: Apple's keys, with the types its documentation gives them
        let (keys, values) = unsafe {
            let mut keys = vec![
                MPMediaItemPropertyTitle,
                MPMediaItemPropertyAlbumTitle,
                MPNowPlayingInfoPropertyPlaybackRate,
                MPNowPlayingInfoPropertyElapsedPlaybackTime,
            ];
            let mut values: Vec<Retained<AnyObject>> = vec![
                NSString::from_str(&track.title).into(),
                NSString::from_str("Umineko no Naku Koro ni Saku").into(),
                NSNumber::new_f64(if track.playing { 1.0 } else { 0.0 }).into(),
                NSNumber::new_f64(track.at).into(),
            ];
            if let Some(length) = track.length {
                keys.push(MPMediaItemPropertyPlaybackDuration);
                values.push(NSNumber::new_f64(length).into());
            }
            (keys, values)
        };
        NSDictionary::from_retained_objects(&keys, &values)
    });
    // SAFETY: a dictionary of Apple's keys, or none to clear it
    unsafe { MPNowPlayingInfoCenter::defaultCenter().setNowPlayingInfo(info.as_deref()) };
    *SHOWN.lock().unwrap() = track;
}
