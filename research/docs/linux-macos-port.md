# Linux and macOS port

How the port runs on Linux and macOS, how to build and test it there, and what was done to get there. Linux and
macOS shipped in v0.3.0 (2026-11-07). The Linux packages are for x86_64; the macOS app is universal (Apple Silicon
and Intel).

Related documents:

- The repository's `README.md`: installing a release, and the first start of the unsigned macOS app.
- [launcher.md](launcher.md), section Linux and macOS: the launcher's home folder, packages, updates and WebKitGTK
  setting on these systems.
- `launcher/README.md`, Running from source: running the launcher from a source build.
- Android has its own document: [android-port.md](android-port.md).

## Building and running from source

### What you need

- **Rust:** `rustup`. The toolchain version is pinned in `rust-toolchain.toml` and installed on first build.
- **CMake:** the game builds SDL3 (its controller library) from source.
- **Linux (Debian and Ubuntu package names, as CI installs them in `.github/workflows/unix.yml`):**
  - For the game: `cmake libasound2-dev libudev-dev libxkbcommon-dev libgstreamer1.0-dev
    libgstreamer-plugins-base1.0-dev`. GStreamer is always built in on Linux.
  - For movies at run time: `gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-libav` (the H.264
    decoder is in `gstreamer1.0-libav`; on Fedora, in `gstreamer1-plugin-openh264`).
  - For the launcher (Tauri's WebKitGTK window): `libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev
    librsvg2-dev`.
  - On GitHub's Ubuntu 22.04 runner, CI first removes `libunwind-14-dev`, which conflicts with the `libunwind-dev`
    that GStreamer's development package needs. Do the same if apt reports that conflict.
- **macOS:** Xcode's command line tools and CMake. VideoToolbox, the movie decoder, is part of macOS.
- **ffmpeg** is only needed to make the test movie (Tests, below), and as a movie decoder when the system's own
  decoder cannot start.

### Build and run

```bash
cargo build --release -p shin              # the game: target/release/shin
cargo run -p open-catbox-launcher          # the launcher (debug build)
```

A debug launcher only starts `target/release/shin`, because a debug build of `shin` overflows its stack at startup
(`find_shin` in `launcher/src/lib.rs`). The launcher's front end is embedded at compile time, so rebuild after
editing `launcher/ui/`. More options, including `cargo tauri dev`, are in `launcher/README.md`.

To run the game without the launcher, point it at a folder holding `data.rom` (and a translation's `patch.rom`): put
the folder next to `shin` as `assets`, set `SHIN_ASSETS` to its path, or pass `--assets-dir`. `shin --help` lists
the other options.

A launcher built from source keeps its home in the user's data folder (`~/.local/share/OpenCatbox`, or
`~/Library/Application Support/OpenCatbox` on macOS) and the game's saves under `shin` next to it
([launcher.md](launcher.md), Linux and macOS).

### Tests

```bash
cargo test --release -p shin -p shin-core -p shin-video -p open-catbox-launcher
```

The movie decoder test decodes a 2-second, 60-picture H.264 movie with B-frames through the system's own decoder
(GStreamer on Linux, VideoToolbox on macOS) and checks the frame count and order:

```bash
ffmpeg -loglevel error -f lavfi -i testsrc=size=640x360:rate=30 -t 2 -c:v libx264 -profile:v high \
  -pix_fmt yuv420p test.mp4
SHIN_TEST_MOVIE="$PWD/test.mp4" SHIN_TEST_MOVIE_FRAMES=60 \
  cargo test --release -p shin-video --lib this_systems -- --ignored --nocapture
```

### CI and packages

- **`.github/workflows/unix.yml`** runs on every push to `master` and every pull request, on `ubuntu-22.04` and
  `macos-latest` (Apple Silicon): it builds the game and the launcher, runs the tests and the movie decoder test.
- **`.github/workflows/release-unix.yml`** runs when a release is published, or by hand for a tag. It builds the
  AppImage, `.deb` and `.rpm` on Ubuntu 22.04 and the `.dmg` (with the updater's `.app.tar.gz`) on macOS, signs the
  update files with the updater key (secrets `TAURI_SIGNING_PRIVATE_KEY` and
  `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`), uploads them to the release, and adds their entries to the release's
  `latest.json`. It also uploads the modding tool (`sdu-extractor-linux-x86_64.tar.gz`,
  `sdu-extractor-macos-universal.tar.gz`) and RecompLauncher's downloads
  (`OpenCatbox-<version>-linux-x86_64.tar.gz`, `OpenCatbox-<version>-linux-x86_64.AppImage`,
  `OpenCatbox-<version>-macos-arm64.zip`). Started by hand with `dry_run`, it builds everything for any branch or
  tag and keeps the files as the run's artifacts, uploading nothing.

The packages bundle `shin` next to the launcher through Tauri's `externalBin`, configured in
`launcher/bundle.linux.json` and `launcher/bundle.macos.json`.

## Where the platform code is

| Path | What it does |
|---|---|
| `shin-video/src/h264_decoder/linux.rs` | Linux movies: GStreamer when it has an H.264 decoder, else ffmpeg on the PATH, else the movies are skipped |
| `shin-video/src/h264_decoder/video_toolbox.rs` | macOS movies: VideoToolbox, else ffmpeg on the PATH, else skipped |
| `shin-input/src/sdl.rs` | Controllers, through SDL3 |
| `shin/src/bindings.rs` | macOS shortcuts: Cmd+Q quits, Cmd+Ctrl+F toggles fullscreen |
| `shin/src/port_settings.rs` | Exclusive fullscreen becomes borderless off Windows |
| `launcher/src/install/other.rs` | Linux and macOS: no installer, the package installs the app (`install/windows.rs` is the Windows installer) |
| `launcher/src/home.rs` | The launcher's home folder (`user_data_dir`) |

## Status (2026-11-07)

Shipped in v0.3.0 (2026-11-07). Done, in the order of the plan:

1. **The game on Linux:** builds and passes every test on Ubuntu (22.04 in CI, 24.04 in WSL). Checked in WSL: it
   decodes one of the game's movies (`no81`) and the B-frame test movie in display order, draws Episode 1's lines
   within a small pixel difference of the Windows build's screenshots (software rendering), and exits cleanly. Fixed on the way:
   - A crash at every exit on Wayland: the surface outlived the display connection.
   - No sound device stopped the game; it now plays silently.
   - GStreamer 1.20 reported the end of a movie as an error.
   - Exclusive fullscreen is shown as borderless off Windows, and loose asset folders (a translation's `patch/`
     folder, `exefs`) match file names without regard to case.
2. **The game on macOS:** the VideoToolbox decoder, which puts pictures in display order; Cmd+Q and Cmd+Ctrl+F.
   Built and tested by CI on GitHub's Apple Silicon runner, which decodes the B-frame test movie.
3. **The launcher everywhere:** builds and passes its tests on Linux and macOS. The installer is Windows only
   (`install/windows.rs`), the home is the user's data folder, and updates go through Tauri's updater plugin. On
   Linux the launcher sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` unless it is already set, because WebKitGTK's DMA-BUF
   renderer leaves the window blank on NVIDIA drivers, virtual machines and WSL. Checked in WSL: the `.deb`
   installs with apt (dependencies resolved), and the installed launcher finds the game data and lists the music.
4. **Packages and updates:** `release-unix.yml` (CI and packages, above). The RecompLauncher downloads were added in
   v1.1.0.
5. **macOS signing:** none, by decision. The README and the website explain how to open the app the first time.

Left:

- **Playing it through on real machines.** WSL renders in software, and WebKit gets no clicks through WSLg; under Xvfb
  with `WAYLAND_DISPLAY` unset the launcher can be clicked. macOS has only been built and tested in CI. v1.2.6
  stopped at Play on a CachyOS PC, which v1.2.7 fixes. The project itself has not yet played it through on a real Linux
  PC or Mac.

## Risks

- **Controllers on Linux:** SDL reads `/dev/input` (and `/dev/hidraw` for its own PlayStation and Switch drivers).
  On some distributions that needs the player in the `input` group or a udev rule; Steam's udev rules cover most
  pads.
- **Wayland:** window placement and exclusive fullscreen are not available. Borderless fullscreen works.
- **GPU drivers:** old Linux machines with only OpenGL fall back to wgpu's GL backend, which is the least tested
  path.
- **Testing:** CI builds and runs the unit tests on both systems, but playing the game through needs real Linux and
  macOS machines.

## Decisions (2026-11-07)

1. **Movies:** each system's own decoder: GStreamer on Linux (falling back to ffmpeg when no H.264 plugin is
   installed, as Windows falls back from Media Foundation), VideoToolbox on macOS. Using the system's decoder keeps
   the project out of H.264 patent licensing, because Windows, macOS and the Linux distribution carry it; bundling
   an ffmpeg or openh264 build would not.
2. **macOS ships unsigned,** with instructions for opening it (System Settings → Privacy & Security → Open Anyway).
   Signing and notarizing would need an Apple Developer ID (99 USD a year).
3. **Linux packages:** AppImage, `.deb` and `.rpm`.

## The original plan (2026-11-07)

This is the plan as written before the work started, kept for its reasoning. File and line references are as of
v0.2.7 and no longer match the code; Status above says what was actually done.

### Where it stood

**The game (`shin`) was mostly portable already.** Upstream shin was written with Linux and macOS in mind:

- Rendering is wgpu (`shin-render/src/init.rs:159`, all backends): Vulkan or OpenGL on Linux, Metal on macOS.
- Audio is kira over cpal (ALSA on Linux, which reaches PulseAudio and PipeWire; CoreAudio on macOS). Controllers
  are SDL3, built from source with the game (CMake needed; on Linux `libudev-dev` for hot-plugging). Windowing is
  winit, sized in logical pixels with the scale factor passed through (`shin-window/src/lib.rs`).
- Files: positional reads have a Unix implementation (`shin-primitives/src/stateless_reader/sys/unix.rs`); data,
  saves and exports use `dirs_next` (`~/.local/share/shin`, `~/Library/Application Support/shin`).
- The Pages workflow already type-checked every `shin-*` crate on Ubuntu (`cargo doc`), so the code compiled there.
  Nothing had been run there yet.

**The launcher did not build off Windows.**

- `windows-registry` was an unconditional dependency, but the crate is Windows-only. `install.rs` was all Windows:
  the self-installer, `.lnk` shortcuts through PowerShell, the Installed apps entry, `%LOCALAPPDATA%\Programs`,
  deleting itself after exit.
- `find_shin()` looked for `shin.exe` (`main.rs:110`). The updater downloaded and ran `OpenCatbox-Setup.exe`
  (`main.rs:464`).
- `home.rs` read `%APPDATA%`. The UI built a `\Open Catbox` path and talked about the Start menu.
- The Switch dump reader (`src/nx/`), setup, translations, music and version history were plain Rust and portable.

### Movies

The game's movies are H.264. The decoder is chosen in `shin-video/src/h264_decoder/mod.rs`:

| | Then | Plan |
|---|---|---|
| Windows | Media Foundation (built into Windows), ffmpeg as a fallback | unchanged |
| Linux | `ffmpeg` on the PATH, or a build with the `gstreamer` feature | GStreamer: most desktops have it; H.264 needs gst-libav or openh264 (Fedora) |
| macOS | `ffmpeg` on the PATH | a new VideoToolbox backend (built into macOS), shaped like `media_foundation.rs` |

Telling players to install ffmpeg works, but it is a poor first experience.

### The order of work

1. **The game on Linux.** A CI job that builds and tests `shin` on Ubuntu (`libasound2-dev libudev-dev`, plus the
   GStreamer development packages). Borderless fullscreen by default off Windows, because exclusive fullscreen, then
   the default (`port_settings.rs:191`), does not exist on Wayland and misbehaves on macOS. Case-sensitive file
   systems: lookups inside `data.rom` already match exactly, but loose files (a translation's `patch/` folder,
   `exefs`) are read from disk, where `Data` and `data` differ, so names are lower-cased on lookup as `chars.rs:542`
   already did. Then play Episode 1 through on a Linux machine: text, voices, a movie, a save and a load, a
   controller.
2. **The game on macOS.** The VideoToolbox movie decoder. macOS keys: Cmd+Q quits, Cmd+Ctrl+F toggles fullscreen
   (Macs have no F11 key and often no Insert); the bindings already use physical keys (`bindings.rs`), so keyboard
   layouts are fine. Check Retina scaling, and that the capture tools assume 100 % scale. Build for both Apple
   Silicon and Intel (`universal-apple-darwin`, `lipo` for shin).
3. **The launcher everywhere.** `windows-registry` and `install.rs` behind `cfg(windows)`; no installer screen on
   Linux and macOS, where the package installs the app. `find_shin()` finds `shin` next to the launcher in the
   AppImage, or `Contents/MacOS/shin` in the app bundle (Tauri's `bundle.externalBin`). The home is the per-user
   folder (`dirs_next`, as shin's), because the portable home beside the program cannot work inside an AppImage
   (read-only) or a signed `.app` (writing into it breaks the signature). No "Start menu" or "Windows user" wording
   off Windows; paths built with the platform's separator.
4. **Packages and updates.** Linux: an AppImage (runs on most distributions and updates itself through the Tauri
   updater), a `.deb` and a `.desktop` file for the menu, built on the oldest supported Ubuntu so the AppImage runs
   on older systems. macOS: a `.dmg` holding the `.app`; the updater replaces the app from a `.app.tar.gz`.
   `latest.json` gains `linux-x86_64`, `darwin-aarch64` and `darwin-x86_64` next to `windows-x86_64`
   (`make-latest-json.ps1` wrote only Windows). Off Windows the launcher uses the updater plugin's own install, not
   the Setup handoff. CI: a GitHub Actions matrix (`ubuntu-22.04`, `macos-14`) building with `cargo tauri build`;
   the update signing key becomes a repository secret; the scan for user names and paths in the binaries gets a
   bash version.
5. **macOS signing (a decision for the maintainer).** macOS blocks apps that are not signed and notarized. Since
   macOS 15, players can open such an app only from System Settings → Privacy & Security, and many will not find
   it. Signing needs an Apple Developer ID (99 USD a year); Tauri then signs and notarizes in CI from secrets.
   Without it, the macOS release ships with instructions for opening it anyway. Linux needs nothing like this.
