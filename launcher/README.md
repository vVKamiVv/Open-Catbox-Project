# Open Catbox launcher

A small app for Windows, Linux, macOS, Android and iOS that sets the game up from the player's own Switch dump, downloads
the translations, manages the saves and mods and starts the game (`shin`). On Windows it installs, updates and
uninstalls itself: a release there is one `OpenCatbox-Setup.exe`. On Linux and macOS a package installs it (AppImage,
`.deb`, `.rpm`, `.dmg`), and it updates itself in place. On Android it is one app with the game inside
(`OpenCatbox.apk`). On iOS it is the page of the game's own app (`OpenCatbox.ipa`), shown without Tauri. On PC,
[RecompLauncher](https://recomplauncher.com) can install, set up and start it instead (`src/recomp.rs`). Built with
[Tauri 2](https://tauri.app); the front end is plain HTML/CSS/JS in `ui/` (no npm, no bundler). Setup is fully native Rust: no external tools are needed or started.

How it works, step by step (for players and contributors): [`research/docs/launcher.md`](../research/docs/launcher.md).

## Structure

```
launcher/
  src/lib.rs       Tauri commands: state, settings, setup, downloads, launching the game, moving the data folder,
                   the saves, installing, uninstalling, updating, version history; `run` (Tauri's entry on Android)
  src/main.rs      the PC program: calls `run`
  src/android.rs   Android: the home, files the player picks (content:// links), starting the game's activity
  src/ios.rs       iOS: the page's calls from the game's app (shin/src/ios.rs), run without Tauri; ios_tauri.rs
                   stands in for the few pieces of Tauri the commands use
  src/install/     installing the launcher itself: windows.rs (copy, shortcuts, Installed apps entry, update,
                   uninstall), other.rs (Linux and macOS, where the package installs it), mod.rs (which one)
  src/home.rs      where things live (the portable home), the one-time move in from %APPDATA%, checked copy/move,
                   using an existing game folder, deleting the player's data on uninstall
  src/recomp.rs    RecompLauncher: its home, and the windowless `--prepare` (setup) and `--play` command lines
  src/setup.rs     first-run setup: from an NSP, XCI or .nup, extracts and hash-checks data.rom, main, patch.rom
  src/nx/          Switch dump reader
    mod.rs           Storage trait, file regions, format detection, PFS0 (NSP / ExeFS) and HFS0 (XCI) listing,
                     streaming copy + SHA-256
    nup.rs           .nup packages: table of contents, file lookup, raw and zstd files
    keys.rs          prod.keys, title.keys, tickets
    nca.rs           NCA header (AES-XTS), section key derivation, AES-CTR sections
    romfs.rs         IVFC level lookup, RomFS file table
    bktr.rs          update RomFS as a patch over the base: IndirectStorage + per-range CTR (AesCtrEx)
  src/langs.rs     translation downloads from the translators' GitHub releases
  src/saves.rs     the save manager: the save's slots, backups, restore/import/export, several saves (profiles)
  src/progress.rs  a save's progress for the Saves tab: lines read per episode, stories finished, galleries filled;
                   the title picture the save has reached, as a JPEG for the page's backdrop
  src/transfer.rs  moving a save to another device on the same network, with a 6-digit code
  src/screenshots.rs
                   the game's screenshots, for the Screenshots tab
  src/mods.rs      mods: the folders in data\mods, their order and on/off, adding from a folder or .zip
  src/music.rs     the music player: the Music Box's tracks from the game data, as Ogg Opus for the page; its settings
                   (music.json)
  src/history.rs   the Version history tab: CHANGELOG.md embedded at build time, plus newer GitHub releases
  ui/              index.html, style.css (design tokens at the top), app.js, music.js (the music player),
                   ios-bridge.js (iOS: stands in for window.__TAURI__)
  ui/fonts/        Cinzel, Cormorant Garamond and Shippori Mincho B1 (SIL OFL, licence files next to them)
  make-icons.py    draws icons/, the iOS and Android icons and site/name.png from Cinzel
  capabilities/    what the window may call (dialogs, opening links, updater, exit)
  scripts/         release.ps1 (builds and signs a release), make-latest-json.ps1 (the updater's latest.json)
  recomplauncher.json
                   what RecompLauncher reads from each release download: inputs, setup step, start, settings
  gen/android/     the Android project (Tauri's, with GameActivity.kt for the game and MainActivity.kt); built by ../android/build-apk.ps1
```

## Running from source

```
cargo build --release -p shin                 # the game, found at target/release/shin(.exe)
cargo run -p open-catbox-launcher             # the launcher (debug)
```

A debug launcher only uses `target/release/shin(.exe)` (a debug `shin` overflows its stack at startup). The
front end is embedded at compile time, so rebuild after editing `ui/`.

With the Tauri CLI (`cargo install tauri-cli --version "^2" --locked`), from this folder:

```
cargo tauri dev      # build and run with the CLI's file watching
```

Builds from source never show the install screen: only a launcher built with the `installer` feature (by
`scripts/release.ps1`, below) has `shin.exe` inside and can install itself.

Debug the web view with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333`, then open
`http://127.0.0.1:9333` in Chrome/Edge.

## Tests

```
cargo test -p open-catbox-launcher
```

Unit tests cover the formats with synthetic data. The `real_dump` test in `setup.rs` runs the whole setup on a real
dump (never committed): set `NX_BASE` (or `NX_XCI` / `NX_NUP`), `NX_UPDATE`, `NX_KEYS`, `NX_TITLEKEYS` and `NX_OUT`, then
`cargo test --release -p open-catbox-launcher -- --ignored --nocapture`. `OPEN_CATBOX_APPDATA` stands in for
`%APPDATA%` in tests.

## Installing, updating, uninstalling

How it works for players: [`research/docs/launcher.md`](../research/docs/launcher.md#installing-updating-uninstalling).
In short, `OpenCatbox-Setup.exe` is the launcher itself with `shin.exe` embedded (`include_bytes!` of the file named by
`OPEN_CATBOX_SHIN`, behind the `installer` feature). Not installed, it shows the Install screen and copies itself to
`%LOCALAPPDATA%\Programs\Open Catbox\Open Catbox.exe` (folder of the player's choice) with `shin.exe` beside it,
shortcuts and an HKCU Installed apps entry; no administrator rights. `--uninstall` shows the Uninstall screen,
`--update <folder>` replaces only `Open Catbox.exe` and `shin.exe` without a window and starts the launcher. The
window is created in `lib.rs` (`"create": false` in `tauri.conf.json`) so its WebView2 data can live in the home.

Updates use `tauri-plugin-updater` only to check `latest.json` and download the new Setup, whose minisign signature is
checked against the public key in `tauri.conf.json`. The launcher then starts that Setup with `--update <its folder>`
and exits.

On Android the launcher reads the GitHub releases instead (`version_history`, as the Version history tab does). When
the newest is newer than the app, the same notice offers **Update now**, which opens that release's `OpenCatbox.apk`
in the browser; Android's installer takes it from there. The browser already may install apps, since it installed the
first APK, and every APK is signed with the release key, so the new one installs over the old one and keeps the data.
Downloading and installing inside the app would need its own install permission (`REQUEST_INSTALL_PACKAGES`) and Java
code to start the installer, for one tap less.

[RecompLauncher](https://recomplauncher.com) installs and updates the launcher from the releases' portable downloads,
as `recomplauncher.json` describes (details: [`research/docs/launcher.md`](../research/docs/launcher.md#recomplauncher)).
It starts it with `RECOMPLAUNCHER=1` and `RECOMPLAUNCHER_DATA`, which becomes the home; the updater, installing,
uninstalling and moving the data folder out of it are then off. It uses two command lines without a window
(`src/recomp.rs`): `--prepare --game=<NSP, XCI or .nup> [--update=<NSP>] [--prod-keys=<file>]
[--title-keys=<file>] [--translation=en|enx]`, its setup step, which prints `progress` and `wrong-input` lines, and
`--play [--lang=<id>] [--fullscreen]`, which starts the game as Play does and waits for it. On Android it installs the
APK and opens the app with `RECOMPLAUNCHER` and `RL_SESSION` as intent extras (`MainActivity.kt`); the update notice
is then off.

## Releases

The Windows half is built and signed on Windows; publishing the GitHub release then starts
`.github/workflows/release-unix.yml`, which builds the Linux and macOS packages, uploads them and adds them to
`latest.json` (it needs the updater key as the secrets `TAURI_SIGNING_PRIVATE_KEY` and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`). To make a release `X.Y.Z`:

1. Set the version in `launcher/Cargo.toml` (the only place: `tauri.conf.json` has none, so Tauri uses Cargo's, and the
   Android, iOS and game builds read it too) and add a `## vX.Y.Z — <date>` section to the root `CHANGELOG.md`.
2. From the repository root:

   ```powershell
   .\launcher\scripts\release.ps1 -OutDir release
   ```

   It builds `shin.exe`, `sdu.exe` (the modding tool), then the launcher with `shin.exe` inside (dist profile, static
   C runtime, build paths remapped, into `target\installer`), stops if any binary holds the build machine's user name or
   checkout path, signs the Setup with `cargo tauri signer sign` and the key in
   `%USERPROFILE%\.open-catbox\updater.key` (and `updater.key.password`), and writes `OpenCatbox-Setup.exe`,
   `OpenCatbox-Setup.exe.sig`, `latest.json`, `sdu-extractor-windows-x64.zip`, `OpenCatbox-X.Y.Z-windows-x64.zip`
   (RecompLauncher's download, above) and `SHA256SUMS.txt`. Needs the Tauri CLI
   (`cargo install tauri-cli --version "^2" --locked`) and CMake on the `PATH` (`winget install Kitware.CMake`),
   which builds SDL3 into `shin.exe` for controllers.
3. Create the GitHub release `vX.Y.Z` and upload those six files. The Linux and macOS packages (and `sdu` for them,
   and RecompLauncher's `OpenCatbox-X.Y.Z-linux-x86_64.tar.gz`, `OpenCatbox-X.Y.Z-linux-x86_64.AppImage` and
   `OpenCatbox-X.Y.Z-macos-arm64.zip`) follow a few
   minutes later, from the workflow above, and `OpenCatbox.apk` from
   `.github/workflows/release-android.yml` (signed with the Android release key, from the secrets
   `ANDROID_KEYSTORE_BASE64` and `ANDROID_KEYSTORE_PASSWORD`; see `research/docs/android-port.md`, step 6), and
   `OpenCatbox.ipa` with its AltStore source `altstore.json` from `.github/workflows/ios.yml` (unsigned: AltStore or
   SideStore sign it on the player's side; see `research/docs/ios-port.md`).

The private key never goes into the repository; without it (and its password) no update can be published.

## Where things are

On Windows:

| What | Where |
| --- | --- |
| home | the launcher's folder (`%LOCALAPPDATA%\Programs\Open Catbox` by default) if writable, else `%APPDATA%\OpenCatbox` (also for source builds) |
| `shin.exe` | next to the launcher (release builds), then `target\release\shin.exe` of the source checkout (other builds) |
| Installed apps entry | `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Open Catbox` |
| settings | `<home>\launcher.json` |
| game data | `<home>\data`, or `data_dir` in the settings (absolute, or relative to the home) |
| saves | `<home>\saves\SAVEDATA` (the main save) and `settings.json` (home in `%APPDATA%`: `%APPDATA%\shin`); other saves in `profiles\<name>\`, backups in `backups\` beside each save |
| web view data | `<home>\webview` |
| game log | `<data>\logs\shin.log` (the 4 runs before: `shin.1.log` to `shin.4.log`) |

On Linux and macOS there is no portable home: the home is `OpenCatbox` in the user's data folder
(`$XDG_DATA_HOME`, else `~/.local/share`, on Linux; `~/Library/Application Support` on macOS), and the saves are in
`shin` next to it, as with a Windows home in `%APPDATA%`. `shin` sits next to the launcher in the package.

On Android the home is the app's external files folder (`Android/data/io.github.vvkamivv.opencatbox/files`), with
`data/`, `saves/` and `logs/` as above, and `launch.txt`, `log-filter.txt` and (when RecompLauncher opened the app)
`rl-session.txt`, which the game reads when it starts (`research/docs/launcher.md`, Android).

On iOS the home is the app's Documents folder, which the Files app shows, laid out the same way
(`research/docs/ios-port.md`).

Under RecompLauncher, on any PC system, the home is the data folder it gives the game (`RECOMPLAUNCHER_DATA`), laid
out as a portable home: `launcher.json`, `data/`, `saves/`, `screenshots/`, `webview/`.

## Not done yet

- Code signing (Authenticode) of the Setup, so SmartScreen stops warning about it.
- Android: the fixes still open are in `research/docs/android-fixes.md`.
- RecompLauncher: a first run on Linux and macOS (`research/docs/launcher.md`).
- Setup from a real XCI: XCI reading is tested only on built test files.
