# Android: the first round of fixes

What testing on the emulator and in BlueStacks Desktop (2026-11-30) left to do before an Android release, in the order
to do it. The port itself is described in `android-port.md`.

## 1. The PC tab becomes "Advanced" (in progress)

**Done (2026-11-30)**, checked in BlueStacks Desktop: the tab reads "Advanced" and fits beside the original three;
on Android it shows Frame-rate cap (60 by default; a value Android does not offer, from an older file, becomes 60
when the settings load), Resolution, Keep screen on, Status bar, Sound in the background, Button prompts, Confirm
button and Controls. Resolution 720p and back to Full change the canvas as they should. "ADVANCED" at the art's size
ran into the tab's pointed ends: a label wider than the art's "MISCELLANEOUS" is condensed to fit, as the art does.
Keep screen on and the status bar cannot be seen in a desktop window; they need a phone. Not yet seen on PC: the
renamed tab and wide windows (the same code as on Android, where both are right).
Found on the way:
- `AndroidApp::set_window_flags` deadlocks when called from the game: it takes a write lock that winit holds for
  reading while it hands out events. Both window settings go through `GameActivity.applySettings` instead.
- The release build's code shrinker (R8) removed `applySettings`, which only Rust calls; `proguard-rules.pro` keeps it.
- A desktop window's title bar (and the status bar when shown) covered the game's top: the activity draws to the
  whole window. The canvas is now laid out in Android's content rect (`android_content_area` in `shin-window`).

The Config screen's fourth tab (`shin/src/adv/menu/config_menu.rs`, `PC_TAB`) holds the port's own settings, most of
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

**New rows for phones and tablets** (Android only; saved in the port's settings file with the rest):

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

Not planned: vibration (the original has none) and anything that changes the game itself.

## 2. Game fixes on Android

- **Exports from the galleries** (written, not yet tried on a device; pictures, music, movies: `shin/src/export.rs`, `character_box.rs`,
  `movie_box.rs`) look for the user's Pictures, Music and Videos folders, which do not exist on Android, so saving
  fails. On Android they go to the shared Pictures, Music and Movies folders through Android's MediaStore (from
  Rust, as the launcher's file picker does), in an `Umineko` album, where the Gallery and Files apps show them.
- **Exit** on the title screen: done. It returned to the launcher, but the next Play reused the cached `:game`
  process, where the log and winit's event loop cannot be set up twice: a black window. The game's process now ends
  when the game does (`shin::android::main`), and Play starts a fresh one.
- **Screens drawn before their first update** (ten menus start with a 1920 × 1080 size and learn the real one in
  their update): since the BlueStacks fix, their clipping can no longer stop the game, but it is off for that one
  frame. They get the canvas size when they open.
- **Movies on slow phones:** decoding now keeps up in BlueStacks (30 pictures a second, with Android's software
  decoder). If a real phone's is slower, decoding moves to its own thread, so the game never waits on it.
- **Debug logging:** done. The launcher writes the filter to `log-filter.txt` next to `launch.txt` (removed when
  off), and the game reads it when it sets up its log; the switch shows on Android again.

## 3. Launcher fixes on Android

- **The page in a medium window** (BlueStacks Desktop, a tablet in split screen): done. The Play page centred its
  content even when it did not fit, pushing the heading under the tab bar; it is now centred only when it fits
  (`safe center`) and scrolls otherwise.
- **Mods:** done. On Android the empty list says "Add one from a .zip".
- **A start that closed itself:** once, right after an install, the launcher closed cleanly three seconds after
  starting. It did not happen again; to look into if it comes back.

## 4. Still to test

- Gallery exports of music and movies. (A picture from the Picture Box saved to `Pictures/Umineko/Pictures` through
  MediaStore, 1.7 MB, in BlueStacks Desktop with a complete save; music and movies take the same path into Music and
  Movies. Setup from picked files, language downloads,
  and save export and import work: tested in BlueStacks Desktop. Export at first left the file open until the
  launcher closed, so Android listed it as 0 bytes; a file picked to write to is now closed once written.)
- A real arm64 phone: touch, speed, its hardware movie decoder and its GPU driver.
- A real controller: the right stick, triggers, a hat D-pad, and its prompts. BlueStacks Desktop does not pass a PC
  controller to Android as one (Android lists only its touch screen, keyboards and mouse), so this needs a phone or a
  Chromebook with a controller.
- The first signed release build from CI (`release-android.yml`), once the branch is on `master`.
