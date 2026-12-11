# Android: the first round of fixes

The fixes made after the first tests of the Android port, in the emulator and in BlueStacks Desktop (2026-11-30),
and what is still open or untested. Each item says whether it is done. How the port works and how to build it is in
[android-port.md](android-port.md).

## 1. The PC tab becomes "Advanced" (done)

The Config screen's fourth tab (`ADVANCED_TAB` in `shin/src/adv/menu/config_menu.rs`; it was `PC_TAB`) holds the
port's own settings, which `shin/src/port_settings.rs` keeps in `settings.json` next to the save. Most of them are
about a PC window. On a phone the name "PC" was wrong and half its rows meant nothing.

**The name** is now "Advanced" (「詳細設定」) on every system. One name keeps guides and screenshots the same
everywhere, and it fits on PC too, where the tab holds more than window settings. A label wider than the tab art's
"MISCELLANEOUS" is condensed to fit, as the art does, because "ADVANCED" at the art's size ran into the tab's
pointed ends.

**What each PC row does on Android:**

| Row | On Android |
|---|---|
| Window mode | Hidden: the game is always full screen |
| Window size | Hidden |
| V-Sync | Hidden: Android always syncs to the screen |
| Frame-rate cap | Kept, with the choices 30, 60, 90 and 120 (for 90 and 120 Hz screens); 60 by default, which saves battery. A value Android does not offer, from an older settings file, becomes 60 when the settings load |
| Supersampling | Hidden, and replaced by **Resolution** (below) |
| Button prompts | Kept (controllers) |
| Confirm button | Kept |
| Discord status | Hidden: there is no Discord link on Android |
| Controls… | Kept: Chromebooks have keyboards, and controllers are rebound there too |

**Rows for phones and tablets.** iOS shows them too, except Status bar; see
[engine-internals.md](engine-internals.md) §18.

- **Keep screen on** (Off / On, On by default): the screen does not dim or lock while the game is open, as it
  otherwise would after a minute of reading. It sets the window flag `FLAG_KEEP_SCREEN_ON` through
  `GameActivity.applySettings` (Kotlin, called from `shin/src/android.rs`).
- **Status bar** (Off / On, Off by default; Android only): shows the clock and battery at the top while playing.
  Also set through `GameActivity.applySettings`, which shows or hides the system bars.
- **Sound in the background** (Off / On, Off by default): whether music and voices keep playing when the player
  switches to another app. Off, they are muted ([android-port.md](android-port.md), step 2).
- **Resolution** (Full / 1080p / 720p): the height the game draws at before it is scaled to the screen. A tablet's
  2560 × 1600 screen costs battery and heat for little gain; 1080p is the game's own size. It reuses the canvas the
  Supersampling setting uses, with a factor below 1.
- **Borders** (Art / Black, Art by default): Black draws the bars beside the picture in plain black instead of the
  Music Box's background (`black_bars`).
- **Quick buttons** (Hide / Show, Show by default): Hide removes Quick save, Quick load and Screenshot from the touch
  bar in the story (`quick_buttons`). Each screen's own touch buttons (Back and the rest) stay, so menus still work
  by touch.

Not planned on Android: vibration (the original game has none; iOS has a Vibration row, see
[ios-port.md](ios-port.md)), and anything that changes the game itself.

**Checked** in BlueStacks Desktop: the tab reads "Advanced" and fits beside the original three, the Android rows
show, and switching Resolution to 720p and back to Full changes the canvas. Keep screen on and Status bar cannot be
seen in a desktop window; they were checked later on a real phone (§4). On PC, the renamed tab, its PC rows, and
the menus in a window wider than 16:9 were checked too.

**Found on the way:**

- `AndroidApp::set_window_flags` deadlocks when called from the game: it takes a write lock that winit holds for
  reading while it hands out events. Both window settings go through `GameActivity.applySettings` instead, which
  posts the work to Android's UI thread.
- The release build's code shrinker (R8) removed `applySettings`, because only Rust calls it;
  `launcher/gen/android/app/proguard-rules.pro` keeps it.
- In a desktop window, the window's title bar (and the status bar when shown) covered the top of the game, because
  the activity draws to the whole window. The canvas is now laid out inside Android's content rectangle
  (`android_content_area` in `shin-window/src/lib.rs`).

## 2. Game fixes on Android

- **Exports from the galleries** (`shin/src/export.rs`, `character_box.rs`, `movie_box.rs`): done, checked in
  BlueStacks Desktop with a picture, a WAV and an MP4. Exports looked for the user's Pictures, Music and Videos
  folders, which do not exist on Android, so saving failed. Now a file is first written to `exports/` in the app's
  folder, then moved through Android's MediaStore into the shared folders `Pictures/Umineko/Pictures`,
  `Music/Umineko` and `Movies/Umineko`, where the Gallery and Files apps show it (`publish` in
  `shin/src/android.rs`). Each file is created as pending and marked finished once written, so Android records its
  real size; without that, a 60 MB WAV showed as 0.9 MB. Where MediaStore refuses (Android 9 has no folders for
  it), the file stays in `exports/`.
- **Sound:** checked in BlueStacks Desktop. While the opening movie plays, Android's audio service lists the game as
  an active AAudio media player. In the background the sound is muted, and the log says whether it was muted or kept
  playing ("Sound in the background").
- **Exit on the title screen:** done, checked in BlueStacks Desktop with Exit and then Play again. Exit returned to
  the launcher, but the next Play reused the cached `:game` process, where the log and winit's event loop cannot be
  set up twice, and showed a black window. The game's process now exits when the game does
  (`shin::android::main`), and Play starts a fresh one.
- **Leaving the game through the launcher's icon:** done, checked in BlueStacks Desktop. Opening the launcher from
  its icon while the game runs makes Android destroy the game's activity. winit ignored that, so its event loop kept
  running without the activity, and the next Play's new activity waited on it until Android reported the app as not
  responding. The patched winit now ends the event loop on `MainEvent::Destroy` (`third_party/winit/PATCHED.md`), so
  the game ends and its process exits, as with Exit.
- **Screens drawn before their first update:** still open. Ten menus start with a 1920 × 1080 size and learn the
  real size only in their first update, so their first frame is clipped with the wrong size. Before
  `RenderPass::set_scissor` (`shin-render/src/render_pass.rs`) kept clip rectangles inside the render target, this
  could stop the game with a validation error; now the clipping is only wrong for that one frame. The fix is to give
  each screen the canvas size when it opens.
- **Movies on slow devices:** not needed so far. Decoding keeps up in BlueStacks Desktop (30 pictures a second, with
  Android's software decoder) and with a real arm64 phone's hardware decoder (§4). If a slower device needs it,
  decoding moves to its own thread, so the game never waits on it.
- **OpenGL ES drew the game upside down:** done, checked in BlueStacks Desktop (the picture and taps). shin's
  projections flip Y once more than wgpu expects (`SHIN_TO_WGPU_MATRIX`), and the SPIR-V shaders flip it back
  (`ADJUST_COORDINATE_SPACE` in `shin-render-shaders/build.rs`). The WGSL copy of the shaders, which every backend
  without SPIR-V passthrough compiles (OpenGL ES, Metal and DX12), missed that flip. The build script now writes the
  WGSL from a module with the same flip added (`flip_position_y`), so all backends draw alike. Movies under OpenGL ES
  show coloured grain in BlueStacks Desktop only; they are clean on a real phone, so the cause is BlueStacks'
  OpenGL.
- **Touch buttons instead of button prompts:** done. A player using touch saw the Switch's prompts (Save on ZR, Back
  on B) with no way to press them. Touch is now an input device of its own (`InputDevice::Touch`, the device at
  start-up on Android). While touch is the last input:
  - `prompts::draw` draws nothing.
  - Each key help entry that stands for an action (`prompts::action_of`: Save, Back, Play, Zoom, All default and
    others) is offered to `shin/src/ui/touch_bar.rs` with its own label. Entries that only name a button (move,
    switch pages) are left out, because gestures already do that.
  - The buttons go in the empty space around the 16:9 picture (`ShinApp::render_margins`, a render pass over the
    whole drawable area, and `Pointer::extended` for presses there). On screens wider than 16:9 they form a column in
    the right bar, with Back at the top of the left bar; on taller screens, a row in the bar below; on exactly 16:9, a
    row over the picture's bottom edge.
  - A press that begins on a button belongs to the bar; lifting the finger on the same button triggers the action
    for that frame.
  - The bars show the Music Box's background (`/bgmmode.txa`, `bg`), darkened, instead of black, unless Borders is
    set to Black.

  Pressing a key or a controller button brings the prompts back.
- **Pinch zoom in the Picture Box viewer:** done. The original only has fit and 1:1, which on a phone leaves no way
  to look closer at part of a picture. Two fingers now zoom about their midpoint, from fit up to twice 1:1, and pan
  as they move (`PictureBox::pinch`). Released within 5% of fit, the picture snaps to fit. Zoom (X or its touch
  button) switches between fit and 1:1. A second finger cancels the first finger's tap, as in the original
  (`shin/src/ui/gesture.rs`).
- **Pinch zoom in the Character Box viewer:** done. Two fingers zoom the scene about their midpoint, from 1x up to
  2x, and move it with them (`CharacterBox::pinch`). Released within 5% of 1x, it springs back; closing the viewer
  resets it. Not yet tested on a phone.
- **Quick save, quick load and screenshot by touch:** done. In the story, wherever the system menu could open, and
  when Quick buttons is set to Show, the touch bar offers Quick save, Quick load and Screenshot buttons
  (`Adv::offer_quick_buttons` in `shin/src/adv/mod.rs`; [engine-internals.md](engine-internals.md) §18). Not yet
  tested on a phone.
- **The title's Start skipped its curtain wipe:** done. A scene fade counted the time of its first update, which is
  mostly the next screen's loading (about 750 ms on a phone), so the 60-frame wipe into the scenario select ended in
  one step. The fade now starts counting on its second update (`App::update`).
- **Debug logging:** done. The launcher writes the log filter to `log-filter.txt` next to `launch.txt` (and deletes
  it when Debug logging is off), and the game reads it when it sets up its log. The launcher shows the Debug logging
  switch on Android again.

## 3. Launcher fixes on Android

- **The page in a medium-sized window** (BlueStacks Desktop, a tablet in split screen): done. Setup screens and the
  Play page centred their content even when it did not fit, which pushed the heading under the tab bar. Setup
  screens now use `safe center` and the Play page uses `safe flex-end`, so overflowing content stays scrollable to
  the top.
- **Mods:** done. On Android the empty mod list says "Add one from a .zip".
- **A start that closed itself:** once, right after an install, the launcher closed cleanly three seconds after
  starting. It has not happened again. If it comes back, it needs looking into.

## 4. Still to test

**Checked in BlueStacks Desktop:** setup from picked files, language downloads, save export and import, the Advanced
tab, the sound, the gallery exports, Exit and Play again, and leaving the game through the launcher's icon. Save
export at first left the file open until the launcher closed, so Android listed it as 0 bytes; a file picked for
writing is now closed once written.

**Checked on a real arm64 phone** (running OpenGL ES, after its Vulkan driver failed): touch, speed, the hardware
movie decoder (movies keep up, so decoding stays on the game's thread), Keep screen on, Status bar, a controller and
its prompts, the touch buttons in the side bars, and the Picture Box's pinch zoom.

**Not yet tested:**

- A tablet (screen taller than 16:9), for the touch buttons' row below the picture.
- The Character Box's pinch zoom and the quick buttons on a phone (§2).

**Still open:** the menus' first frame size (§2).

The first signed release build from CI (`release-android.yml`) was attached to v0.5.0 (2026-11-30).
