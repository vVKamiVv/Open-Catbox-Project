# iOS: the plan

How the port comes to iPhones and iPads, in what order, and how to install a test build. Written 2026-12-01, when
work started on the `ios` branch, cut from master after Android shipped (`android-port.md`).

The App Store is not an option: setting the game up needs the player's own Switch keys and dump, which Apple's review
would not accept. The app is installed by **sideloading** instead (AltStore or SideStore), which signs it on the
player's computer with their own Apple ID. There is no Mac in the project: the app is built on GitHub's macOS runners,
and tested only on a real phone.

## What already fits

- **Rendering:** wgpu on Metal, as on macOS.
- **Window and touch:** winit's iOS backend (`third_party/winit`, the same patched copy as Android) runs the game in a
  full-screen view and sends touches as `WindowEvent::Touch`, which `shin-input` already turns into the game's
  gestures, as on Android.
- **Movies:** VideoToolbox, the decoder the macOS build uses (`shin-video/src/h264_decoder/video_toolbox.rs`), is the
  same framework on iOS. iOS cannot start programs, so the ffmpeg fallback never applies: a movie VideoToolbox cannot
  decode is skipped.
- **Sound:** kira through cpal, which plays through Core Audio's RemoteIO on iOS.
- **Setup:** the launcher's NSP setup (`launcher/src/setup.rs`) is pure Rust, so it runs on the phone too (step 1).

## The order of work

### 1. The game alone (done)

The game (`shin`) built for `aarch64-apple-ios` as an app, without the launcher:

- `shin/src/ios.rs` starts it from `main` with its folder in the app's **Documents**, laid out as on Android
  (`android.rs`; the shared part is `phone.rs`): `data/` (as the PC launcher sets it up), `saves/SAVEDATA` and
  `settings.json`, `language.txt`, `logs/shin.log`. `UIFileSharingEnabled` and `LSSupportsOpeningDocumentsInPlace`
  (`ios/Info.plist`) show Documents in the Files app, so a data folder and a save set up on a PC are copied in by hand.
  Without `data/data.rom`, the app sets the game up itself from the player's dump put in the same folder: the
  largest `.nsp` as the base game, the next as the 1.0.3 update, `prod.keys` and `title.keys`. It runs the launcher's
  own setup (`launcher/src/setup.rs` and `nx/`) and English patch download (`langs.rs`), from the launcher crate the
  game depends on on iOS, showing the progress, then asks to reopen the app. Without a dump either, the launcher
  opens on its setup (see 2). If the English patch cannot be downloaded the game is in Japanese; the launcher's
  Languages tab installs it later.
- The audio session's category is Playback, so the sound plays with the ring switch on silent.
- The phone behaviour Android has applies to iOS too: the Switch's button prompts until a controller is used, the
  phone frame-rate caps (60 by default), the Resolution and "Keep screen on" settings, the art in the bars beside the
  canvas. The status bar setting is Android's only, as iOS hides the status bar. "Sound in the background" came to iOS
  later (see Music in the background).
- The home indicator is hidden, and a swipe at a screen edge needs a second one to leave the game.
- The canvas is laid out in the whole screen (`WindowState::size` in `shin-window`): winit's `inner_size` on iOS is
  only the safe area, while touches and `Resized` use the whole screen. The 16:9 canvas clears the notch anyway (its
  side bars are wider than the notch). `CADisableMinimumFrameDurationOnPhone` lets the 90 and 120 frame caps run on
  ProMotion screens.
- An iOS app cannot quit itself (winit ignores it): the title's Exit writes the save and returns to the launcher (see 2).
  Exports (the galleries' pictures, music and movies) go to `Documents/Umineko`.
- CI (`.github/workflows/ios.yml`) builds an unsigned `OpenCatbox.ipa` on each push to `ios`, kept as the run's
  artifact.

### 2. The launcher in the same app

iOS gives an app one process and one event loop (UIKit allows only one `UIApplicationMain`), so the launcher and the
game share both. Tauri on iOS owns the event loop itself (through `tao`), so the app does not use Tauri there: the
game's winit loop shows the launcher's own page (`launcher/ui`) in a web view (`wry`, the web view Tauri uses), and
the launcher's Rust commands run without Tauri.

- **Phase A (done):** with `data/data.rom` present, `shin/src/ios.rs` opens on the launcher's page.
  `shin-window`'s `run_window_after` runs a `Prelude` (the launcher) in the event loop until it gives the game's
  command line, then starts the game there in its place. The page is served from `ui/` next to the app's binary
  (copied in by CI) under `catbox://localhost/`. `launcher/ui/ios-bridge.js` stands in for `window.__TAURI__`:
  `invoke` posts `{id, cmd, args}` to the app, which runs the command on a thread of its own
  (`launcher/src/ios.rs`'s `call`) and answers with `window.__catbox.reply`; events (`emit`) go to
  `window.__catbox.event`. The commands are `lib.rs`'s own: on iOS its `tauri` is a small stand-in
  (`ios_tauri.rs`), and `launcher/Cargo.toml` leaves Tauri and its plugins out. Dialogs are boxes drawn by the page
  (the web view shows no `confirm`), links open in Safari, and AltStore or SideStore update the app, so the launcher's
  update check is off. Files are picked with the system's document picker (`shin/src/ios/picker.rs`, used in place:
  an NSP is several GB, so nothing is copied), through the page's `dialog.open`; `dialog.save` picks a folder and
  puts the file in it under its suggested name. Without game data the launcher shows its setup, so the NSPs and keys
  can be picked from anywhere; ones already put in Documents are still set up at once. A screenshot is shared with the
  system's share sheet (`shin/src/ios/share.rs`); its Save Image needs `NSPhotoLibraryAddUsageDescription`, which the
  AltStore source declares too. The Show folder buttons open the folder in the Files app (`shareddocuments://` and its
  path; a file shows the folder it is in).
- **Phase B (done):** the title's Exit (after writing the save) calls `shin_window::end_game`, and the host drops the
  game, its window and its GPU device and shows the launcher's page again; Play can start the game again, with
  another language or mods. What the game kept once per process is now per game: the executable, the mods' script
  patches and text tables (`asset/executable.rs`, `script_patches.rs`, `texts.rs`) are replaced at each start, the
  button prompts' atlas and key names (`ui/prompts.rs`) are made again with the new device, and the deadlock check and
  task pools (`lib.rs`'s `prepare`) start once. winit on iOS has no window teardown, so a window is hidden before it is
  dropped.
- **On phones** (Android too), the music player is its own tab, Music, instead of the panel beside Play: a phone's
  screen is too small for both. `app.js` moves the panel into the tab; in landscape the player's controls and the
  track list sit side by side.

### 3. Controllers

Through the GameController framework (`shin-input/src/ios.rs`; the desktop's SDL is not built for iOS): every
connected pad's extended gamepad profile is read once a frame and fused into the same pad state Android's controller
fills. Apple names the face buttons by position as SDL does, so they map through `GamepadButton::from_position` and the "confirm
with the bottom button" setting applies as on other platforms. A pad pressed or pushed past halfway becomes the device
the button prompts follow, its maker from `vendorName` and `productCategory`. A controller's light bar (DualSense,
DualShock 4) is set to the launcher's gold.

### Haptics

While playing by touch, the game's menu sounds (`audio/sys_se.rs`'s `play_sys_se`) come with a tap
(`shin/src/ios/haptics.rs`): a selection tick for moving between items and turning pages, a light tap for choosing, a
soft one for going back, and the error buzz. With a controller the controller rumbles instead, through its own
CoreHaptics engine (`GCController.current`'s `haptics`): a tenth of a second for choosing, stronger for an error, none
for moving (the game itself never vibrates). The Advanced tab's Vibration (iOS only) turns both off. The taps were
tried on a phone; the controller's rumble is not yet tested.

### Music in the background

The app may play on in the background (`UIBackgroundModes` `audio`), and the lock screen and Control Center show
the track playing, with its buttons (`shin/src/ios/now_playing.rs`, Apple's MediaPlayer framework):

- **The launcher's player** keeps playing. The web view stops Web Audio when the phone locks but not an `<audio>`
  element, so on iOS the player's graph goes out through a media stream that one plays (`music.js`'s `lockedOutput`),
  only while a track plays. Phones let sound start only during a tap, so the player makes and starts its output in
  the tap itself, before the track has loaded (`wakeAudio`); `with_autoplay` also lets the web view start the
  element without one. If the player's clock has not moved 2 seconds after a track starts, it tries once more and
  says so, with the audio's state. `music.js` tells the app the track, whether it plays, how far in and how long it
  plays (`now_playing`); play, pause, next and previous press the player's own buttons (`window.__catboxMedia`). The
  page also describes the track through the Media Session API. Tried on a phone (test build 30): the music plays,
  also locked, and the lock screen shows the launcher's player with its buttons. The app once also played silence
  through its own output, to be sure iOS gave it that player; starting that output stopped the web view's audio (the
  player's clock stuck at 0:00), and the lock screen shows the player without it.
- **The game:** with the Advanced tab's "Sound in the background" on (phones; off by default), its sound plays on and
  the lock screen shows the BGM's title (`audio/bgm_player.rs`), with play and pause. Off, the sound is paused there.
  Paused, not muted: iOS keeps an app with background audio awake while its output runs, even silent, so the iOS
  output is shin-audio's own (`ios_output.rs`, otherwise as kira's cpal backend, whose stream cannot be paused).
  Coming back to the app starts it again, also after a pause from the lock screen.

No artwork yet: objc2-media-player binds `MPMediaItemArtwork`'s initializer for macOS only. Both play on when locked
on a phone.

### Opening files from other apps

"Open in Open Catbox" from Files, Messages, Mail or AirDrop: `Info.plist` declares zip archives and any data
(`public.data`, as a `SAVEDATA` has no extension), at the Alternate rank so the app is never the default. winit owns
the app delegate, so its copy here answers `application:openURL:options:` (`third_party/winit/PATCHED.md`); the
launcher's host passes the files to the page (`launcher::ios::opened`, the `files-opened` event and `opened_files`),
which adds a `.zip` as a mod and, once asked, imports a `SAVEDATA` (or a file without an extension) as the save,
backing up the old one; anything else only gets a message, as iOS offers every file (`app.js`'s `openFiles`, one file
at a time). Files opened during the game wait for the launcher; ones opened before the game is set up wait until it
is.

### Low Power Mode

While it is on (`NSProcessInfo.isLowPowerModeEnabled`, read every frame), the game is held to 30 frames a second, or
its own lower cap (`App::display`); it goes back when Low Power Mode goes off.

### Icons and launch screen

`ios/Assets.xcassets`, compiled by the workflow with `actool` into the app's `Assets.car`, whose partial `Info.plist`
gives the icons' entries:

- **AppIcon:** one 1024-pixel icon, with iOS 18's dark and tinted ones. The plain one is drawn edge to edge (iOS
  rounds the corners); the dark one is the butterfly on nothing, as iOS draws its own dark background; the tinted one
  is that in grey.
- **The launch screen** (`UILaunchScreen`): the butterfly (`LaunchLogo`, 200 points) on the launcher's background
  (`LaunchBackground`, `--night-0`), so the page follows it without a flash.

All are drawn from `launcher/icon.svg` with ImageMagick: its `<use href>` written as `xlink:href` (ImageMagick's librsvg
is older), the `rx` dropped from the background for the plain icon, and the background left out for the others; the
dark and tinted ones and the logo at 8 bits, the tinted one in grey.

### 4. Releases

`.github/workflows/ios.yml` keeps two AltStore/SideStore sources, each a JSON file listing one build:

- **Releases:** once a release is published (or by hand for a tag), the IPA of that tag and an `altstore.json` are
  attached to the release, as the Android APK is. The stable source's address is
  `https://github.com/vVKamiVv/Open-Catbox-Project/releases/latest/download/altstore.json`: GitHub points
  `releases/latest` at the newest release, so the address never changes and each new release shows as an update.
  v1.0.0 is the first release with an IPA (tags before it cannot build one).
- **Test builds:** each push to `ios` replaces the IPA and `altstore.json` on the `ios-beta` pre-release. Pre-releases
  are skipped by `releases/latest`, the launchers' update check and the website.

Both use the launcher's version (the release tags', and what the launcher shows) and the workflow's run number as the
build, so the higher build is always the newer one, from either source. Test builds before this used the game's
version (0.8.1): AltStore may count one of those as newer than a release with a lower version, so a copy installed
from one is best replaced by hand once.

## Installing

You need the IPA and a sideloading tool on a Windows PC or Mac. A free Apple ID works; its apps must be refreshed every
7 days (AltStore and SideStore do it over Wi-Fi), and it allows 3 sideloaded apps at once.

1. **AltStore** (or SideStore): install AltServer on the PC and AltStore on the phone, as
   [altstore.io](https://altstore.io) explains. With iOS 16 or later, turn on Developer Mode on the phone (Settings >
   Privacy & Security) when it asks.
2. **The source:** in AltStore, Sources > **+**, and add the releases' source,
   `https://github.com/vVKamiVv/Open-Catbox-Project/releases/latest/download/altstore.json`, or for test builds
   `https://github.com/vVKamiVv/Open-Catbox-Project/releases/download/ios-beta/altstore.json`.
3. **Install:** Browse > Open Catbox > **Free** (or Get). Each later build shows in My Apps as an update; updating
   keeps the app's files. (Without a source: download `OpenCatbox.ipa` from a release, or **OpenCatbox-ios** from
   an **iOS** run's Artifacts on the Actions tab and unzip it, and choose the IPA in My Apps > **+**.)
4. **Open it.** Without the game the launcher opens on its setup; opening the app also creates its folder in the
   Files app.
5. **The game,** one of:
   - **Set up in the launcher:** copy the base game's `.nsp` (and the 1.0.3 update's, for Japanese) and `prod.keys`
     to the Files app, then pick them in the setup. It unpacks the game (about 11 GB, so the phone needs that much
     free beside the `.nsp`). The `.nsp` files can then be deleted.
   - **Set up from the app's folder:** move the `.nsp` files, `prod.keys` and `title.keys` into **On My iPhone >
     Open Catbox** in the Files app, and open the app. It unpacks the game, downloads the English patch, and asks
     to be reopened.
   - **Or copy a set-up game:** on the PC, the launcher's game folder holds `data` (with `data.rom` and `languages`)
     once set up.
     Copy that whole `data` folder to the phone's **Files > On My iPhone > Open Catbox**, best over the cable with
     the file sharing of iTunes or Apple Devices on Windows.

   For an existing save, copy `SAVEDATA` (and `settings.json`, if wanted) into a `saves` folder there.
6. Open the app again, if it asked.

The log of the last run is `logs/shin.log` in the same folder; `shin.1.log` to `shin.4.log` are the runs before.

## Status

The game runs on an iPhone, at 60 frames a second, set up on the phone from the player's NSPs and keys, and
installs through the test builds' AltStore source (on some networks GitHub's release downloads crawl; downloading the
IPA in Safari and adding it in AltStore's My Apps works). The launcher in the same app runs on the phone, fits its
screen, and comes back after the game (phases A and B), picks files with the system's picker, shares screenshots,
opens folders in Files and plays with controllers. The menu taps (Haptics) work there, and the launcher's music plays
on when the phone is locked, with its player and buttons on the lock screen (Music in the background).

Not yet tested: the releases' AltStore source (v1.0.0 on) and iPads.

### Known issues

- **The on-screen keyboard during the game.** Now and then the keyboard appears while the game runs and does not hide
  by itself. It is rare and not tied to any one action (Play is not it). Left unfixed for now. What is known:
  - The game never asks for text input: nothing calls `set_ime_allowed`.
  - winit's iOS view (`third_party/winit/src/platform_impl/ios/view.rs`) returns true from
    `canBecomeFirstResponder` and implements `UIKeyInput`, so whenever UIKit makes it the first responder, the
    keyboard shows. That is the likely source.
  - `shin/src/ios.rs` calls `endEditing(true)` on the launcher's view before the game starts. That only covers a
    keyboard the launcher's page left open.

  Possible fixes: in the patched winit, `canBecomeFirstResponder` returns true only while IME is allowed; or the game
  resigns first responder on its window when the keyboard appears; or a floating button hides the keyboard.
