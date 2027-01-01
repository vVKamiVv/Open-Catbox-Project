# Android port

How the port runs on Android phones, tablets and Chromebooks, how to build and test it, and what was done to get
there. Android shipped in v0.5.0 (2026-11-30). It needs Android 9 (API 28) or later, on `arm64-v8a` (phones,
tablets, most Chromebooks) or `x86_64` (emulators, some Chromebooks).

Related documents:

- [android-fixes.md](android-fixes.md): the fixes made after the first tests, and what is still untested.
- [launcher.md](launcher.md), section Android: what the launcher does differently on Android.
- [achievements.md](achievements.md): the RecompLauncher achievements channel.

## How the app is put together

One APK, package `io.github.vvkamivv.opencatbox`, holds both the launcher and the game as two activities:

| Activity | What it runs | Where |
|---|---|---|
| `MainActivity` (the app's icon opens it) | The launcher: Tauri's Android activity showing the launcher's page | `launcher/gen/android/app/src/main/java/io/github/vvkamivv/opencatbox/MainActivity.kt`; Rust in `launcher/src/lib.rs` (`run`) and `launcher/src/android.rs` |
| `GameActivity` | The game: Android's `NativeActivity` loading `libshin_android.so`, in its own process (`:game`), in landscape | `GameActivity.kt` next to `MainActivity.kt`; the library is the `shin-android` crate, which calls `shin::android::main` (`shin/src/android.rs`) |

When the player presses **Play**, the launcher writes the game's command line to `launch.txt` in the app's folder
(one argument a line, the same arguments as on PC) and starts `GameActivity`. The game reads `launch.txt`, so the
save, profile and mods chosen in the launcher apply as on PC. When the game ends, its process exits
(`std::process::exit` in `shin::android::main`), so the next Play starts a fresh process.

**The app's folder** is its external files folder, `/sdcard/Android/data/io.github.vvkamivv.opencatbox/files`
(the layout is documented at the top of `shin/src/android.rs`):

| Path | What it holds | Written by |
|---|---|---|
| `data/` | The game data, laid out as the PC launcher's data folder (`data.rom`, `languages/<lang>/...`) | Launcher setup, or `adb push` |
| `saves/` | `SAVEDATA` and `settings.json` | Game |
| `launch.txt` | The game's command line for this start | Launcher, on Play |
| `language.txt` | Only read when there is no `launch.txt`: `en`, `enx`, `ja` or `zh`; else the first installed language | You, when testing without the launcher |
| `log-filter.txt` | The log filter while the launcher's Debug logging is on; without it the game logs at `info` | Launcher, on Play |
| `graphics.txt` | `gl` or `vulkan`: the graphics backend to use (see Graphics under Status) | Game, or you |
| `rl-session.txt` | RecompLauncher's achievements channel for one start; the game reads it once and deletes it | Launcher, on Play |
| `exports/` | Gallery exports, before they are moved to the shared Pictures, Music and Movies folders | Game |
| `logs/shin.log` | This run's log, panics included; `shin.1.log` to `shin.4.log` are the four runs before | Game |

Android deletes this folder, saves included, when the app is uninstalled.

**Where the Android code is:**

| Path | What it does |
|---|---|
| `shin/src/android.rs` | The game's entry point, the graphics backend choice, the Keep screen on and Status bar settings (through `GameActivity.applySettings`), gallery exports through MediaStore |
| `shin/src/phone.rs` | Shared with iOS: the game's command line from the app's folder, and the log files |
| `shin-window/src/lib.rs` | Going to the background and back (`suspended`, `resumed`, `recreate_surface`), and laying the picture out inside the window's content area (`android_content_area`) |
| `shin-input/src/raw_input_state.rs`, `shin-input/src/android.rs` | Touch, the Back button, controller buttons and axes, controller names |
| `shin-audio/src/android_output.rs` | The sound output, opened again when the system's output changes (see Sound: a new output when the old one goes) |
| `shin-video/src/h264_decoder/media_codec.rs` | Movies, through Android's MediaCodec |
| `third_party/winit` | A patched copy of winit 0.30.9; `third_party/winit/PATCHED.md` lists the changes |
| `launcher/src/android.rs` | The launcher's home folder, files picked with Android's file picker, starting `GameActivity` |
| `launcher/gen/android` | The Gradle project (Tauri's template, with the changes listed under step 5) |
| `android/build-apk.ps1` | Builds and signs the APK |
| `.github/workflows/release-android.yml` | Builds the APK in CI |

## Building and running

### What you need

- The Android SDK with platform 37 (the project's `compileSdk`) and build-tools, and the NDK. The script uses the
  newest NDK and build-tools in the SDK folder. The project was last built locally with NDK 28.2 and build-tools 36;
  CI uses the runner's newest NDK.
- A JDK. CI uses Temurin 17. On Windows the script defaults to Android Studio's bundled JDK.
- The Rust targets: `rustup target add aarch64-linux-android x86_64-linux-android`.
- `cargo install cargo-ndk` and `cargo install tauri-cli`.
- PowerShell: Windows PowerShell on Windows, `pwsh` on Linux and macOS.
- On Linux and macOS, set `ANDROID_HOME` (the SDK folder) and `JAVA_HOME` yourself: the script's defaults for both
  are Windows paths. `ANDROID_NDK_HOME` is optional.

The first build downloads Gradle and its libraries.

### Build and install

```powershell
.\android\build-apk.ps1 -Abi x86_64       # arm64-v8a for a phone; both by default
adb install -r android\build\OpenCatbox.apk
```

`build-apk.ps1` builds `libshin_android.so` with cargo-ndk, builds the launcher and the Gradle project with
`cargo tauri android build`, and signs the result into `android/build/OpenCatbox.apk`. It builds with the `dist`
Cargo profile by default; `-Profile release` builds faster, without link-time optimisation.

**Signing.** A local build is signed with Android's debug key (`~/.android/debug.keystore`, created if missing).
Release and CI builds are signed with the project's release key, which is kept outside the repository (see step 6).
Android refuses to install an APK over an installed one signed with a different key. To put a local build on a device
that has a release installed, uninstall the release first. Uninstalling deletes the game data and the saves, so export
the save from the launcher first.

### Game data

Set the game up from the launcher, which asks for the NSPs and `prod.keys` through Android's file picker. Setup
needs about 11 GB free.

For testing, you can instead copy in a data folder that the PC launcher set up:

```powershell
adb shell mkdir -p /sdcard/Android/data/io.github.vvkamivv.opencatbox/files/data
adb push <data folder>\. /sdcard/Android/data/io.github.vvkamivv.opencatbox/files/data
adb shell chmod -R a+rwX /sdcard/Android/data/io.github.vvkamivv.opencatbox/files/data
```

Files that `adb push` writes belong to the shell user, so the app cannot read them until `chmod` opens them up.
Files that the launcher's setup writes belong to the app and need no `chmod`.

### Logs

```powershell
adb pull /sdcard/Android/data/io.github.vvkamivv.opencatbox/files/logs/shin.log
```

For more detail, turn on Debug logging in the launcher before pressing Play.

### Choosing the graphics backend

wgpu picks Vulkan where the device has it, else OpenGL ES. To force one, write `gl` or `vulkan` to `graphics.txt`
in the app's folder. The game writes `gl` there itself after the Vulkan driver loses the device (see Graphics under
Status). Delete the file to let wgpu choose again.

### The emulator

Android Studio's emulator runs the x86_64 build. The SDK needs the system images besides the packages above.

- The game data needs about 11 GB, more than an emulator's default storage. Give the virtual device a larger data
  partition: `disk.dataPartition.size=32G` in its `config.ini`.
- It can run without a window or sound: `emulator -avd <name> -no-window -no-audio`. Take screenshots with
  `adb shell screencap`.
- The checks recorded under Status used an API 37 x86_64 image.

### CI

`.github/workflows/release-android.yml` runs `android/build-apk.ps1` on Ubuntu:

- **A release is published,** or the workflow is started by hand with a tag: it builds, signs with the release key
  and uploads `OpenCatbox.apk` to that release.
- **A push to a branch named `android`:** it builds and signs the APK and keeps it as the run's artifact
  (`OpenCatbox-apk`), uploading nothing. The original `android` branch was merged into `master` for v0.5.0; push a
  branch of that name to get a test build.

Every run fails without the release key's secrets (`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`). This is
deliberate: an APK signed with another key could not update, or be updated by, the released app. Builds on forks
therefore fail at the signing step.

CI only builds. It cannot run the APK.

## Status

The work happened on the `android` branch in six steps, merged into `master` for v0.5.0. "The original plan" at the
end of this document is the plan as written before the work started.

### Step 1: the game in the emulator (done 2026-11-29)

The title screen and the start of Episode 1 draw in the emulator through Vulkan.

- **The game is a library.** `shin/src/lib.rs` holds the game, with `shin::run`; `shin/src/main.rs` is the PC
  program (`shin.exe`, as before). `shin-android` builds `libshin_android.so`, whose `android_main` calls
  `shin::android::main`. That function passes the game the folders from the app's folder, as the launcher's command
  line would on PC.
- **The library** is built with cargo-ndk for `arm64-v8a` and `x86_64`, minimum API 28, together with the NDK's
  `libc++_shared.so`, because cpal's Android sound output (the Oboe library) is C++.
- **A movie whose decoder cannot start** is now skipped with an error in the log, on every system, instead of
  stopping the game (`shin-video/src/video_player.rs`).

### Step 2: going to the background and back (done 2026-11-29)

Checked in the emulator: in the story, Home, then back to the app, then Back.

- **To the background** (winit's `suspended`, handled in `shin-window`): the game stops drawing, because Android
  destroys the window's surface. It writes the save as it does on closing (`App::suspended`), because Android may
  end a backgrounded app without warning. It silences the sound.
- **The surface:** `suspended` drops it while the window is still valid, as Android expects
  (`RenderResources::surface` is an `Option`). `resumed` makes a new one (`recreate_surface`). If that fails, the
  next frames try again and draw nothing meanwhile, instead of stopping the game.
- **Back in the app** (`resumed`): the time spent in the background does not count as game time, so the story waits
  where it was. Returning while the game is still starting no longer panics: start-up continues with the same
  window.
- **Sound** is muted, not paused (`AudioManager::set_muted` sets the main track's volume). kira 0.9 cannot pause its
  output, so music and voices keep running silently. The Advanced tab's "Sound in the background" setting keeps the
  sound on instead.
- **The Back button** is always cancel (`bindings::lower`). It is not in the rebindable table, so it cannot be
  unbound. winit reports it only by meaning (`NamedKey::BrowserBack`), with no physical key; `shin-input` records
  it as `KeyCode::BrowserBack`. winit marks the event handled, so Android does not close the app.

### Step 3: touch and controllers (done 2026-11-30)

Checked in the emulator: tapping menus, tapping through the text, dragging a Config slider, and controller buttons
sent with `adb shell input keyevent KEYCODE_BUTTON_*`. The code is in `shin-input/src/raw_input_state.rs`.

- **Touch** drives the pointer. The first finger down acts as the left mouse button, and the gesture recognizer the
  mouse already uses (tap, long press, drag, flick: `shin/src/ui/gesture.rs`) handles the rest. A second finger
  cancels the touch and, with the first, makes a pinch (`Pointer::pinch`, read by the Picture Box and Character Box
  viewers). Further fingers are ignored.
- **Touch is its own input device** (`InputDevice::Touch`, the device at start-up on Android). While touch is the
  last input, button prompts are hidden and each screen's key help becomes touch buttons around the picture
  (`shin/src/ui/touch_bar.rs`; see [android-fixes.md](android-fixes.md) §2). Pressing a key or a controller button
  brings the prompts back.
- **Controllers:** the desktop's controller library (SDL3) is not built for Android. winit delivers controller
  buttons (`KEYCODE_BUTTON_A` and the rest) as keys carrying only Android's key code; these are mapped to button
  positions (`PadButton`), so the "Confirm button" setting applies as on PC. Sticks, triggers and the hat came in
  step 5. A D-pad that sends key events arrives as the arrow keys, which a keyboard also sends, so on Android the
  arrow keys leave the prompts as they are.
- **A fix for every system:** clipped drawing (the menus' scroll areas and frames) used window pixels, while the
  picture sits in a centred 16:9 viewport. On a window wider than 16:9 the clip stayed at the left edge, cutting off
  the right side of the picture. `RenderPass::set_scissor` (`shin-render`) now moves and scales the clip with the
  viewport.

### Step 4: movies (done 2026-11-30)

`shin-video/src/h264_decoder/media_codec.rs` decodes through MediaCodec with the `ndk` crate (`media`, API 28).

- Annex B samples (from `Mp4BitstreamConverter`, as for GStreamer) go in with their presentation time in
  microseconds; each decoded picture's start time and duration are looked up again by that time.
- The decoder is asked for NV12, but the output format decides: `COLOR_FormatYUV420Planar` (19) is interleaved into
  NV12; any other format is read as semi-planar, using the format's `stride`, `slice-height` and crop.
- A device without an H.264 decoder skips the movies. There is no ffmpeg to fall back to.

Checks:

- **In the emulator** (decoder `c2.goldfish.h264.decoder`): the whole opening movie, 3561 pictures, with every
  sample giving one picture, none out of display order (the decoder logs both counts at the end of a movie), and
  the right colours. The planar path was checked once by asking for format 19 in a one-off build.
- **On a real arm64 phone:** its hardware decoder keeps up, so decoding stays on the game's thread
  ([android-fixes.md](android-fixes.md) §4). Other devices' decoders, with their own output formats and alignments,
  are untested.
- **The decoder unit test** (`this_systems_decoder_decodes_a_movie` in `shin-video/src/h264_decoder/mod.rs`) fails
  on the API 37 emulator when run as a plain program: Codec2's buffer pool refuses the input ("registerSender
  returned error 4", then "bad input"). An app targeting API 37 fails the same way and one targeting API 35 does
  not, which is why the app targets API 35 (step 5). A plain program appears to count as targeting the newest API.
  The in-game check above stands in for the test, and CI cannot run it either.

### Step 5: the launcher on the phone (done 2026-11-30)

One app: the launcher (Tauri) is the main screen, and the game a second activity.

- **The Android project** is Tauri's (`cargo tauri android init`, in `launcher/gen/android`), with these changes:
  - `GameActivity.kt` and its entry in `AndroidManifest.xml`.
  - `MainActivity` uses `singleTop`. Tauri's default, `singleTask`, brought the launcher to the top of the task when
    the app's icon was tapped, closing a game left in the background.
  - Minimum API 28, in `app/build.gradle.kts` and `launcher/tauri.conf.json`.
  - The app's icons, drawn by `launcher/make-icons.py` on the dark maroon `#24181A`.
  - In `app/build.gradle.kts`: no `keepDebugSymbols` (Tauri's template kept the native libraries' debug symbols in
    release APKs too, about 300 MB more), and `targetSdk = 35`, because with API 37 MediaCodec refuses the game's
    movie input (step 4).
  - `app/proguard-rules.pro` keeps `GameActivity.applySettings` and `FileProvider.getUriForFile`, which only Rust
    calls, so the release build's code shrinker (R8) does not remove them.
- **The launcher is a library** (`launcher/src/lib.rs`, `run`), as Tauri's Android entry needs; `main.rs` is the PC
  program. On Android its home is the app's folder, laid out as a portable home (`data/`, `saves/`), which is what
  the game reads (`launcher/src/android.rs`, calling Java through the `jni` crate).
- **Picked files:** Android's file picker returns `content://` links, not paths. `content_path`
  (`launcher/src/android.rs`) opens one through Android's ContentResolver and returns a path with the file's name (a
  link in the app's cache to `/proc/self/fd/<n>`), so mod ids and file sizes work as on PC. Opening that path again
  is refused, because the file belongs to the storage service, so the launcher reads and writes through the
  picker's file descriptor instead (`open_picked`, `create_picked` in `launcher/src/lib.rs`). This covers setup's
  NSPs and keys, a mod's `.zip`, and importing or exporting a save.
- **Mod archives made on Windows:** PowerShell's `Compress-Archive` stores folder paths with `\`, which Android
  (like Linux and macOS) treats as part of a file name, so `title\logo.png` unpacked as one file. `mods::unzip` now
  treats `\` as a folder separator, and rejects paths that would leave the mod's folder.
- **The launcher's page on a phone** hides what has no meaning there (showing, moving or picking folders;
  fullscreen), keeps clear of the system bars, and scrolls its tabs sideways in portrait. Before setup it warns
  that the data takes about 11 GB and that uninstalling deletes it with the saves.
- **The game's process** (`:game`) exits when the game ends. Android would otherwise keep the process cached, and a
  second Play in it cannot set up the log or winit's event loop again. When Android destroys the game's activity
  (the player opened the launcher from its icon while the game ran), the patched winit ends the event loop, so the
  game ends the same way.
- **Controllers, completed:** winit is patched (`third_party/winit`, used through `[patch.crates-io]` in the
  workspace `Cargo.toml`). A motion event from a joystick-class source now goes out as one `DeviceEvent::Motion` per
  axis, numbered as Android numbers them, instead of as a touch. `shin-input` reads the sticks (`X`/`Y`, `Z`/`RZ`),
  the triggers (`LTRIGGER`/`RTRIGGER` or `BRAKE`/`GAS`, whichever the pad reports) and a D-pad reported as hat axes
  (`HAT_X`/`HAT_Y`). The patch also passes on Android's device id, so `shin-input/src/android.rs` can ask Android's
  `InputDevice` for the pad's name, vendor and product once per device, and the prompts follow the pad's maker
  (`GamepadFamily::detect`, as on desktop).

Checks: in the emulator, the launcher found the data and saves, Play started the game with the opening movie and
the system bars hidden, a mod `.zip` was added through the picker, and injected joystick motion moved the title menu.
In BlueStacks Desktop (Android 16): setup from an NSP and `prod.keys` picked on the device, language downloads,
exporting a save to Downloads and importing it back, and the fixes in [android-fixes.md](android-fixes.md).
BlueStacks Desktop does not pass a PC controller to Android as a controller, so it cannot test controllers.

### Step 6: packages, updates and CI (done 2026-11-30)

CI built, signed and attached the first `OpenCatbox.apk` to v0.5.0. How CI builds is under Building and running.

- **Signing:** `build-apk.ps1` signs with the release key when `ANDROID_KEYSTORE` (the keystore file) and
  `ANDROID_KEYSTORE_PASSWORD` are set (key alias `opencatbox`, or `ANDROID_KEY_ALIAS`), else with the debug key. The
  release key is kept outside the repository and in the two GitHub secrets. If it were lost, installed copies could
  never be updated again, so it needs a backup. A genuine APK shows the certificate SHA-256
  `7c6c493b1b274113f9939574e4bdc70e9e0fb77ed6951fd07a8ea43a91940413` in
  `apksigner verify --print-certs OpenCatbox.apk`.
- **Versions:** `build-apk.ps1` passes the launcher's version (`launcher/Cargo.toml`) to Tauri, which sets the APK's
  `versionCode` to major × 1000000 + minor × 1000 + patch, so each release installs over the one before.
- **Updates:** Android has no launcher updater. The launcher reads the GitHub releases at start (`version_history`,
  as the Version history tab does), and when one is newer it shows the update notice. **Update now** opens that
  release's `OpenCatbox.apk` in the browser, and Android's installer puts it over the old one
  (`launcher/README.md`). Players who want automatic updates can use an app such as Obtainium, which watches GitHub
  releases.
- **The website's Downloads page** has an Android panel: installing, the 11 GB, that uninstalling deletes the saves,
  and updating.

### Graphics: OpenGL ES when Vulkan fails (2026-11-30)

Some devices' Vulkan drivers lose the device on the first frames (one did on the opening movie). When Vulkan loses the
device, `watch_device_lost` (`set_device_lost_callback` in `shin/src/android.rs`, called from `App::init`) writes `gl`
to `graphics.txt` so the next start uses OpenGL ES (`choose_graphics` passes the file's value to wgpu as
`WGPU_BACKEND`, and keeps a panic hook as a backup for failures during `init_wgpu`). In the launcher,
**Settings → Troubleshooting → Graphics** reads and writes `graphics.txt` on Android (Automatic, OpenGL ES or Vulkan).
The shaders needed one fix for OpenGL ES, the picture's Y flip ([android-fixes.md](android-fixes.md) §2).

### RecompLauncher (2026-12-04)

RecompLauncher's Android app installs the APK and opens it with the intent extras `RECOMPLAUNCHER` = `1` and
`RL_SESSION` = `tcp:<port>:<key>`. `MainActivity.kt` puts both into the launcher's environment, and the launcher then
turns its update notice off, because RecompLauncher updates the APK. On Play the launcher writes the session to
`rl-session.txt`; the game reads it once, deletes it, and connects over TCP to 127.0.0.1, sending the key first
([achievements.md](achievements.md)). Setup needs nothing extra: RecompLauncher offers the player's files in
Android's file picker.

Tested in BlueStacks against a stand-in for RecompLauncher's end of the channel. Not yet tested with RecompLauncher's
own Android app ([launcher.md](launcher.md), section RecompLauncher).

### Sound: a new output when the old one goes (2027-01-01)

Connecting or disconnecting Bluetooth headphones while the game ran closed the game, and so did casting the screen
to a computer with a tool that takes the sound. The log showed `Stream error producer is full: DeviceNotAvailable`, then
`panic in a function that cannot unwind`. cpal's Oboe stream reports a lost output twice, before and after it
closes, and kira 0.9's cpal backend keeps room for one error and `expect`s room for the next, in Oboe's callback,
where a panic aborts the process. Its restart would not have worked either: it expects the mixer back as soon as the
stream is dropped (`Could not retrieve the renderer after dropping a stream`).

The game's output on Android is now shin-audio's own (`shin-audio/src/android_output.rs`), built like
`ios_output.rs`. On an error it drops the stream, gives the system 300 ms to settle on its new output and opens a
stream there. If none opens, or it opens but does not start, it tries again every 300 ms for about 6 seconds, then
every 5 seconds for as long as the game runs: a call or a cast can hold the output for longer. Streams are numbered, so
a dropped stream's late error does not close the next one. The mixer stays with the output rather than with a stream
(an `Arc<Mutex<Renderer>>` that the callback only `try_lock`s, playing silence when it cannot), so a lost stream's late
callback cannot take it away. It changes the mixer's sample rate when the new output's differs.

While no stream plays, the output's thread runs the mixer in real time and throws the samples away
(`shin-audio/src/silent.rs`, which the silent output of the other systems uses too). Without that the story would wait
forever on a voice or a sound effect, a movie with sound would stand still, and the game would close once 128 sounds had
been started, because kira frees the finished ones only as it mixes. A game started without an output runs the same
way until one opens; Android never falls back to kira's cpal backend.

Checked on a Xiaomi Pad 6 Pro (Adreno 730, Android 15): connecting and disconnecting Bluetooth headphones during the
story no longer closes the game; the sound comes back after a second or two. A screen cast, an output gone for more
than 6 seconds and a start without one have not been tried on a device. The tests (`cargo test -p shin-audio`, on any
computer, with a made-up output) cover a lost output, the later tries, the start without one, the silent run and the
numbered streams.

## Testing

- **CI** builds the APK but cannot run it.
- **The emulator** (Building and running, above) needs no screen when run headless.
- **A real device** is needed for touch, speed, movies and GPU drivers. One real arm64 phone has been checked
  ([android-fixes.md](android-fixes.md) §4). Players with other devices can report through the issue forms.

## Risks

- **Storage:** the set-up data folder is about 11 GB (the `data.rom` tested is 11,086,969,856 bytes). It must sit in
  the app's own folder, because the game reads it with normal file reads, which `content://` files do not allow.
  Android deletes that folder when the app is uninstalled, saves included unless they were exported first.
- **GPU drivers:** phone Vulkan drivers vary in quality. A failing one switches the game to OpenGL ES on its next
  start (Status, Graphics); other drivers may need their own fixes.
- **Being ended in the background:** anything not saved in `suspended` is lost.
- **Distribution:** a Play Store listing is unlikely for a port that needs the player's own dump, so the APK is
  installed directly ("install unknown apps").

## Decisions (2026-11-08)

1. **Setup on the device: the Open Catbox launcher.** The existing launcher UI, built with Tauri 2's Android support,
   with the game as a second activity of the same app. A small Kotlin part starts the game's activity; the launcher
   passes it the paths and the language in a file in the app's folder. Copying a PC-made data folder by hand is for
   testing only.
2. **The oldest Android supported: Android 9 (API 28).** It has AAudio, the NDK media API, and Vulkan 1.1 on most
   phones of that age; wgpu falls back to OpenGL ES where Vulkan is missing or broken.
3. **Phones, tablets and Chromebooks, from one APK.** The layout must work from a phone in landscape up to a
   resizable Chromebook window.
4. **Package name: `io.github.vvkamivv.opencatbox`.** Fixed from the first release, like the signing key.

**Storage:** accepted as it is. The launcher warns before setup that the game data needs about 11 GB and that
uninstalling the app deletes it together with the saves, so saves worth keeping should be exported first.

**Testing:** a real arm64 phone for real-device tests; the emulator and, from step 6 on, BlueStacks Desktop for the
rest.

## The original plan (2026-11-08)

This is the plan as written before the work started, kept for its reasoning. File and line references are as of
v0.3.1 and no longer match the code; Status above says what was actually done.

### Where it stood

**Groundwork from upstream shin:**

- **Window:** winit is built with `android-native-activity` (`shin-window/Cargo.toml:37`). `run_window` already
  takes the `AndroidApp` and hands it to the event loop (`shin-window/src/lib.rs:1055-1064`), and the desktop-only
  window attributes are skipped there (`lib.rs:203`).
- **Rendering:** wgpu uses Vulkan, or OpenGL ES where a device has no usable Vulkan.
- **Returning to the app** once it is running is handled: `resumed` re-creates the surface (`surface_reinit`,
  `shin-render/src/init.rs:242`, called from `lib.rs:661`).
- **Audio:** kira plays through cpal 0.15, which has an Android output (AAudio, or OpenSL ES on older devices).
- **File reads:** positional reads use the `unix` implementation
  (`shin-primitives/src/stateless_reader/sys/mod.rs`), which covers Android.
- **Touch:** the Switch game was made for a touch screen, and the port already reproduces its gestures (tap, long
  press, drag, flick: `shin/src/ui/gesture.rs`). Only the mouse fed them; winit's touch events were not read
  (`shin-input/src/raw_input_state.rs:294`).

**Missing in the game:**

- **No Android entry point.** Android loads a native library (`cdylib`) and calls `android_main`; shin was a normal
  program with a `main`.
- **Going to the background.** There was no `suspended` handler (`lib.rs:618` has only `resumed`). On Android the
  window's surface is destroyed when the player switches apps, and drawing to it then crashes. Switching away while
  the game was still starting reached `todo!()` (`lib.rs:644` and `649`).
- **Folders.** `dirs_next` has no answer on Android, and the game asked it for the save (`shin/src/savedata.rs:52`),
  the game data (`shin/src/asset/system/locate.rs:110`) and gallery exports (`shin/src/export.rs:232,256`,
  `shin/src/character_box.rs:330`). These had to come from the app's own storage
  (`AndroidApp::internal_data_path` / `external_data_path`).
- **Movies.** On Android, `shin-video/src/h264_decoder/mod.rs` fell into the last branch, which starts an ffmpeg
  program; that cannot work there.
- **Controllers.** gilrs 0.11, the desktop's controller library at the time (since replaced by SDL3), had no Android
  backend. Android reports controller buttons and sticks to the app as key and motion events.
- **PC-only settings.** Window mode, window size, V-Sync, F11, and the keyboard bindings and their prompts have no
  meaning on a phone. The PC tab of the config menu needed a reduced version (done in
  [android-fixes.md](android-fixes.md) §1: the Advanced tab).

**The launcher did not fit Android as it was.** It is a desktop program that starts `shin` as a separate process
(`launcher/src/main.rs`, `launch`), installs and updates itself, and reads the player's NSPs and `prod.keys` from
paths. An Android app cannot start another program, and files the player picks come as `content://` links rather
than paths. The plain-Rust parts could be reused as they were: the dump reader (`launcher/src/nx/`), setup, language
downloads and the save manager.

### Movies

A fourth decoder, next to Media Foundation, GStreamer and VideoToolbox, using Android's own MediaCodec through the
NDK, from Rust, with the `ndk` crate's `media_codec`:

- H.264 samples from the MP4 track go in, as with VideoToolbox.
- Decoded pictures come out in presentation order.
- The output format varies by device: NV12 (which `nv12.rs` already converts) or planar YUV 4:2:0. Both must be
  handled.

The risk is device-specific behaviour, so it needs testing on more than the emulator.

### The order of work

1. **The game builds and runs in the emulator.** A small `cdylib` with `android_main` that starts shin with the
   folders above; built with `cargo-ndk` into an APK for `arm64-v8a` and `x86_64`; the game data copied in by hand
   (`adb push`); locked to landscape, full screen with the system bars hidden.
2. **Background and return.** A `suspended` handler that drops the surface, pauses the sound and the game's time,
   and writes the save; the two `todo!()`s replaced with waiting for the surface; the system Back button as the
   game's cancel.
3. **Touch and controllers.** winit's touch events fed into the mouse's gesture recognizer; Android's controller key
   and motion events mapped to shin-input's actions; button prompts following the last input, as on PC.
4. **Movies.** The MediaCodec decoder, tested as on Linux and macOS by decoding a B-frame movie and checking the
   frame count and order.
5. **The launcher on the device.** Tauri's Android project for the launcher, with the game's native library in the
   same APK; setup reading the NSPs and `prod.keys` the player picks through Android's file picker; Windows-only
   parts (installing itself, the updater) left out. The same step completes controller input: the right stick, the
   analog triggers, a D-pad reported as hat axes, and the pad's name, read from Android's motion events before winit
   marks them handled.
6. **Packages, updates and CI.** The APK signed with a project key kept in GitHub secrets; a CI job on Ubuntu that
   builds it and uploads it to the release; updates as a newer APK from the release page, which the launcher offers
   at start.
