<div align="center">

<h1><img src="site/banner.webp" alt="Open Catbox Project" width="820"></h1>

**Play *Umineko: The Symphony of Catbox and Dreams* natively on PC, Android and iOS, in English.**

*A gameboard rebuilt piece by piece, so the witch's tea party can go on outside the console.*

[![Latest release](https://img.shields.io/github/v/release/vVKamiVv/Open-Catbox-Project?label=release&color=b3242c)](https://github.com/vVKamiVv/Open-Catbox-Project/releases/latest)
![Platforms](https://img.shields.io/badge/Windows%20·%20Linux%20·%20macOS%20·%20Android%20·%20iOS-6b3fa0)
[![License: MPL 2.0](https://img.shields.io/badge/license-MPL%202.0-c9a227)](LICENSE)

**[Website](https://vvkamivv.github.io/Open-Catbox-Project/)** ·
**[Download](https://github.com/vVKamiVv/Open-Catbox-Project/releases/latest)** ·
**[Modding guide](https://vvkamivv.github.io/Open-Catbox-Project/modding.html)** ·
**[Changelog](CHANGELOG.md)**

<a href="https://recomplauncher.com"><picture><source media="(prefers-color-scheme: dark)" srcset="https://recomplauncher.com/assets/press/launcher/badge-light.svg"><img alt="Get it on RecompLauncher" src="https://recomplauncher.com/assets/press/launcher/badge-dark.svg" height="48"></picture></a>

<img src="site/screenshots/ep3-beatrice-red-truth.webp" alt="Beatrice speaking the red truth in Episode 3" width="820">

</div>

A native version of *Umineko no Naku Koro ni Saku \~Nekobako to Musou no Koukyoukyoku\~*. Bring your own Switch copy
of the game; no emulator needed.

## 🟥 Spoken in red

- $\color{red}{\textsf{No game data, keys or decompiled code are in this repository.}}$
- $\color{red}{\textsf{You need to own the game to play it.}}$

## 🖼️ Screenshots

<table>
  <tr>
    <td><img src="site/screenshots/ep1-battler-and-jessica.webp" alt="Battler and Jessica on the path to the mansion in Episode 1"></td>
    <td><img src="site/screenshots/ep1-the-family.webp" alt="Krauss, Eva and Natsuhi in Episode 1"></td>
  </tr>
  <tr>
    <td><img src="site/screenshots/ep3-beatrice-red-truth.webp" alt="Beatrice speaking the red truth in Episode 3"></td>
    <td><img src="site/screenshots/ep5-battler-red-truth.webp" alt="Battler speaking the red truth in Episode 5"></td>
  </tr>
</table>

<sub>Captured from the port at 1920×1080 with Catbox English, shown smaller.</sub>

## 🦋 The Golden Land so far

**100 % like the original.** Measured against the original game, screen by screen
([how](research/docs/alignment-plan.md#accuracy)). Every command, effect and transition the game uses is implemented.

**Extras over the Switch version:**

| | |
|---|---|
| ⚙️ **Advanced settings** | Window mode and size, V-Sync, frame-rate cap, supersampling. On phones and tablets: resolution, keeping the screen on, sound in the background, black borders, hiding the quick buttons, the status bar on Android and vibration on iOS. |
| 🎮 **Controls** | Rebindable keyboard, mouse and controller, with Xbox, PlayStation and Switch button prompts. |
| 💾 **Quick save and load** | In the story, to the bookmark the save menu last used. |
| 🖼️ **Save from the galleries** | Pictures, music, movies and character sprites. |
| 📸 **Screenshots** | F12, or a button beside the picture on a phone; shown in the launcher. |
| 🖥️ **Any refresh rate** | 120, 144 and 240 Hz run at the right speed. |
| 📱 **Touch** | On Android and iOS: buttons beside the picture for Save, Back, quick save and load and the rest, and pinch to zoom in the Picture Box and the Character Box. |
| 💬 **Discord status** | Your profile shows the episode and chapter you are reading. Off in **Config → Advanced**. |
| 🧩 **Mods** | Pictures, sprites, music, text and story changes, installed from the launcher's Mods tab ([guide](https://vvkamivv.github.io/Open-Catbox-Project/modding.html), [example](examples/)). |
| 🏆 **Achievements** | The PS4 version's trophies, through [RecompLauncher](https://recomplauncher.com) once it lists Open Catbox. |
| 🚀 **A launcher** | Sets everything up, keeps itself up to date and plays the soundtrack from your game files. It backs up your saves, shows how far each has got, and moves a save to another computer or phone with a code. |

## 🍰 Preparing the tea party

1. **Download** the launcher for your system from the
   [latest release](https://github.com/vVKamiVv/Open-Catbox-Project/releases/latest) and install it (below).
2. **Pick your game dump:** an NSP, XCI or `.nup`; for Japanese also the 1.0.3 update, unless your dump holds it.
   For an NSP or XCI, also your `prod.keys`.
3. **Pick a language:** **English**, **English (Catbox X)** (up to Episode 7) or **Japanese**.
4. Press **Play**.

| System | Download | |
|---|---|---|
| Windows 10 or later | `OpenCatbox-Setup.exe` | Run it. |
| Linux | `OpenCatbox-x86_64.AppImage`, `.deb` or `.rpm` | See below. |
| macOS 11 or later | `OpenCatbox-macOS.dmg` | Drag it into Applications; the first start is below. |
| Android 9 or later | `OpenCatbox.apk` | Phones, tablets and Chromebooks. See below. |
| iPhone and iPad (iOS 15 or later) | `OpenCatbox.ipa`, through AltStore or SideStore | See below. |
| [RecompLauncher](https://recomplauncher.com) | from its catalog, once it lists Open Catbox | See below. |

<details>
<summary><b>Linux</b></summary>

- `OpenCatbox-x86_64.AppImage`, for any distribution: make it executable (`chmod +x`) and run it. Some systems need
  FUSE for AppImages (`libfuse2t64` on Ubuntu 24.04).
- `OpenCatbox-amd64.deb` for Debian and Ubuntu: `sudo apt install ./OpenCatbox-amd64.deb`
- `OpenCatbox-x86_64.rpm` for Fedora: `sudo dnf install ./OpenCatbox-x86_64.rpm`

The movies play through GStreamer, which needs its H.264 plugin. The `.deb` and `.rpm` bring it in; with the AppImage,
install `gstreamer1.0-libav` (Debian, Ubuntu) or `gstreamer1-plugin-openh264` (Fedora). Without it the game skips
its movies.

</details>

<details>
<summary><b>macOS</b></summary>

Apple Silicon or Intel. Open `OpenCatbox-macOS.dmg` and drag **Open Catbox** into Applications. The app is not signed
by Apple, so macOS stops it the first time:

1. Open it, and click **Done** when macOS says it cannot check it.
2. Open **System Settings → Privacy & Security**, scroll down to *"Open Catbox" was blocked*, and click
   **Open Anyway**, then confirm.

From then on it opens normally. (macOS 14 and older: Control-click the app, choose **Open**, then **Open**.)

</details>

<details>
<summary><b>Android</b></summary>

Open `OpenCatbox.apk` and allow installing apps from your browser when asked. Copy your dump and keys to the device,
then run setup in the app. The game data takes about 11 GB. Uninstalling the app deletes the game data and your
saves, so export your saves first. When a new version is out, the app offers it.

</details>

<details>
<summary><b>iPhone and iPad</b></summary>

The app is installed with [AltStore](https://altstore.io) or SideStore, which sign it with your own Apple ID (a free
one works; the app is then refreshed every 7 days). In AltStore, go to **Sources → +**, add
`https://github.com/vVKamiVv/Open-Catbox-Project/releases/latest/download/altstore.json`, and install Open Catbox from
**Browse**; new versions show there as updates. Copy your dump and keys to the Files app, then pick them in the app's
setup. The game data takes about 11 GB. Not yet tested on an iPad.

</details>

<details>
<summary><b>RecompLauncher</b></summary>

Once [RecompLauncher](https://recomplauncher.com) lists Open Catbox, install it from there and pick your dump and keys;
it sets the game up and keeps it up to date. Not yet tested on Linux and macOS.

</details>

<details>
<summary><b>By hand, without the launcher</b></summary>

1. Extract `data.rom` from your base NSP (title id `01006A300BA2C000`) into an `assets` folder.
2. Add a translation's `patch.rom` to the same folder, and its `exefs` folder if it has one:
   [Catbox English](https://github.com/andOlga/umineko-catbox-english) or
   [Catbox X](https://github.com/Foxdear/umineko-catbox-X-english).
3. Build with [Rust](https://www.rust-lang.org/) and run:

```bash
cargo build --release -p shin
```

Put the `assets` folder next to `shin.exe` (`shin` on Linux and macOS), or set `SHIN_ASSETS` to its path. Movies use
the system's own decoder: Media Foundation on Windows, GStreamer with an H.264 plugin on Linux (building needs its dev
packages), VideoToolbox on macOS; ffmpeg on the PATH is the fallback. More options: `shin --help`.

</details>

How the launcher works: [`launcher.md`](research/docs/launcher.md).

## 🎮 Moving the pieces

| Keyboard / mouse | Controller (Switch labels) | Does |
|---|---|---|
| Left click, Space, Enter, Down arrow | A, Down | Advance, choose |
| Backspace, Escape, right click | B | Back, hide the text box |
| Hold the left button | Hold a touch | Skip an event |
| Y | Y | System menu |
| X | X | Backlog |
| A / S | L / R | Auto / skip mode |
| Hold left Ctrl | | Fast-forward |
| F5 or P / F9 or L | ZR / ZL | Quick save (in a gallery, save the item) / quick load |
| F11 (Cmd+Ctrl+F on a Mac) / F12 | | Fullscreen / screenshot |

<details>
<summary>More controls</summary>

| Keyboard / mouse | Controller (Switch labels) | Does |
|---|---|---|
| `-` / `=` | − / + | Previous / next chapter |
| Up arrow | Up | Roll back a line |
| Page Up / Page Down | Right stick | Scroll long texts |

</details>

Rebind keys in **Config → Advanced → Controls**. To confirm with Xbox A / PlayStation ✕, set **Confirm button** to
Bottom.

## 📜 Rules of the gameboard

1. **Faithful.** Timings, effects and menus are taken from the original game's code and checked side by side with
   it.
2. **Open.** Everything we learn about the engine is written down in [`research/`](research/).
3. **Built on [shin](https://github.com/DCNick3/shin)** by DCNick3, developed further here as its own project.

> [!IMPORTANT]
> **Wanted: a designer.** All of Open Catbox's creative assets are AI generated, as placeholders: the logo and icons,
> and the look of the launcher and the website. Anyone who wishes to replace them is encouraged and welcome to: the
> icons are in `launcher/icons/` (from `launcher/icon.png`), the launcher in `launcher/ui/`, the website in `site/`.

<details>
<summary><b>🗝️ Inside the mansion: the code</b></summary>

| Path | Contents |
|---|---|
| `shin/` | The game engine |
| `shin-core/` | The game's data formats |
| `shin-render*`, `shin-audio`, `shin-video`, `shin-tasks`, `shin-window`, `shin-input`, `shin-primitives`, `shin-derive` | Rendering, audio, video, threads, window, input |
| `sdu/`, `shin-asm/` | Data extraction tool and script assembler |
| `launcher/` | The launcher |
| `shin-android/`, `android/` | The Android library and the script that builds the APK |
| `ios/` | The iOS app's `Info.plist`, icons and launch screen; the app is built by `.github/workflows/ios.yml` ([`ios-port.md`](research/docs/ios-port.md)) |
| `third_party/winit/` | A patched copy of winit, for Android and iOS ([`PATCHED.md`](third_party/winit/PATCHED.md)) |
| `site/` | The website, published to GitHub Pages with the code docs under [`rustdoc/`](https://vvkamivv.github.io/Open-Catbox-Project/rustdoc/) |
| `research/` | Engine notes and reverse-engineering tools; start at [`architecture.md`](research/docs/architecture.md) |

</details>

## 🌹 Credits

- **[shin](https://github.com/DCNick3/shin)** by DCNick3 and contributors: the engine this grew from.
- **[umineko-catbox-english](https://github.com/andOlga/umineko-catbox-english)** by andOlga and contributors, and
  **[Catbox X](https://github.com/Foxdear/umineko-catbox-X-english)** by Foxdear: the English translations.
- **07th Expansion** and **Entergram**, for the game.

Full list in [CREDITS.md](CREDITS.md).

## ⚖️ License

[Mozilla Public License 2.0](LICENSE), like shin.

Not affiliated with Entergram, 07th Expansion, the shin project or the translation teams.
