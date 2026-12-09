# Android: the plan

Whether the port can run on Android phones, tablets and Chromebooks, what is in the way, and the order to do it in.
The fixes found by testing, before a release, are planned in `android-fixes.md`.
Written 2026-11-08, when work started. File references are as of v0.3.1. The decisions are at the end.
Android shipped in v0.5.0 (2026-11-30): "Where it stands" and "The order of work" are the plan as written then;
Status says what was done.

## Where it stands

**Some groundwork came from upstream shin:**

- **Window:** winit is built with `android-native-activity` (`shin-window/Cargo.toml:37`). `run_window` already takes the
  `AndroidApp` and hands it to the event loop (`shin-window/src/lib.rs:1055-1064`), and the desktop-only window
  attributes are skipped there (`lib.rs:203`).
- **Rendering:** wgpu uses Vulkan, or OpenGL ES where a phone has no usable Vulkan.
- **Returning to the app** once it is running is handled: `resumed` re-creates the surface (`surface_reinit`,
  `shin-render/src/init.rs:242`, called from `lib.rs:661`).
- **Audio:** kira plays through cpal 0.15, which has an Android output (AAudio, OpenSL ES on older phones).
- **File reads:** positional reads use the `unix` implementation (`shin-primitives/src/stateless_reader/sys/mod.rs`),
  which covers Android.
- **Touch:** the Switch game was made for a touch screen, and the port already reproduces its gestures (tap, long
  press, drag, flick: `shin/src/ui/gesture.rs`). They were fed by the mouse only, and winit's touch events were not
  read (`shin-input/src/raw_input_state.rs:294` at the time). Touch only had to be routed into them, which step 3
  did.

**Missing in the game:**

- **No Android entry point.** Android loads a native library (`cdylib`) and calls `android_main`. shin is a normal
  program with a `main`.
- **Going to the background.** There is no `suspended` handler (`lib.rs:618` has only `resumed`). On Android the
  window's surface is destroyed when the player switches apps, and drawing to it then crashes. It must be dropped,
  drawing and sound paused, and the save written, since Android can end a backgrounded app without warning.
  Switching away while the game is still starting reaches `todo!()` (`lib.rs:644` and `649`).
- **Folders.** `dirs_next` has no answer on Android, and the game asks it for:
  - the save (`shin/src/savedata.rs:52`);
  - the game data (`shin/src/asset/system/locate.rs:110`);
  - exports from the galleries (`shin/src/export.rs:232,256`, `shin/src/character_box.rs:330`).

  These come from the app's own storage (`AndroidApp::internal_data_path` / `external_data_path`) instead.
- **Movies.** In `shin-video/src/h264_decoder/mod.rs`, Android falls into the last branch, which starts an ffmpeg
  program; that cannot work there. It needs its own decoder: see below.
- **Controllers.** gilrs 0.11, the desktop's controller library then (SDL3 now), had no Android backend. Android reports controller buttons and sticks to the app as key
  and motion events, which shin-input would map instead.
- **PC-only settings.** Window mode, window size, V-Sync, F11, and the keyboard bindings and their prompts have no
  meaning on a phone. The PC tab of the config menu needs a reduced version (done in the fixes: the Advanced tab).

**The launcher does not fit Android as it is.** It is a desktop program that starts `shin` as a separate process
(`launcher/src/main.rs`, `launch`), installs and updates itself, and reads the player's NSPs and `prod.keys` from
paths. An Android app cannot start another program, and files the player picks come as `content://` links rather than
paths. The parts that are plain Rust can be reused as they are: the dump reader (`launcher/src/nx/`), setup, language
downloads and the save manager.

## Movies

A fourth decoder, next to Media Foundation, GStreamer and VideoToolbox, uses Android's own MediaCodec. It goes
through the NDK, from Rust, with the `ndk` crate's `media_codec`:

- H.264 samples from the MP4 track go in, as with VideoToolbox.
- Decoded pictures come out in presentation order.
- The output format varies by phone: NV12 (which `nv12.rs` already converts) or planar YUV 4:2:0. Both must be
  handled.

The risk is phone-specific behaviour, so it needs testing on more than the emulator.

## The order of work

### 1. The game builds and runs in the emulator

- A small `cdylib` with `android_main`, which starts shin's app with the folders above.
- Built with `cargo-ndk` (or `xbuild`) into an APK, for `arm64-v8a` (phones) and `x86_64` (the emulator).
- The game data is copied to the app's folder by hand (`adb push`) for now, from a data folder the PC launcher set up.
- Locked to landscape, full screen with the system bars hidden.

### 2. Background and return

- A `suspended` handler: drop the surface, pause the sound and the game's time, write the save. Then `resumed`
  continues as it does now.
- Replace the two `todo!()`s with waiting for the surface again.
- The system Back button acts as the game's cancel.

### 3. Touch and controllers

- Feed winit's touch events into the gesture recognizer the mouse uses now.
- Map Android's controller key and motion events to shin-input's actions.
- Button prompts follow the last input, as on PC.

### 4. Movies

The MediaCodec decoder, with the same test as on Linux and macOS: decode the ffmpeg B-frame movie and check the frame
count and order. (Done, with the check made in the game instead: see Status.)

### 5. The launcher on the phone

See decision 1. Tauri's Android project for the launcher, with the game's native library in the same APK. The
launcher's setup reads the NSPs and `prod.keys` the player picks through Android's file picker, and writes the game
data into the app's folder. Before setup it shows the storage warning above. Windows-only parts (installing itself,
the updater) are left out on Android, as on Linux and macOS where they differ.

The same step completes controller input (see step 3's limits): the right stick, the analog triggers, a D-pad
reported as hat axes and the pad's name (for its prompts), read from Android's motion events before winit marks them
handled, through the Kotlin part or a winit patch.

### 6. Packages, updates and CI

- **Signing:** the APK is signed with a project key, kept like the updater key (GitHub secrets).
- **Building:** a CI job builds it on Ubuntu with the NDK, uploads it to the release, and the site's Downloads page
  lists it.
- **Updates:** the launcher's updater does not exist on Android. An update is a newer APK from the release page:
  the launcher checks the releases at start and offers it, opening the APK in the browser (`launcher/README.md`);
  apps such as Obtainium can watch GitHub releases for players who want automatic updates.

## Status

Work happened on the `android` branch, merged into `master` for v0.5.0.

- **Step 1, the game in the emulator: done (2026-11-29).** The title screen and the story (Episode 1's first lines)
  draw in the emulator, through Vulkan.
  - **The game is a library.** `shin/src/lib.rs` holds it, with `shin::run`; `shin/src/main.rs` is the PC program
    (`shin.exe`, as before). `shin-android` is the Android library, `libshin_android.so`: its `android_main` calls
    `shin::android::main` (`shin/src/android.rs`), which passes the game the folders below as the launcher's command
    line would.
  - **Folders**, in the app's external files folder (`/sdcard/Android/data/io.github.vvkamivv.opencatbox/files`):
    `data/` laid out as the PC launcher's data folder, `language.txt` (optional: `en`, `enx` or `ja`; else the first
    installed), `saves/` (`SAVEDATA`, `settings.json`) and `logs/shin.log`, this run's log, panics included (the 4 before: `shin.1.log` to `shin.4.log`).
  - **The APK** (`android/build-apk.ps1`): cargo-ndk builds the library for `arm64-v8a` and `x86_64` (minimum API
    28), with the NDK's `libc++_shared.so`, since the sound output is C++. Until step 5, aapt2 packed it alone with
    Android's own NativeActivity; since step 5 it goes into the launcher's app (see there).
  - **Movies were skipped** until step 4: a movie whose decoder cannot start is now skipped with an error in the log,
    on every system, instead of stopping the game (`shin-video/src/video_player.rs`).
  - **The navigation bar's gesture handle** stayed visible until step 5's `GameActivity` hid the system bars.
- **Step 2, background and return: done (2026-11-29).** Checked in the emulator: in the story, Home, then back, then
  Back.
  - **To the background** (winit's `suspended`, `shin-window`): no more frames until the app returns, as the
    window's surface goes; the game writes the save as on closing (`App::suspended`), since Android may end a
    backgrounded app without warning, and silences the sound.
  - **The surface:** `suspended` drops it (`RenderResources::surface` is an `Option`) while the window is still
    valid, as Android expects; `resumed` makes a new one (`recreate_surface`, `shin-window`), and when that fails the
    next frames try again and draw nothing meanwhile, instead of stopping the game.
  - **Back** (`resumed`): a new surface (`surface_reinit`, as before), and the time away does not count as game
    time, so the story waits where it was. Returning while the game is still starting no longer reaches the two
    `todo!()`s: start-up goes on with the same window.
  - **Sound** is muted, not paused (`AudioManager::set_muted`, the main track's volume): kira 0.9 cannot pause its
    output, so music and voices go on silently meanwhile. The test emulator runs without sound; in BlueStacks
    Desktop (2026-11-30) the game is an active AAudio media player while the opening movie plays, and muted in the
    background (logged). The Advanced tab's "Sound in the background" keeps it playing instead.
  - **The Back button** is cancel, always (`bindings::lower`; not in the rebindable table, so it cannot be unbound).
    winit gives it no physical key, only its meaning (`NamedKey::BrowserBack`), which `shin-input` now records as
    `KeyCode::BrowserBack`; winit marks it handled, so Android does not close the app.
- **Step 3, touch and controllers: done (2026-11-30).** Checked in the emulator: taps on the menus, tapping through
  the text, dragging a Config slider, and controller buttons sent with `adb shell input keyevent KEYCODE_BUTTON_*`.
  All of it is in `shin-input/src/raw_input_state.rs`.
  - **Touch** drives the pointer: the first finger down is the left mouse button, and the gestures the mouse already
    feeds (tap, long press, drag, flick) take it from there. A second finger cancels the touch and, with the first,
    makes a pinch (`Pointer::pinch`, read by the Picture Box and Character Box viewers); further fingers are ignored. Touch counts as
    an input device of its own (`InputDevice::Touch`, the start-up device on Android): while it is the last input,
    the button prompts are hidden and the screens' key help becomes touch buttons around the picture
    (`shin/src/ui/touch_bar.rs`, see `android-fixes.md` §2). A key or a controller brings the prompts back.
  - **Controllers:** the desktop's controller library is not used on Android. The buttons (`KEYCODE_BUTTON_A` and the
    rest) come from winit as keys with only Android's key code, which are mapped to button positions (`PadButton`),
    so the "confirm with the bottom button"
    setting applies as on PC. In step 3 the left stick came as touch moves with no finger down, and the rest of a
    controller's axes did not reach the app; step 5 patched winit for them (see there). Both feed one more pad next
    to the desktop's. A D-pad sent as keys arrives as the arrow keys, which Android also uses for a keyboard's arrows; on
    Android they leave the prompts as they are.
  - **A fix for every system:** clipped drawing (the menus' scroll areas and frames) used the window's pixels while
    the picture sits in a centred 16:9 viewport, so on a window wider than 16:9 the clip stayed at the left edge and
    the picture's right side was cut off by the width of the side bar. `RenderPass::set_scissor` now moves and scales the clip with the viewport (`shin-render`).
    It reaches `master` with the Android release.
- **Step 4, movies: done (2026-11-30).** `shin-video/src/h264_decoder/media_codec.rs`, MediaCodec through the `ndk`
  crate (`media`, API 28). Annex B samples (from `Mp4BitstreamConverter`, as for GStreamer) go in with their
  presentation time in microseconds; each picture's start time and duration are looked up again by that time. NV12 is
  asked for; the output format decides: `COLOR_FormatYUV420Planar` (19) is interleaved into NV12, anything else is
  read as semi-planar, with the format's `stride`, `slice-height` and crop. A phone without an H.264 decoder skips the
  movies (there is no ffmpeg to fall back to).
  - **Checked in the emulator** (`c2.goldfish.h264.decoder`): the whole opening movie, 3561 pictures, every sample
    giving one and none out of display order (the decoder logs both at the movie's end), with the right colours;
    and the planar path once, by asking for format 19 in a one-off build.
  - **The decoder test** (`this_systems_decoder_decodes_a_movie`) fails on the API 37 emulator when run as a
    plain program: the codec service's buffer exchange (Codec2's BufferPool) refuses the input ("registerSender
    returned error 4", then "bad input"). An app targeting API 37 fails the same way (found in step 5), one targeting
    35 does not, so a program counts as targeting the newest. The in-game check above stands in for the test. CI
    cannot run it either (step 6 builds only).
  - **Checked on a real arm64 phone:** its hardware decoder keeps up, so decoding stays on the game's thread
    (`android-fixes.md` §4). Other phones' decoders, with their own output formats and alignments, are not yet
    tested.

- **Step 5, the launcher on the phone: done (2026-11-30).** One app: the launcher (Tauri) is the app's main
  screen, and the game a second activity of it.
  - **The Android project** is Tauri's (`cargo tauri android init`, in `launcher/gen/android`), with these changes:
    `GameActivity.kt` (a NativeActivity running `libshin_android.so`, in its own `:game` process, landscape, which
    hides the system bars), its entry in `AndroidManifest.xml`, `MainActivity` as `singleTop` (Tauri's `singleTask`
    brought the launcher to the top of the task when the app's icon was tapped, closing a game left in the
    background), the minimum API 28 (also in `tauri.conf.json`), the app's
    icons (from `launcher/make-icons.py`, on its own dark background, `#24181A`), and two fixes to Tauri's template in
    `app/build.gradle.kts`: debug symbols were kept in release builds too (343 MB instead of 34 MB), and the target
    is API 35, as with API 37 MediaCodec refuses the game's movie input (see step 4).
  - **The launcher** is a library now (`launcher/src/lib.rs`, `run`), as Tauri's Android entry needs; `main.rs` is
    the PC program as before. Its home on Android is the app's external files folder, laid out as a portable home
    (`data/`, `saves/`), which is what the game reads (`launcher/src/android.rs`, through Java with the `jni`
    crate). **Play** writes the game's command line to `launch.txt` there, one argument a line, and starts
    `GameActivity`; the game reads it (`shin/src/android.rs`), so the save, profile and mods chosen in the launcher
    apply as on PC.
  - **Picked files:** Android's file picker gives `content://` links. `content_path` opens one through Android's
    ContentResolver and returns a path named as the file (a link in the app's cache to `/proc/self/fd/<n>`), so mod
    ids and sizes work as on PC. Re-opening that path is refused (the file belongs to the storage service), so the
    commands read and write it through the picker's descriptor (`open_picked`, `create_picked`): setup's NSPs and
    keys, a mod's `.zip`, a save to import or export.
  - **Mod archives made on Windows:** PowerShell's `Compress-Archive` stores folder paths with `\`, which on Android
    (and Linux, macOS) is part of a file's name, so `title\logo.png` unpacked as one file. The launcher now reads `\`
    as a folder separator and checks the result again for paths that would leave the mod's folder (`mods::unzip`).
  - **On a phone the page** hides what has no meaning there (folders to show, move or pick, fullscreen), keeps
    clear of the system bars, and the tabs scroll sideways when upright. Its own updates are a notice that opens
    the new APK (step 6). **Debug logging** is passed on as `log-filter.txt` next to `launch.txt` (removed when
    off), which the game reads when it sets up its log (`info` without it). Before setup it warns that the data
    takes about 11 GB and that uninstalling deletes it with the saves.
  - **Checked in the emulator:** the launcher finds the data and saves, Play starts the game with the movie and the
    system bars hidden, and a mod `.zip` added through the picker.
  - **Checked in BlueStacks Desktop** (Android 16, 2026-11-30): setup from the NSP and
    `prod.keys` picked on the device, language downloads, and exporting a save to Downloads and importing it back (the
    same bytes, with the old save kept in the backups); then the fixes in `android-fixes.md`: the Advanced tab, the
    sound, gallery exports into the shared folders, Exit and Play again, and leaving the game through the launcher's
    icon. BlueStacks Desktop does not pass a PC controller to Android as one, so controllers cannot be tested there.
  - **The game's process** (`:game`) ends with the game (`shin::android::main` exits): Android would otherwise keep
    it cached, and a second Play in it cannot set up the log or winit's event loop again. When Android destroys the
    game's activity (the launcher opened from its icon while the game runs), the patched winit ends the event loop,
    so the game ends the same way.
  - **Controllers, completed:** winit is patched (a copy of 0.30.9 in `third_party/winit`, through
    `[patch.crates-io]`; `third_party/winit/PATCHED.md` lists the changes). A motion event from a joystick-class
    source now goes out as one `DeviceEvent::Motion` per axis, numbered as Android numbers them, instead of a touch;
    `shin-input` reads the sticks (`X`/`Y`, `Z`/`RZ`), the triggers (`LTRIGGER`/`RTRIGGER` or `BRAKE`/`GAS`,
    whichever the pad reports) and a D-pad reported as the hat axes (`HAT_X`/`HAT_Y`). The patch also passes on
    Android's device id, so the prompts follow the controller's maker: `shin-input/src/android.rs` asks Android's
    `InputDevice` for its name, vendor and product once per device (`GamepadFamily::detect`, as on desktop).
    Checked in the emulator with injected joystick motion: the left stick moves the title menu, and the injected
    device ("Virtual") gets the generic prompts. The right stick, triggers and hat need a real controller.

- **Step 6, packages and CI: done (2026-11-30).** CI built, signed and attached the first `OpenCatbox.apk` to
  v0.5.0.
  - **Building:** `.github/workflows/release-android.yml` runs `android/build-apk.ps1` (PowerShell, on Ubuntu too) on
    a published release, or by hand for a tag, signs the APK with the release key and uploads it as
    `OpenCatbox.apk`. On a push to the `android` branch it builds and keeps the APK as the run's artifact, to try on
    a phone, signed with the release key too: an APK signed with another key cannot update the app, and
    uninstalling deletes its data and saves.
  - **Signing:** `build-apk.ps1` signs with the release key when `ANDROID_KEYSTORE` and `ANDROID_KEYSTORE_PASSWORD`
    are set (alias `opencatbox`), else with the debug key. The release job fails without the key's secrets
    (`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`): an APK signed with another key could not update, or be
    updated by, the real one. The key was made on 2026-11-30 and is kept outside the repository like the updater key
    (locally in `%USERPROFILE%\.open-catbox\android.keystore`, PKCS12, alias `opencatbox`, its password in
    `android.keystore.password`, and in the two GitHub secrets). RSA 4096, valid 10,000 days, `CN=Open Catbox Project`.
    Its certificate's SHA-256 is `7c6c493b1b274113f9939574e4bdc70e9e0fb77ed6951fd07a8ea43a91940413`, which
    `apksigner verify --print-certs OpenCatbox.apk` shows for a genuine APK. Losing the key means installed copies
    can never be updated, so the folder needs a backup.
  - **The Downloads page** has an Android panel (`OpenCatbox.apk`, picked as "your system" on Android): installing,
    the 11 GB, that uninstalling deletes the saves, and updating from the app's notice or with Obtainium.
  - **Versions:** `build-apk.ps1` passes the launcher's version (`launcher/Cargo.toml`) to Tauri, which sets the APK's
    version from it (`versionCode` major × 1000000 + minor × 1000 + patch), so each release installs over the one before.
  - **Updates** (after v0.5.0): the launcher reads the GitHub releases at start (`version_history`, as the Version
    history tab does) and, when one is newer, shows the update notice; **Update now** opens that release's
    `OpenCatbox.apk` in the browser, and Android's installer puts it over the old one (`launcher/README.md`).

- **Graphics: OpenGL ES when Vulkan fails (2026-11-30).** `graphics.txt` in the app's folder holds `gl` or `vulkan`
  when one is chosen (`WGPU_BACKEND`); without it wgpu picks, Vulkan where the phone has it. Some phones' Vulkan
  drivers lose the device on the first frames (one did on the opening movie), so when the game panics with a lost
  device under Vulkan, it writes `gl` there and the next start uses OpenGL ES (`choose_graphics` in
  `shin/src/android.rs`). The shaders needed one fix for OpenGL ES (the picture's Y flip, `android-fixes.md` §2).

- **RecompLauncher (2026-12-04).** RecompLauncher's Android app (0.95 Beta 1) installs the APK and opens the app with
  the extras `RECOMPLAUNCHER` = `1` and `RL_SESSION` = `tcp:<port>:<key>`. `MainActivity.kt` puts them in the
  launcher's environment; the update notice is then off, as RecompLauncher updates the APK. On Play the launcher
  writes the session to `rl-session.txt`, which the game reads once and removes, and the game connects over TCP to
  127.0.0.1, sending the key first ([achievements.md](achievements.md)). Setup needs nothing more: RecompLauncher
  offers the player's copies in Android's file picker. Tested in BlueStacks against a stand-in for RecompLauncher's
  end of the channel; not yet tested with RecompLauncher's own Android app, whose catalog (open to everyone since
  2026-12-03) lists Open Catbox ([launcher.md](launcher.md), RecompLauncher).

**To run it** (with the emulator, or a phone with USB debugging on):

```powershell
.\android\build-apk.ps1 -Abi x86_64       # arm64-v8a for a phone; both by default
adb install -r android\build\OpenCatbox.apk
```

Then set up from the launcher, or for testing copy a data folder the PC launcher set up into the app's folder:

```powershell
adb shell mkdir -p /sdcard/Android/data/io.github.vvkamivv.opencatbox/files/data
adb push <data folder>\. /sdcard/Android/data/io.github.vvkamivv.opencatbox/files/data
adb shell chmod -R a+rwX /sdcard/Android/data/io.github.vvkamivv.opencatbox/files/data
adb pull /sdcard/Android/data/io.github.vvkamivv.opencatbox/files/logs/shin.log
```

Files `adb push` writes belong to the shell user, and the app cannot read them until `chmod` opens them; the
launcher's setup writes them as the app. The data folder needs about 11 GB: an emulator's default storage is too
small, so the test emulator used for steps 1 to 5 (`OpenCatbox_Test`, API 37 x86_64, deleted on 2026-11-30 to free
the space; make it again the same way) had a 32 GB data partition (`disk.dataPartition.size=32G` in its
`config.ini`). It ran without a window or sound (`emulator -avd OpenCatbox_Test -no-window -no-audio`), with
screenshots from `adb shell screencap`, so testing needed no one's screen. The build needs the Tauri CLI and Android Studio's JDK besides the SDK and NDK; the
first build downloads Gradle and its libraries.

## Testing

- **Builds:** CI can build the APK, but it cannot run it.
- **Emulator:** Android Studio's emulator, with the SDK (platforms 35 to 37, build-tools 36), NDK 28.2, the system
  images, the Rust Android targets and `cargo-ndk`. Run headless (above), it needs no screen.
- **A real phone:** touch, speed, movies and GPU drivers need one. One real arm64 phone has been checked
  (`android-fixes.md` §4); players with other phones can report through the issue forms.

## Risks

- **Storage:** the set-up data folder is about 11 GB (the test `data.rom` is 11,086,969,856 bytes). It must sit in
  the app's own folder, because the game reads it with normal file reads, which `content://` files do not allow.
  Android deletes that folder when the app is uninstalled, together with the saves unless they are exported first.
- **GPU drivers:** phone Vulkan drivers vary in quality. A failing one switches the game to OpenGL ES on its next
  start (Status, Graphics); other drivers may still need their own fixes.
- **Being ended in the background:** anything not saved before `suspended` is lost.
- **Distribution:** a Play Store listing is unlikely for a port that needs the player's own dump, so the APK is
  installed directly ("install unknown apps").

## Decisions (2026-11-08)

1. **Setup on the phone: the Open Catbox launcher.** The existing launcher UI, built with Tauri 2's Android support, with the
   game as a second screen (a native activity) of the same app. A small Kotlin part starts the game's activity; the
   launcher hands it the paths and the language in a file in the app's folder. Copying a PC-made data folder by
   hand stays a fallback for testing only.
2. **The oldest Android supported: Android 9 (API 28).** AAudio, the NDK media API and Vulkan 1.1 on most phones of
   that age are available; wgpu falls back to OpenGL ES where Vulkan is missing or broken.
3. **Phones, tablets and Chromebooks.** One APK for all; the layout must work from a phone in landscape up to a
   Chromebook window, which can also be resized.
4. **Package name: `io.github.vvkamivv.opencatbox`.** Fixed from the first release, with the signing key.

**Storage:** accepted as it is. The Android launcher warns before setup that the game data needs about 11 GB, and
that uninstalling the app deletes it together with the saves, so saves worth keeping should be exported first.

**Testing device:** a real arm64 phone for real-device tests; an emulator (and since step 6, BlueStacks Desktop) covers
the rest.
