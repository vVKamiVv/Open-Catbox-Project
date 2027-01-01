# iOS port

How the port runs on iPhones and iPads, how it is built and installed, and what each part of the work did. Work
started on 2026-12-01 on the `ios` branch, after Android shipped ([android-port.md](android-port.md)); the branch has
since been merged into `master`, and pushes to `ios` still produce test builds (see Releases). v1.0.0 is the first
release with an iOS app. It needs iOS 15 or later (`MinimumOSVersion` in `ios/Info.plist`).

The App Store is not an option: setting the game up needs the player's own Switch keys and dump, which Apple's review
would not accept. Players install the app by **sideloading** with AltStore or SideStore, which sign it on the
player's computer with their own Apple ID.

Related documents: [launcher.md](launcher.md), section iOS, for what the launcher does differently on iOS;
[engine-internals.md](engine-internals.md) §18 for the phone settings.

## Where the iOS code is

| Path | What it does |
|---|---|
| `shin/src/ios.rs` | The app's entry point: the app's folder, setup from a dump in Documents, the launcher's page in a web view, starting the game |
| `shin/src/phone.rs` | Shared with Android: the log files |
| `shin/src/ios/` | The document picker (`picker.rs`), the share sheet (`share.rs`), haptics (`haptics.rs`), the lock screen's player (`now_playing.rs`) |
| `launcher/src/ios.rs`, `launcher/src/ios_tauri.rs`, `launcher/ui/ios-bridge.js` | The launcher's commands run without Tauri (see step 2) |
| `shin-input/src/ios.rs` | Controllers, through Apple's GameController framework |
| `shin-audio/src/ios_output.rs` | The sound output, which can be paused (see Music in the background) |
| `shin-window/src/lib.rs` | `run_window_after` and `end_game`: the launcher and the game sharing one event loop |
| `third_party/winit` | The same patched winit as Android; `third_party/winit/PATCHED.md` lists the changes |
| `ios/Info.plist`, `ios/Assets.xcassets` | The app's settings, icons and launch screen |
| `.github/workflows/ios.yml` | Builds the IPA and publishes the AltStore sources |

## Building

The IPA is built by CI on GitHub's macOS runners; the project has no local iOS build script. `.github/workflows/ios.yml`
does the following:

1. `rustup target add aarch64-apple-ios`, then
   `cargo build --release --locked --target aarch64-apple-ios -p shin --bin shin`, with
   `IPHONEOS_DEPLOYMENT_TARGET=15.0`.
2. Makes `Payload/OpenCatbox.app` from the `shin` binary (renamed `OpenCatbox`), `ios/Info.plist` and the launcher's
   page (`launcher/ui`, copied to `ui/`).
3. Sets the version in `Info.plist` with `plutil`, and compiles `ios/Assets.xcassets` into `Assets.car` with
   `xcrun actool`, merging the icons' entries into `Info.plist`.
4. Zips `Payload` into `OpenCatbox.ipa`, unsigned. AltStore or SideStore signs it at install.

These steps have only run on GitHub's macOS runners. Running the same commands by hand on a Mac with Xcode and Rust
should build the IPA, but nobody has tried it. Without a Mac, push to the `ios` branch and take the IPA
from the run (Installing, step 3).

Testing needs a real iPhone or iPad; there is no simulator build.

## What already fit

- **Rendering:** wgpu on Metal, as on macOS.
- **Window and touch:** winit's iOS backend runs the game in a full-screen view and sends touches as
  `WindowEvent::Touch`, which `shin-input` already turns into the game's gestures, as on Android.
- **Movies:** VideoToolbox, the decoder the macOS build uses (`shin-video/src/h264_decoder/video_toolbox.rs`), is the
  same framework on iOS. iOS apps cannot start other programs, so the ffmpeg fallback never applies: a movie
  VideoToolbox cannot decode is skipped.
- **Sound:** kira through cpal, which plays through Core Audio's RemoteIO on iOS.
- **Setup:** the launcher's NSP setup (`launcher/src/setup.rs`) is pure Rust, so it runs on the phone too.

## The order of work

### 1. The game alone (done)

The game (`shin`) built for `aarch64-apple-ios` as an app, without the launcher.

- **The app's folder** is its **Documents** folder, laid out as on Android (`shin/src/android.rs`): `data/` (as the
  PC launcher sets it up), `saves/SAVEDATA` and `settings.json`, and `logs/shin.log`. `UIFileSharingEnabled` and
  `LSSupportsOpeningDocumentsInPlace` (`ios/Info.plist`) make the Files app show Documents, so a data folder and a
  save set up on a PC can be copied in by hand.
- **Setup from a dump in Documents:** when `data/data.rom` is missing and a dump is in Documents, the app sets the
  game up itself at start. It takes the largest `.nsp` as the base game and the next largest as the 1.0.3 update,
  and needs `prod.keys`; `title.keys` is used when present. It runs the launcher's own setup (`launcher/src/setup.rs`
  and `nx/`) and English patch download (`langs.rs`), from the launcher crate, which the game depends on for iOS. It
  shows the progress, then asks the player to reopen the app. If the English patch cannot be downloaded the game is
  in Japanese, and the launcher's Languages tab can install the patch later. Without a dump, the launcher opens on
  its setup (step 2).
- **Sound:** the audio session's category is Playback, so the sound plays with the ring switch on silent.
- **Phone behaviour shared with Android:** the game starts in touch mode (touch buttons in the side bars, button
  prompts hidden until a controller or keyboard is used); the phone frame-rate caps (60 by default); the
  Resolution, Keep screen on, Borders, Quick buttons and Sound in the background settings; and the art in the bars
  beside the picture. The Status bar setting is Android only, because iOS hides the status bar.
- **Screen edges:** the home indicator is hidden, and a swipe from a screen edge must be repeated to leave the game
  (`with_preferred_screen_edges_deferring_system_gestures` in `shin-window/src/lib.rs`).
- **Layout:** the canvas is laid out in the whole screen (`WindowState::size` in `shin-window`), because on iOS
  winit's `inner_size` is only the safe area while touches and `Resized` use the whole screen. The 16:9 picture
  clears the notch anyway, as its side bars are wider than the notch.
- **Frame rate:** `CADisableMinimumFrameDurationOnPhone` in `Info.plist` lets the 90 and 120 frame caps run on
  ProMotion screens.
- **Exit:** an iOS app cannot quit itself (winit ignores the request), so the title's Exit writes the save and
  returns to the launcher (step 2).
- **Exports** from the galleries (pictures, music and movies) go to `Documents/Umineko` (`shin/src/export.rs`).

### 2. The launcher in the same app

iOS gives an app one process and one event loop (UIKit allows only one `UIApplicationMain`), so the launcher and the
game must share both. Tauri on iOS owns the event loop itself (through `tao`), so the iOS app does not use Tauri.
Instead, the game's winit event loop shows the launcher's own page (`launcher/ui`) in a web view (`wry`, the web
view library Tauri uses), and the launcher's Rust commands run without Tauri.

- **Phase A (done): the app opens on the launcher's page,** unless it is setting up a dump placed directly in
  Documents.
  - `run_window_after` in `shin-window` runs a `Prelude` (here, the launcher) in the event loop until the launcher
    returns the game's command line, then starts the game in its place.
  - The page is served from `ui/` next to the app's binary (copied in by CI) at `catbox://localhost/`.
  - `launcher/ui/ios-bridge.js` stands in for `window.__TAURI__`: `invoke` posts `{id, cmd, args}` to the app, which
    runs the command on its own thread (`call` in `launcher/src/ios.rs`) and answers through
    `window.__catbox.reply`; events (`emit`) go to `window.__catbox.event`.
  - The commands are the same ones as in `launcher/src/lib.rs`. On iOS, the `tauri` they use is a small stand-in
    (`launcher/src/ios_tauri.rs`), and `launcher/Cargo.toml` leaves Tauri and its plugins out.
  - Dialogs are boxes drawn by the page, because the web view shows no `confirm`. Links open in Safari. AltStore or
    SideStore update the app, so the launcher's update check is off.
  - Files are picked with the system's document picker (`shin/src/ios/picker.rs`) through the page's
    `dialog.open`, and used where they are: an NSP is several GB, so nothing is copied. `dialog.save` picks a folder
    and puts the file in it under its suggested name. NSPs and keys already in Documents are still set up at once.
  - A screenshot is shared with the system's share sheet (`shin/src/ios/share.rs`). Its Save Image action needs
    `NSPhotoLibraryAddUsageDescription`, which the AltStore source must list too (ios.yml copies every usage
    description into it).
  - The Show folder buttons open the folder in the Files app (`shareddocuments://` and its path; for a file, the
    folder it is in).
- **Phase B (done): Exit returns to the launcher.** The title's Exit calls `shin_window::end_game`. The host
  calls the game's exit hook to save, drops the game, its window and its GPU device, and shows the launcher's page
  again. Play can then start the game again, with another language or other mods. State the game used to keep once
  per process is now per game start:
  - The executable, the mods' script patches and the text tables (`asset/executable.rs`, `script_patches.rs`,
    `texts.rs`) are replaced at each start.
  - The button prompts' atlas and key names (`ui/prompts.rs`) are made again with the new GPU device.
  - The deadlock check and the task pools (`prepare` in `shin/src/lib.rs`) start only once.
  - winit on iOS has no window teardown, so a window is hidden before it is dropped.
- **The music player** is its own launcher menu item, Music, as on every system. On a screen wider than 760 px and
  taller than 500 px (an iPad or a desktop window) the player's controls and the track list sit side by side;
  otherwise they stack.

### 3. Controllers

Controllers go through Apple's GameController framework (`shin-input/src/ios.rs`); the desktop's SDL3 is not built
for iOS. Once a frame, every connected pad's extended gamepad profile is read and merged into the same pad state that
Android's controller code fills. Apple names the face buttons by position, as SDL does, so they map through
`GamepadButton::from_position`, and the "Confirm button" setting applies as on other systems. A pad with a button
pressed or a stick pushed past halfway becomes the device the button prompts follow, with its maker taken from
`vendorName` and `productCategory`. A controller's light bar (DualSense, DualShock 4) is set to gold.

### Haptics

While the player uses touch, the game's menu sounds (`play_sys_se` in `audio/sys_se.rs`) come with a haptic tap
(`shin/src/ios/haptics.rs`): a selection tick for moving between items and turning pages, a light tap for choosing,
a soft one for going back, and the error buzz. With a controller, the controller rumbles instead, through its own
CoreHaptics engine (`GCController.current`'s `haptics`): a tenth of a second for choosing, stronger for an error, none
for moving. The original game never vibrates. The Advanced tab's Vibration row (iOS only) turns both off. The taps
were tried on a phone; the controller rumble is not yet tested.

### Music in the background

The app may keep playing in the background (`UIBackgroundModes` `audio` in `Info.plist`), and the lock screen and
Control Center show the playing track with its buttons (`shin/src/ios/now_playing.rs`, Apple's MediaPlayer
framework).

- **The launcher's music player** keeps playing.
  - The web view stops Web Audio when the phone locks, but not an `<audio>` element. So on iOS the player's audio
    graph goes out through a media stream that an `<audio>` element plays (`lockedOutput` in `music.js`), only while
    a track plays.
  - iOS lets sound start only during a tap, so the player creates and starts its output in the tap itself, before
    the track has loaded (`wakeAudio`). `with_autoplay` (in `shin/src/ios.rs`) also lets the web view start the
    element without a tap.
  - If the player's clock has not moved 2 seconds after a track starts, the player tries once more and shows a
    message with the audio's state.
  - `music.js` tells the app the track, whether it plays, the position and the length (`now_playing`). Play, pause,
    next and previous on the lock screen press the player's own buttons (`window.__catboxMedia`). The page also
    describes the track through the Media Session API.
  - Tried on a phone (test build 30): the music plays, also when locked, and the lock screen shows the launcher's
    player with its buttons.
  - Do not add a second, silent output from the app to claim the lock screen player: an earlier build did, and
    starting that output stopped the web view's audio (the player's clock stuck at 0:00). The lock screen shows the
    player without it.
- **The game:** with the Advanced tab's "Sound in the background" on (off by default), the game's sound keeps
  playing and the lock screen shows the BGM's title (`audio/bgm_player.rs`), with play and pause. With the setting
  off, the sound is paused in the background. It is paused, not muted as on Android, because iOS keeps an app with
  background audio awake while its output runs, even silently. That is why the iOS sound output is shin-audio's own
  (`shin-audio/src/ios_output.rs`), which works like kira's cpal backend but can be paused. Coming back to the app
  starts the sound again, also after a pause from the lock screen.

The lock screen shows no artwork yet: `objc2-media-player` binds `MPMediaItemArtwork`'s initializer for macOS only.

### Opening files from other apps

"Open in Open Catbox" works from Files, Messages, Mail and AirDrop. `Info.plist` declares zip archives and any data
(`public.data`, because a `SAVEDATA` file has no extension), at the Alternate rank so the app is never the default.

- winit owns the app delegate, so the patched copy answers `application:openURL:options:`
  (`third_party/winit/PATCHED.md`).
- The launcher's host passes the files to the page (`launcher::ios::opened`, the `files-opened` event and
  `opened_files`).
- The page (`openFiles` in `app.js`, one file at a time) adds a `.zip` as a mod, and, after asking, imports a
  `SAVEDATA` (or another file without an extension) as the save, backing up the old one. Any other file only gets a
  message, because iOS offers every file to the app.
- Files opened during the game wait for the launcher; files opened before the game is set up wait until it is.

### Low Power Mode

While Low Power Mode is on (`NSProcessInfo.isLowPowerModeEnabled`, read every frame), the game runs at 30 frames a
second at most (`App::display` in `shin/src/app.rs`). It goes back to the chosen cap when Low Power Mode goes off.

### Icons and launch screen

`ios/Assets.xcassets` is compiled by the workflow with `actool` into the app's `Assets.car`; actool's partial
`Info.plist` gives the icons' entries.

- **AppIcon:** one 1024-pixel icon, plus iOS 18's dark and tinted variants. The plain icon is drawn edge to edge
  (iOS rounds the corners). The dark one is the letters on a transparent background, because iOS draws its own dark
  background; the tinted one is the same in grey.
- **The launch screen** (`UILaunchScreen`): the OC letters (`LaunchLogo`, 200 points) on the launcher's background
  colour (`LaunchBackground`, the menu maroon `#2C1A1B`), so the page follows without a flash.

All of them are drawn by `launcher/make-icons.py`: a blue O and a red C in Cinzel, on the dark maroon `#24181A` or
on a transparent background.

### 4. Releases

`.github/workflows/ios.yml` maintains two AltStore/SideStore sources. Each is a JSON file, `altstore.json`, listing
one build.

- **Releases:** when a release is published (or the workflow is started by hand with a tag), it uploads that tag's
  IPA and an `altstore.json` to the release, as release-android.yml does for the APK. The stable source's address is
  `https://github.com/vVKamiVv/Open-Catbox-Project/releases/latest/download/altstore.json`. GitHub points
  `releases/latest` at the newest release, so the address never changes and each new release shows as an update.
  Tags before v1.0.0 cannot build an IPA.
- **Test builds:** each push to the `ios` branch replaces the IPA and `altstore.json` on the `ios-beta`
  pre-release (created on the first run). `releases/latest`, the launchers' update check and the website all skip
  pre-releases.

Every run, including one started by hand without a tag, also keeps the IPA as the run's artifact (`OpenCatbox-ios`).

Both sources use the launcher's version (from the release tag, or from `launcher/Cargo.toml` for test builds) as the
app's version, and the workflow's run number as the build number, so the higher build is always the newer one,
whichever source it came from. Test builds made before this scheme used the game's version (0.8.1): AltStore may
count one of those as newer than a release with a lower version, so a copy installed from one of them should be
replaced by hand once.

## Installing

You need the IPA and a sideloading tool on a Windows PC or a Mac. A free Apple ID works, but its apps must be
refreshed every 7 days (AltStore and SideStore do it over Wi-Fi), and it allows 3 sideloaded apps at once.

1. **AltStore** (or SideStore): install AltServer on the computer and AltStore on the phone, as
   [altstore.io](https://altstore.io) explains. On iOS 16 or later, turn on Developer Mode on the phone (Settings >
   Privacy & Security) when it asks.
2. **The source:** in AltStore, Sources > **+**, and add the releases' source,
   `https://github.com/vVKamiVv/Open-Catbox-Project/releases/latest/download/altstore.json`, or for test builds
   `https://github.com/vVKamiVv/Open-Catbox-Project/releases/download/ios-beta/altstore.json`.
3. **Install:** Browse > Open Catbox > **Free** (or Get). Each later build shows in My Apps as an update; updating
   keeps the app's files. Without a source: download `OpenCatbox.ipa` from a release, or the **OpenCatbox-ios**
   artifact from an **iOS** run on the Actions tab (unzip it), and choose the IPA in My Apps > **+**. On some networks
   GitHub's release downloads through AltStore are very slow; downloading the IPA in Safari and adding it this way
   works.
4. **Open the app.** Without game data the launcher opens on its setup. Opening the app also creates its folder in
   the Files app.
5. **Set up the game,** in one of three ways:
   - **In the launcher:** copy the base game's dump (`.nsp`, `.xci` or `.nup`), the 1.0.3 update `.nsp` if you want
     Japanese, and `prod.keys` (needed for `.nsp` and `.xci`) to the Files app, then pick them in the setup. It
     unpacks the game (about 11 GB, so the phone needs that much free beside the dump). The dump files can be
     deleted afterwards.
   - **From the app's folder:** move the `.nsp` files and `prod.keys` (and `title.keys`, if you have it) into
     **On My iPhone > Open Catbox** in the Files app, and open the app. It unpacks the game, downloads the English
     patch, and asks to be reopened.
   - **By copying a set-up game:** on a PC where the launcher has set the game up, its game folder holds `data`
     (with `data.rom` and `languages`). Copy that whole `data` folder to **Files > On My iPhone > Open Catbox** on the
     phone, preferably over the cable with the file sharing of iTunes or Apple Devices on Windows.

   For an existing save, copy `SAVEDATA` (and `settings.json`, if wanted) into a `saves` folder there.
6. Open the app again, if it asked to be reopened.

The log of the last run is `logs/shin.log` in the same folder; `shin.1.log` to `shin.4.log` are the four runs before.

## Status

On an iPhone, the game runs at 60 frames a second, set up on the phone from the player's NSPs and keys, installed
through the test builds' AltStore source. The launcher runs in the same app, fits the screen, comes back after the
game (phases A and B), picks files with the system's picker, shares screenshots, opens folders in Files, and works
with controllers. The menu taps (Haptics) work, and the launcher's music keeps playing when the phone is locked, with
its player and buttons on the lock screen (Music in the background).

Not yet tested: the releases' AltStore source (v1.0.0 on), iPads, and the controller rumble.

### Known issues

- **The on-screen keyboard during the game.** Now and then the keyboard appears while the game runs and does not
  hide by itself. It is rare and not tied to any one action (pressing Play is not the cause). Left unfixed for now.
  What is known:
  - The game never asks for text input: nothing calls `set_ime_allowed`.
  - winit's iOS view (`third_party/winit/src/platform_impl/ios/view.rs`) returns true from
    `canBecomeFirstResponder` and implements `UIKeyInput`, so whenever UIKit makes it the first responder, the
    keyboard shows. That is the likely cause.
  - `shin/src/ios.rs` calls `endEditing(true)` on the launcher's view before the game starts. That only covers a
    keyboard the launcher's page left open.

  Possible fixes: in the patched winit, return true from `canBecomeFirstResponder` only while IME is allowed; or
  have the game resign first responder on its window when the keyboard appears; or add a floating button that hides
  the keyboard.
