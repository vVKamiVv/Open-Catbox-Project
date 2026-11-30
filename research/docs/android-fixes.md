# Android: the first round of fixes

What testing on the emulator and in BlueStacks Desktop (2026-11-30) left to do before an Android release, in the order
to do it. The port itself is described in `android-port.md`.

## 1. The PC tab becomes "Advanced" (in progress)

**Progress (2026-11-30):** written and compiling on PC and Android, not yet tried in the game: the rename, the rows
per system, the four phone rows and their effects (the window flag, `GameActivity.setStatusBarShown`, the background
sound, the canvas's `max_height`). Next: build, check the tab and each setting in BlueStacks Desktop, then section 2.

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
  otherwise does after a minute of reading. Through the window flag `KEEP_SCREEN_ON`, which the NDK sets
  (`AndroidApp::set_window_flags`), no Java needed.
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

- **Exports from the galleries** (pictures, music, movies: `shin/src/export.rs`, `character_box.rs`,
  `movie_box.rs`) look for the user's Pictures, Music and Videos folders, which do not exist on Android, so saving
  fails. On Android they go to the shared Pictures, Music and Movies folders through Android's MediaStore (from
  Rust, as the launcher's file picker does), in an `Umineko` album, where the Gallery and Files apps show them.
- **Exit** on the title screen: check that it closes the game's activity and returns to the launcher, rather than
  leaving a black window.
- **Screens drawn before their first update** (ten menus start with a 1920 × 1080 size and learn the real one in
  their update): since the BlueStacks fix, their clipping can no longer stop the game, but it is off for that one
  frame. They get the canvas size when they open.
- **Movies on slow phones:** decoding now keeps up in BlueStacks (30 pictures a second, with Android's software
  decoder). If a real phone's is slower, decoding moves to its own thread, so the game never waits on it.
- **Debug logging:** the launcher's "Debug logging" switch is hidden on Android because the setting does not reach
  the game. It goes into `launch.txt` like the rest of the command line, and the switch comes back.

## 3. Launcher fixes on Android

- **The page in a medium window** (BlueStacks Desktop, a tablet in split screen): the tab bar covers the "Open Catbox
  Project" heading. The layout between phone and PC sizes needs its own rules.
- **Mods:** the empty list says "Add one from a folder or a .zip"; on Android only the .zip exists.
- **A start that closed itself:** once, right after an install, the launcher closed cleanly three seconds after
  starting. It did not happen again; to look into if it comes back.

## 4. Still to test

- Save import and export on the device. (Setup from picked files and language downloads work: tested in BlueStacks
  Desktop.)
- A real arm64 phone: touch, speed, its hardware movie decoder and its GPU driver.
- A real controller: the right stick, triggers, a hat D-pad, and its prompts.
- The first signed release build from CI (`release-android.yml`), once the branch is on `master`.
