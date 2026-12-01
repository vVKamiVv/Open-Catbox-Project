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
- **Setup:** the launcher's NSP setup (`launcher/src/setup.rs`) is pure Rust, so it can run on the phone later.

## The order of work

### 1. The game alone (this milestone)

The game (`shin`) built for `aarch64-apple-ios` as an app, without the launcher:

- `shin/src/ios.rs` starts it from `main` with its folder in the app's **Documents**, laid out as on Android
  (`android.rs`; the shared part is `phone.rs`): `data/` (as the PC launcher sets it up), `saves/SAVEDATA` and
  `settings.json`, `language.txt`, `logs/shin.log`. `UIFileSharingEnabled` and `LSSupportsOpeningDocumentsInPlace`
  (`ios/Info.plist`) show Documents in the Files app, so a data folder and a save set up on a PC are copied in by hand.
  Without `data/data.rom` the app shows a short message saying so, instead of starting the game.
- The audio session's category is Playback, so the sound plays with the ring switch on silent.
- The phone behaviour Android has applies to iOS too: the Switch's button prompts until a controller is used, the
  phone frame-rate caps (60 by default), the Resolution and "Keep screen on" settings, the art in the bars beside the
  canvas. The status bar and background sound settings are Android's only: iOS hides the status bar, and pauses an app
  in the background.
- The home indicator is hidden, and a swipe at a screen edge needs a second one to leave the game.
- The canvas is laid out in the whole screen (`WindowState::size` in `shin-window`): winit's `inner_size` on iOS is
  only the safe area, while touches and `Resized` use the whole screen. The 16:9 canvas clears the notch anyway (its
  side bars are wider than the notch). `CADisableMinimumFrameDurationOnPhone` lets the 90 and 120 frame caps run on
  ProMotion screens.
- An iOS app cannot quit itself (winit ignores it): the title's Exit returns to the title, after writing the save.
  Exports (the galleries' pictures, music and movies) go to `Documents/Umineko`.
- CI (`.github/workflows/ios.yml`) builds an unsigned `OpenCatbox.ipa` on each push to `ios`, kept as the run's
  artifact.

### 2. The launcher in the same app

iOS gives an app one process, so the launcher (Tauri) and the game must share it. On Android the game runs in a
process of its own and ends with `process::exit`; on iOS the launcher has to hand its window over to the game and get
it back when the game ends, in one event loop (UIKit allows only one `UIApplicationMain`). This is the big job: Tauri
on iOS owns the event loop (through `tao`, not winit), so either the game runs inside Tauri's loop or the launcher's
screens are drawn by the game. To be decided once the game runs well alone.

### 3. Controllers

Through the GameController framework (`GCController`): gilrs has no iOS backend, so the pads' buttons and sticks are
read there and fed into `shin-input` as Android's are. The button prompts follow the pad's maker
(`GCController.productCategory`).

### 4. Releases

The IPA attached to each release, as the Android APK is, and a SideStore source (a JSON file listing the versions),
so installed copies see updates.

## Installing a test build

You need the IPA and a sideloading tool on a Windows PC or Mac. A free Apple ID works; its apps must be refreshed every
7 days (AltStore and SideStore do it over Wi-Fi), and it allows 3 sideloaded apps at once.

1. **The IPA:** open the repository's Actions tab, the latest **iOS** run on the `ios` branch, and download
   **OpenCatbox-ios** from its Artifacts. Unzip it to get `OpenCatbox.ipa`.
2. **AltStore** (or SideStore): install AltServer on the PC and AltStore on the phone, as
   [altstore.io](https://altstore.io) explains. With iOS 16 or later, turn on Developer Mode on the phone (Settings >
   Privacy & Security) when it asks.
3. **Install:** in AltStore on the phone, My Apps > **+**, and choose `OpenCatbox.ipa` (sent to the phone through
   iCloud Drive, AirDrop or the Files app).
4. **Open it once.** Without data it shows a message; that creates its folder in the Files app.
5. **The data:** on the PC, the launcher's game folder holds `data` (with `data.rom` and `languages`) once set up.
   Copy that whole `data` folder to the phone's **Files > On My iPhone > Open Catbox** (through iCloud Drive, a USB
   drive, or the file sharing of iTunes / Apple Devices on Windows). For an existing save, copy `SAVEDATA` (and
   `settings.json`, if wanted) into a `saves` folder there.
6. Open the app again.

The log of the last run is `logs/shin.log` in the same folder.

## Status

Milestone 1 is written and built by CI, but not yet tried on a phone.
