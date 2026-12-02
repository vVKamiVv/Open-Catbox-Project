//! The port's own settings, which the Switch original has no counterpart for: the window, the frame timing,
//! supersampling, the button prompts and the remapped controls. They live in `settings.json` next to the save file (`%APPDATA%\shin\settings.json` on Windows),
//! not in `SAVEDATA`, whose format stays the original's; the Config screen's "Advanced" tab edits them and every change is
//! written at once. The touch effects stay the save's own setting (`v17_showtoucheffect`, the Miscellaneous tab).

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use shin_window::DisplaySettings;
use tracing::{info, warn};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    Windowed,
    Borderless,
    /// Exclusive fullscreen
    Exclusive,
}

/// Which buttons the key help shows
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonPrompts {
    /// The device used last: the keyboard, or the gamepad's own buttons
    #[default]
    Auto,
    Xbox,
    #[serde(rename = "playstation")]
    PlayStation,
    Switch,
    Keyboard,
}

/// The window sizes offered while windowed, in logical pixels
pub const WINDOW_SIZES: [[u32; 2]; 5] = [
    [1280, 720],
    [1600, 900],
    [1920, 1080],
    [2560, 1440],
    [3840, 2160],
];
/// The frame-rate caps offered; 0 is no cap
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub const FRAME_CAPS: &[u32] = &[0, 30, 60, 120, 144, 240];
/// On phones: 30 saves battery, 90 and 120 suit phones with such screens; Android syncs to the screen besides
#[cfg(any(target_os = "android", target_os = "ios"))]
pub const FRAME_CAPS: &[u32] = &[30, 60, 90, 120];
/// The resolutions offered on phones, as the canvas's height at most; 0 is the screen's own
pub const RESOLUTIONS: [u32; 3] = [0, 1080, 720];
/// The supersampling factors offered
pub const SUPERSAMPLING: [f32; 3] = [1.0, 1.5, 2.0];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PortSettings {
    pub window_mode: WindowMode,
    /// The window's size while windowed, in logical pixels
    pub window_size: [u32; 2],
    pub vsync: bool,
    /// Frames per second at most; 0 for no cap
    pub frame_cap: u32,
    /// The canvas is rendered this many times larger and filtered down to the window
    pub supersampling: f32,
    pub button_prompts: ButtonPrompts,
    /// A controller confirms with its bottom face button (Xbox A, PlayStation ✕) instead of the right one
    pub bottom_confirms: bool,
    /// The remapped controls: action name to inputs (see [`crate::bindings`]); actions not here keep their defaults
    pub bindings: BTreeMap<String, Vec<String>>,
    /// Discord shows the episode and chapter being played (see [`crate::discord`])
    pub discord: bool,
    /// Phones: the screen stays on while the game is open
    pub keep_screen_on: bool,
    /// Android: the status bar (clock, battery) is shown while playing
    pub status_bar: bool,
    /// Phones: music and voices keep playing while another app is in front or the phone is locked
    pub background_sound: bool,
    /// Phones: the canvas's height at most (one of [`RESOLUTIONS`]); 0 for the screen's own
    pub resolution: u32,
    /// Phones: the bars beside the canvas are plain black instead of the galleries' art
    pub black_bars: bool,
    /// Phones: quick save, quick load and screenshot are offered in the bars while playing
    pub quick_buttons: bool,
    /// iOS: a tap felt with each menu sound while playing by touch (`ios/haptics.rs`)
    pub haptics: bool,
}

impl PortSettings {
    pub const DEFAULT: Self = Self {
        window_mode: WindowMode::Windowed,
        window_size: [1920, 1080],
        vsync: true,
        frame_cap: if cfg!(any(target_os = "android", target_os = "ios")) {
            60
        } else {
            0
        },
        supersampling: 1.0,
        button_prompts: ButtonPrompts::Auto,
        bottom_confirms: false,
        bindings: BTreeMap::new(),
        discord: true,
        keep_screen_on: true,
        status_bar: false,
        background_sound: false,
        resolution: 0,
        black_bars: false,
        quick_buttons: true,
        haptics: true,
    };

    /// What the window is asked for
    pub fn display(&self) -> DisplaySettings {
        DisplaySettings {
            mode: match self.window_mode {
                WindowMode::Windowed => shin_window::WindowMode::Windowed,
                WindowMode::Borderless => shin_window::WindowMode::Borderless,
                // exclusive fullscreen exists only on Windows: Wayland has none, and macOS's breaks Spaces
                WindowMode::Exclusive if cfg!(not(windows)) => shin_window::WindowMode::Borderless,
                WindowMode::Exclusive => shin_window::WindowMode::Exclusive,
            },
            // a hand-edited 0 x 0 would leave the window nothing to draw to
            size: (self.window_size[0].max(640), self.window_size[1].max(360)),
            vsync: self.vsync,
            frame_cap: (self.frame_cap > 0).then_some(self.frame_cap),
            // a hand-edited file cannot ask for absurd sizes
            render_scale: self.supersampling.clamp(1.0, 2.0),
            max_height: (cfg!(any(target_os = "android", target_os = "ios"))
                && self.resolution > 0)
                .then_some(self.resolution.max(360)),
        }
    }
}

impl Default for PortSettings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

static SETTINGS: Mutex<PortSettings> = Mutex::new(PortSettings::DEFAULT);
/// Where changes are written; `None` before `load` or without a data directory
static PATH: Mutex<Option<PathBuf>> = Mutex::new(None);
/// The window mode the file keeps while `--fullscreen` overrides it for this run; `None` once the player picks one
static FILE_WINDOW_MODE: Mutex<Option<WindowMode>> = Mutex::new(None);

/// `settings.json` next to the save file `savedata`
pub fn path_next_to(savedata: &Path) -> PathBuf {
    savedata.with_file_name("settings.json")
}

/// Reads the settings from `path` (defaults when there is no file, or when it does not parse, the file then moved to
/// `settings.unreadable`) and writes later changes there
pub fn load(path: Option<PathBuf>) {
    let settings = match path.as_deref().map(std::fs::read_to_string) {
        Some(Ok(text)) => match serde_json::from_str(&text) {
            Ok(settings) => {
                info!(
                    "Loaded the PC settings {}",
                    path.as_ref().unwrap().display()
                );
                settings
            }
            Err(e) => {
                // moved aside, as an unreadable save is: the next change would write the defaults over it
                let path = path.as_deref().unwrap();
                let aside = path.with_extension("unreadable");
                warn!(
                    "The PC settings file does not parse ({e}); moving it to {} and using the defaults",
                    aside.display()
                );
                if let Err(e) = std::fs::rename(path, &aside) {
                    warn!("Moving the PC settings file aside failed: {e}");
                }
                PortSettings::default()
            }
        },
        _ => PortSettings::default(),
    };
    // a value this system does not offer (a file from PC, or from before Android's list) takes the default
    let mut settings = settings;
    if !FRAME_CAPS.contains(&settings.frame_cap) {
        settings.frame_cap = PortSettings::DEFAULT.frame_cap;
    }
    crate::bindings::apply(&settings.bindings);
    shin_input::inputs::set_bottom_confirms(settings.bottom_confirms);
    #[cfg(target_os = "android")]
    crate::android::apply_settings(&settings);
    #[cfg(target_os = "ios")]
    crate::ios::apply_settings(&settings);
    *SETTINGS.lock().unwrap() = settings;
    *PATH.lock().unwrap() = path;
    *FILE_WINDOW_MODE.lock().unwrap() = None;
}

/// The settings now
pub fn get() -> PortSettings {
    SETTINGS.lock().unwrap().clone()
}

/// Changes the settings, writing the file when anything changed
pub fn update(change: impl FnOnce(&mut PortSettings)) {
    let mut settings = SETTINGS.lock().unwrap();
    let old = settings.clone();
    change(&mut settings);
    if *settings == old {
        return;
    }
    if settings.bindings != old.bindings {
        crate::bindings::apply(&settings.bindings);
    }
    shin_input::inputs::set_bottom_confirms(settings.bottom_confirms);
    #[cfg(target_os = "android")]
    if (settings.keep_screen_on, settings.status_bar) != (old.keep_screen_on, old.status_bar) {
        crate::android::apply_settings(&settings);
    }
    #[cfg(target_os = "ios")]
    if settings.keep_screen_on != old.keep_screen_on {
        crate::ios::apply_settings(&settings);
    }
    // `--fullscreen` is this run's: the file keeps its own window mode until the player picks one
    let mut file = settings.clone();
    let mut kept = FILE_WINDOW_MODE.lock().unwrap();
    if settings.window_mode != old.window_mode {
        *kept = None;
    } else if let Some(mode) = *kept {
        file.window_mode = mode;
    }
    if let Some(path) = PATH.lock().unwrap().as_deref() {
        if let Err(e) = write(path, &file) {
            warn!("Saving the PC settings failed: {e:?}");
        }
    }
}

/// Borderless fullscreen for this run only (`--fullscreen`), whatever the file says; the file is not changed
pub fn fullscreen_for_run() {
    let mut settings = SETTINGS.lock().unwrap();
    *FILE_WINDOW_MODE.lock().unwrap() = Some(settings.window_mode);
    settings.window_mode = WindowMode::Borderless;
}

/// Writes through a temporary file, so a failed write leaves the old file whole
fn write(path: &Path, settings: &PortSettings) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let temporary = path.with_extension("tmp");
    // flushed before the rename, as the save file is, so a power loss cannot leave an empty file in its place
    let text = serde_json::to_string_pretty(settings)?;
    std::fs::File::create(&temporary)
        .and_then(|mut file| {
            std::io::Write::write_all(&mut file, text.as_bytes())?;
            file.sync_all()
        })
        .with_context(|| format!("writing {}", temporary.display()))?;
    std::fs::rename(&temporary, path).with_context(|| format!("replacing {}", path.display()))?;
    info!("Wrote the PC settings {}", path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_fill_missing_fields() {
        let dir =
            std::env::temp_dir().join(format!("shin-port-settings-test-{}", std::process::id()));
        let path = dir.join("settings.json");
        let settings = PortSettings {
            window_mode: WindowMode::Exclusive,
            frame_cap: 144,
            supersampling: 1.5,
            ..PortSettings::default()
        };
        write(&path, &settings).unwrap();
        let read: PortSettings =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(read, settings);
        // an older or hand-written file with fields missing takes the defaults for them
        let partial: PortSettings = serde_json::from_str(r#"{"vsync": false}"#).unwrap();
        assert_eq!(
            partial,
            PortSettings {
                vsync: false,
                ..PortSettings::default()
            }
        );
        assert_eq!(partial.display().frame_cap, None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn fullscreen_for_run_stays_out_of_the_file_and_a_broken_file_is_kept() {
        let dir =
            std::env::temp_dir().join(format!("shin-port-settings-run-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        let read = || -> PortSettings {
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
        };

        std::fs::write(&path, r#"{"window_mode": "windowed", "vsync": true}"#).unwrap();
        load(Some(path.clone()));
        fullscreen_for_run();
        assert_eq!(get().window_mode, WindowMode::Borderless);
        update(|s| s.vsync = false);
        assert_eq!(
            (read().window_mode, read().vsync),
            (WindowMode::Windowed, false)
        );
        // a mode the player picks is written
        update(|s| s.window_mode = WindowMode::Exclusive);
        assert_eq!(read().window_mode, WindowMode::Exclusive);

        // a file that does not parse is moved aside, not overwritten by the next change
        std::fs::write(&path, r#"{"window_mode": "nonsense"}"#).unwrap();
        load(Some(path.clone()));
        update(|s| s.vsync = false);
        assert_eq!(
            std::fs::read_to_string(dir.join("settings.unreadable")).unwrap(),
            r#"{"window_mode": "nonsense"}"#
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
