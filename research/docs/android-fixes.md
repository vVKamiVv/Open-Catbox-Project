# Android: the first round of fixes

What testing on the emulator and in BlueStacks Desktop (2026-11-30) left to do before an Android release, in the order
to do it. The port itself is described in `android-port.md`.

## 1. The PC tab becomes "Advanced" (done; two rows need a phone)

**Done (2026-11-30)**, checked in BlueStacks Desktop: the tab reads "Advanced" and fits beside the original three;
on Android it shows Frame-rate cap (60 by default; a value Android does not offer, from an older file, becomes 60
when the settings load), Resolution, Keep screen on, Status bar, Sound in the background, Button prompts, Confirm
button and Controls. Resolution 720p and back to Full change the canvas as they should. "ADVANCED" at the art's size
ran into the tab's pointed ends: a label wider than the art's "MISCELLANEOUS" is condensed to fit, as the art does.
Keep screen on and the status bar cannot be seen in a desktop window; they need a phone. On PC the renamed tab,
its PC rows and menus in a window wider than 16:9 were checked as well.
Found on the way:
- `AndroidApp::set_window_flags` deadlocks when called from the game: it takes a write lock that winit holds for
  reading while it hands out events. Both window settings go through `GameActivity.applySettings` instead.
- The release build's code shrinker (R8) removed `applySettings`, which only Rust calls; `proguard-rules.pro` keeps it.
- A desktop window's title bar (and the status bar when shown) covered the game's top: the activity draws to the
  whole window. The canvas is now laid out in Android's content rect (`android_content_area` in `shin-window`).

The Config screen's fourth tab (`shin/src/adv/menu/config_menu.rs`, `ADVANCED_TAB`, before it `PC_TAB`) holds the port's own settings, most of
them about a PC window. On a phone, "PC" is the wrong name and half its rows mean nothing.

**The name:** "Advanced" (「詳細設定」), on every system. One name keeps the guides and screenshots the same
everywhere, and it still fits on PC, where the tab holds more than window settings.

**What each row does on Android:**

| Row | On Android |
|---|---|
| Window mode | Hidden: the game is always full screen |
| Window size | Hidden |
| V-Sync | Hidden: Android always syncs to the screen |
| Frame-rate cap | Kept, as 30, 60, 90 and 120 (phones with 90 and 120 Hz screens); 60 by default, which saves battery |
| Supersampling | Replaced by **Resolution** (below) |
| Button prompts | Kept (controllers) |
| Confirm button | Kept |
| Discord status | Hidden: there is no Discord app link on Android |
| Controls… | Kept: Chromebooks have keyboards, and controllers rebind there too |

**New rows for phones and tablets** (Android only at first; iOS has them too, except Status bar: engine-internals
§18; saved in the port's settings file with the rest):

- **Keep screen on** (On / Off, On by default): the screen does not dim or lock while the game is open, as a phone
  otherwise does after a minute of reading. Through the window flag `KEEP_SCREEN_ON`, set by
  `GameActivity.applySettings` (Java): android-activity's own `set_window_flags` deadlocks when called from inside
  winit's event handling, where the game's settings change.
- **Status bar** (Hidden / Shown, Hidden by default): shows the clock and battery at the top while playing, which
  players of a long visual novel on a phone often want. `GameActivity.kt` gets a method that shows or hides the
  system bars, called from Rust.
- **Sound in the background** (Off / On, Off by default): whether music and voices keep playing when the player
  switches to another app (step 2 mutes them now).
- **Resolution** (Full / 1080p / 720p): the size the game draws at before it is scaled to the screen. A tablet's
  2560 × 1600 screen costs battery and heat for little gain; 1080p is the game's own size. Built on the canvas the
  supersampling setting already uses, with a factor below 1.
- **Borders** (Art / Black, Art by default; added later): Black draws the bars beside the canvas plain black
  instead of the Music Box's background (`black_bars`).
- **Quick buttons** (Hide / Show, Show by default; added later): Hide removes Quick save, Quick load and Screenshot
  from the touch bar in the story (`quick_buttons`). The screens' own touch buttons (Back and the rest) stay, so
  menus still work by touch.

Not planned on Android: vibration (the original has none; iOS has a Vibration row, `ios-port.md`) and anything that
changes the game itself.

## 2. Game fixes on Android

- **Exports from the galleries** (`shin/src/export.rs`, `character_box.rs`, `movie_box.rs`): done, checked in
  BlueStacks Desktop with a picture, a WAV and an MP4. They looked for the user's Pictures, Music and Videos folders,
  which do not exist on Android, so saving failed. On Android a file is written to `exports/` in the app's folder
  first, then moved through Android's MediaStore (from Rust, as the launcher's file picker does) into the shared
  Pictures, Music and Movies folders, under `Umineko` (`Pictures/Umineko/Pictures`, `Music/Umineko`,
  `Movies/Umineko`), where the Gallery and Files apps show them (`shin::android::publish`). Each file is created
  pending and marked finished once written, so Android records its real size: without that, a 60 MB WAV showed as
  0.9 MB. Where MediaStore refuses, the file stays in `exports/`.
- **Sound:** checked in BlueStacks Desktop. While the opening movie plays the game is an active AAudio media player
  (Android's audio service lists it); in the background the sound is muted, and the log says whether it was muted
  or kept playing ("Sound in the background").
- **Exit** on the title screen: done, checked in BlueStacks Desktop with Exit and then Play again. It returned to the
  launcher, but the next Play reused the cached `:game` process, where the log and winit's event loop cannot be set
  up twice: a black window. The game's process now ends when the game does (`shin::android::main`), and Play starts
  a fresh one.
- **Leaving the game through the launcher's icon:** done, checked in BlueStacks Desktop. Opening the launcher from its
  icon while the game runs makes Android destroy the game's activity. winit ignored that, its event loop ran on
  without the activity, and the next Play's new activity waited on it until Android reported the app as not
  responding. The patched winit now ends the event loop on `MainEvent::Destroy` (`third_party/winit/PATCHED.md`), so
  the game ends and its process exits as with Exit.
- **Screens drawn before their first update** (ten menus start with a 1920 × 1080 size and learn the real one in
  their update): still open. Since the BlueStacks fix, their clipping can no longer stop the game, but it is off for
  that one frame. They get the canvas size when they open.
- **Movies on slow phones:** not needed so far. Decoding keeps up in BlueStacks (30 pictures a second, with Android's
  software decoder) and with a real arm64 phone's hardware decoder (§4). If a slower phone needs it, decoding moves
  to its own thread, so the game never waits on it.
- **OpenGL ES drew the game upside down:** done, checked in BlueStacks Desktop (the picture and taps). shin's
  projections flip Y once more than wgpu expects (`SHIN_TO_WGPU_MATRIX`), and the SPIR-V shaders flip it back
  (`ADJUST_COORDINATE_SPACE` in `shin-render-shaders/build.rs`). The WGSL copy, which every backend without SPIR-V
  passthrough compiles (OpenGL ES, and also Metal and DX12), missed that flip. The build script now writes the WGSL
  from a module with the same flip added (`flip_position_y`), so all backends draw alike. Movies under OpenGL ES
  show coloured grain in BlueStacks Desktop only: they are clean on a real phone, so it is BlueStacks' OpenGL.
- **Touch buttons instead of button prompts:** done. A player on touch saw the Switch's prompts (Save on ZR, Back
  on B) with no way to press them. Touch is now an input device of its own (`InputDevice::Touch`, the device at
  start-up on Android). While it is the last input, `prompts::draw` draws nothing, and each key help entry that
  stands for an action (`prompts::action_of`: Save, Back, Play, Zoom, All default...) is offered to
  `shin/src/ui/touch_bar.rs` with its own label; entries that only name a button (move, switch pages) are left out,
  as their gestures already do that. The buttons go in the empty space around the 16:9 canvas
  (`ShinApp::render_margins`, a pass over the whole drawable area, and `Pointer::extended` for presses there): on
  screens wider than 16:9 a column in the right bar with Back at the top of the left bar, on taller ones a row in
  the bar below, on exactly 16:9 a row over the canvas's bottom edge. A press that begins on a button belongs to
  the bar; lifting it on the same button presses the action for that frame. A key or a controller brings the
  prompts back. On Android the bars show the Music Box's background (`/bgmmode.txa`, `bg`), darkened, instead of
  black.
- **Pinch zoom in the Picture Box viewer:** done. The original only has fit and 1:1, which on a phone leaves no way
  to look closer at part of a picture. Two fingers now zoom about their middle, from fit up to twice 1:1, and pan
  as they move (`PictureBox::pinch`); let go within 5% of fit, the picture snaps to fit. Zoom (X or its button)
  goes back to fit or 1:1. A second finger cancels the first finger's tap, as in the original
  (`shin/src/ui/gesture.rs`).
- **Pinch zoom in the Character Box viewer:** done. Two fingers zoom the scene about their middle, from 1x up to 2x,
  and move it with them (`CharacterBox::pinch`); let go within 5% of 1x, it springs back, and closing the viewer
  resets it. Not yet tested on a phone.
- **Quick save, quick load and screenshot by touch:** done. In the story, wherever the system menu could open (when
  Quick buttons is set to Show), the touch bar offers Quick save, Quick load and Screenshot buttons
  (`Adv::offer_quick_buttons`; engine-internals §14). Not yet tested on a phone.
- **The title's Start skipped its curtain wipe:** done. A scene fade counted the time of its first update, which is
  mostly the next screen's loading (about 750 ms on a phone), so the 60-frame wipe into the scenario select ended
  in one step. The fade now starts counting on its second update (`App::update`).
- **Debug logging:** done. The launcher writes the filter to `log-filter.txt` next to `launch.txt` (removed when
  off), and the game reads it when it sets up its log; the switch shows on Android again.

## 3. Launcher fixes on Android

- **The page in a medium window** (BlueStacks Desktop, a tablet in split screen): done. Setup screens and the Play page
  centred their content even when it did not fit, pushing the heading under the tab bar; setup screens now use
  `safe center` and the redesigned Play page uses `safe flex-end`, so overflowing content stays scrollable to the top.
- **Mods:** done. On Android the empty list says "Add one from a .zip".
- **A start that closed itself:** once, right after an install, the launcher closed cleanly three seconds after
  starting. It did not happen again; to look into if it comes back.

## 4. Still to test

Checked in BlueStacks Desktop so far: setup from picked files, language downloads, save export and import (export at
first left the file open until the launcher closed, so Android listed it as 0 bytes; a file picked to write to is now
closed once written), the Advanced tab, the sound, the gallery exports, Exit and Play again, and leaving the game
through the launcher's icon. Still open: the menus' first frame size.

Checked on a real arm64 phone (OpenGL ES, after its Vulkan driver failed): touch, speed, the hardware movie decoder
(movies keep up, so decoding stays on the game's thread), Keep screen on, the status bar, a controller and its
prompts, the touch buttons in the side bars and the Picture Box's pinch zoom.

Not yet tested: a tablet (taller than 16:9), for the touch buttons' row below the picture.

Done since: the first signed release build from CI (`release-android.yml`), attached to v0.5.0 (2026-11-30).
