# Open Catbox launcher

The launcher is the program players open first, on Windows, Linux, macOS, Android and iOS. It sets the game up from
the player's own Switch dump, downloads fan translations, manages saves and mods, and starts the game
(`shin`). It is built with [Tauri 2](https://tauri.app): a Rust back end in `src/` and a plain HTML/CSS/JS front end
in `ui/` (no npm, no bundler). Setup is native Rust and starts no external tools.

This file covers building, testing and releasing the launcher. How it works (setup, data layout, starting the game,
installing and updating, RecompLauncher) is in [`research/docs/launcher.md`](../research/docs/launcher.md).

## Repository map

```
launcher/
  src/lib.rs       the Tauri commands the page calls (state, settings, setup, downloads, starting the game, moving
                   the data folder, saves, mods, music, installing, uninstalling, updating, version history), and
                   `run`, the entry point (Tauri's mobile entry on Android)
  src/main.rs      the PC program: calls `run`
  src/home.rs      where things live (the home), the one-time move from %APPDATA%, checked copy and move, using an
                   existing game folder, deleting the player's data on uninstall
  src/setup.rs     first-run setup: extracts and hash-checks data.rom, main and patch.rom from an NSP, XCI or .nup
  src/nx/          Switch dump reader
    mod.rs           Storage trait, file regions, format detection, PFS0 (NSP, ExeFS) and HFS0 (XCI) listing,
                     streaming copy with SHA-256
    nup.rs           .nup packages: table of contents, file lookup, raw and zstd files
    keys.rs          prod.keys, title.keys, tickets
    nca.rs           NCA header (AES-XTS), section key derivation, AES-CTR sections
    romfs.rs         IVFC level lookup, RomFS file table
    bktr.rs          the update's RomFS as a patch over the base: IndirectStorage and per-range CTR (AesCtrEx)
  src/langs.rs     translation downloads, local imports and archive checks
  src/langs/chinese.rs  SNSTeam's Basic and Restored downloads from MEGA
  src/saves.rs     the save manager: slots, backups, restore, import, export, several saves (profiles)
  src/progress.rs  a save's progress for the Saves tab, and the title picture the save has reached (as a JPEG)
  src/transfer.rs  moving a save to another device on the same network, with a 6-digit code
  src/screenshots.rs
                   the game's screenshots, for the Screenshots tab
  src/mods.rs      mods: the folders in data/mods, their order and on/off state, adding from a folder or .zip
  src/music.rs     the music player's tracks (from the game data, as Ogg Opus) and its settings (music.json)
  src/history.rs   the Version history tab: CHANGELOG.md embedded at build time, plus newer GitHub releases
  src/recomp.rs    RecompLauncher: its home, and the windowless `--prepare` and `--play` command lines
  src/install/     installing the launcher itself: windows.rs (copy, shortcuts, Installed apps entry, update,
                   uninstall), other.rs (Linux and macOS, where the package installs it), mod.rs (picks one)
  src/android.rs   Android: the home, files the player picks (content:// links), starting the game's activity
  src/ios.rs       iOS: runs the page's calls from the game's app (shin/src/ios.rs) without Tauri;
                   ios_tauri.rs stands in for the few pieces of Tauri the commands use
  ui/              index.html, style.css (design variables at the top), i18n.js (the texts, English and Chinese),
                   app.js, music.js (the music player), ios-bridge.js (iOS: stands in for window.__TAURI__),
                   THIRD-PARTY-NOTICES.txt (generated)
  ui/fonts/        Cinzel, Cormorant Garamond and Shippori Mincho B1 (SIL OFL; licence files next to them)
  tests/           ui_texts.rs: the page's and scripts' texts against i18n.js
  capabilities/    what the window may call: dialogs, opening links, the updater, exit
  scripts/         release.ps1 (builds and signs a Windows release), make-latest-json.ps1 (the updater's
                   latest.json), notices.ps1 (regenerates ui/THIRD-PARTY-NOTICES.txt)
  recomplauncher.json
                   what RecompLauncher reads from each release download
  bundle.linux.json, bundle.macos.json
                   extra Tauri config for the Linux and macOS packages (used by the release workflow)
  gen/android/     the Android project (Tauri's, plus GameActivity.kt for the game and MainActivity.kt); built by
                   ../android/build-apk.ps1
  make-icons.py    draws icons/, the iOS and Android icons and site/name.png
```

## Running from source

You need the Rust toolchain from the repository's `rust-toolchain.toml`. On Linux, Tauri also needs WebKitGTK and
GTK development packages; the exact `apt-get` list is in `.github/workflows/unix.yml`.

From the repository root:

```
cargo build --release -p shin                 # the game, built to target/release/shin(.exe)
cargo run -p open-catbox-launcher             # the launcher (debug build)
```

- A debug launcher only starts `target/release/shin(.exe)`, never a debug `shin`, which overflows its stack at
  startup. So build `shin` with `--release` first.
- The front end is embedded at compile time, so rebuild the launcher after editing `ui/`.
- A build from source keeps its settings, data and saves in the non-portable home: `%APPDATA%\OpenCatbox` and
  `%APPDATA%\shin` on Windows, the user's data folder on Linux and macOS
  ([data layout](../research/docs/launcher.md#data-layout)).
- A build from source never shows the Install screen: only a launcher built with the `installer` feature
  ([below](#release-builds-the-installer-feature)) has `shin.exe` inside and can install itself.

With the Tauri CLI (`cargo install tauri-cli --version "^2" --locked`), from `launcher/`:

```
cargo tauri dev      # build and run, rebuilding when the sources change
```

To debug the web view on Windows, set `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` before
starting the launcher, then open `http://127.0.0.1:9333` in Chrome or Edge.

## Tests

```
cargo test -p open-catbox-launcher
```

The unit tests cover the formats with synthetic data, and `tests/ui_texts.rs` checks that every text of the page has
its English and Chinese ([how the texts work](../research/docs/launcher.md#the-launchers-own-language)). Tests use
`OPEN_CATBOX_APPDATA` in place of `%APPDATA%`, so they never touch the real one.

The ignored `real_dump` test in `src/setup.rs` runs the whole setup on a real dump, which is never committed. Set
`NX_BASE` (an NSP; or `NX_XCI` for an XCI, or `NX_NUP` for a `.nup` without `NX_UPDATE`), `NX_UPDATE`, `NX_KEYS`,
`NX_TITLEKEYS` and `NX_OUT`, then run:

```
cargo test --release -p open-catbox-launcher -- --ignored --nocapture
```

## Release builds: the `installer` feature

`OpenCatbox-Setup.exe` is the launcher built with the `installer` feature. That feature:

- embeds `shin.exe` with `include_bytes!` from the path in the `OPEN_CATBOX_SHIN` environment variable;
- serves the front end from the embedded files, as `cargo tauri build` does (`tauri/custom-protocol`);
- drops the source checkout's path, so `find_shin` looks only next to the launcher.

The window is created in code in `run` (`"create": false` in `tauri.conf.json`) so that an installed copy keeps its
WebView2 data in its own folder. `scripts/release.ps1` does the whole build; what the Setup does on a player's PC
(`--uninstall`, `--update <folder>`) is in
[launcher.md, Installing, updating, uninstalling](../research/docs/launcher.md#installing-updating-uninstalling-windows).

The updater plugin checks every download's minisign signature against the public key in `tauri.conf.json`. On
Windows the launcher uses the plugin only to check `latest.json` and download the new Setup, which it then starts
with `--update <install folder>`. On Linux and macOS the plugin also installs the download and the launcher restarts.

## Updates on Android

On Android the launcher reads the GitHub releases instead (`version_history`, as the Version history tab does). When
the newest release is not the installed version, the update notice offers **Update now**, which opens that release's
`OpenCatbox.apk` in the browser; Android's installer takes it from there. The browser can already install apps,
because it installed the first APK, and every release APK is signed with the same release key, so the new one installs
over the old one and keeps the data. Downloading and installing inside the app would need its own install permission
(`REQUEST_INSTALL_PACKAGES`) and Java code to start the installer, to save the player one tap.

## Releases

The Windows files are built and signed on a Windows PC. Publishing the GitHub release then starts the workflows that
build the other systems' packages. To make release `X.Y.Z`:

1. Set the version in `launcher/Cargo.toml`. It is the only place: `tauri.conf.json` has none, so Tauri uses Cargo's,
   and the Android, iOS and game builds read it too. Add a `## vX.Y.Z — <date>` section to the root `CHANGELOG.md`;
   the release notes and the Version history tab come from it.
2. From the repository root:

   ```powershell
   .\launcher\scripts\release.ps1 -OutDir release
   ```

   The script:
   - runs `notices.ps1`, which regenerates `ui/THIRD-PARTY-NOTICES.txt`, and stops if that file (or the notice
     configuration) is changed or not committed. Commit it and run again;
   - builds `shin.exe`, `sdu.exe` (the modding tool) and the launcher with `shin.exe` inside, with the `dist` profile,
     a static C runtime and build paths remapped, into `target\installer`;
   - stops if any of the three binaries contains the build PC's user name or the checkout's path;
   - signs the Setup for the updater with `cargo tauri signer sign`, using `updater.key` and `updater.key.password`
     from `%USERPROFILE%\.open-catbox` (or `-KeyDir`);
   - writes `OpenCatbox-Setup.exe`, `OpenCatbox-Setup.exe.sig`, `latest.json`, `sdu-extractor-windows-x64.zip`,
     `OpenCatbox-X.Y.Z-windows-x64.zip` (RecompLauncher's download) and `SHA256SUMS.txt` into `-OutDir`.

   It needs:
   - the Tauri CLI: `cargo install tauri-cli --version "^2" --locked`;
   - CMake on the `PATH` (`winget install Kitware.CMake`), which builds SDL3 into `shin.exe` for controllers;
   - cargo-about 0.9.3 for `notices.ps1`: `cargo install cargo-about --version 0.9.3 --locked --features cli`.
3. Create the GitHub release `vX.Y.Z` and upload those six files. Publishing it starts:
   - `.github/workflows/release-unix.yml`: the Linux and macOS packages, `sdu` for them, RecompLauncher's
     `OpenCatbox-X.Y.Z-linux-x86_64.tar.gz`, `OpenCatbox-X.Y.Z-linux-x86_64.AppImage` and
     `OpenCatbox-X.Y.Z-macos-arm64.zip`, and their entries in `latest.json`. It needs the updater key as the secrets
     `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`;
   - `.github/workflows/release-android.yml`: `OpenCatbox.apk`, signed with the Android release key from the secrets
     `ANDROID_KEYSTORE_BASE64` and `ANDROID_KEYSTORE_PASSWORD` ([android-port.md](../research/docs/android-port.md),
     step 6);
   - `.github/workflows/ios.yml`: `OpenCatbox.ipa` and its AltStore source `altstore.json`, unsigned; AltStore or
     SideStore sign it on the player's device ([ios-port.md](../research/docs/ios-port.md)).

   These files appear on the release after publishing, once built: with v1.2.9 iOS took 4 minutes, Linux and macOS 15,
   and Android 20.

The updater's private key never goes into the repository. Without it and its password, no update can be published.

## Building for Android and iOS

- **Android:** `android/build-apk.ps1` builds the game for each ABI and the launcher's Gradle project in
  `gen/android` into one APK. What it needs and how to install the result:
  [android-port.md, Building and running](../research/docs/android-port.md#building-and-running).
- **iOS:** the launcher is compiled into the game's app, without Tauri (`build.rs` skips `tauri_build` for iOS). CI
  builds the IPA (`.github/workflows/ios.yml`); see [ios-port.md](../research/docs/ios-port.md).

## Not done yet

- Code signing (Authenticode) of the Setup, so SmartScreen stops warning about it.
- Android: the open fixes are listed in [android-fixes.md](../research/docs/android-fixes.md).
- RecompLauncher: a first run on Linux and macOS
  ([launcher.md, Known limits](../research/docs/launcher.md#known-limits)).
- Setup from a real XCI: XCI reading is tested only on built test files.
