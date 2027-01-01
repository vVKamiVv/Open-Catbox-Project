# How the launcher works

The Open Catbox launcher (`launcher/`) is the program players open first. It turns the player's own Switch dump into
the files the game reads, downloads fan translations from their authors, manages saves and mods, and starts
the game (`shin`). This page explains what each part does and where its code is, so you can change it without asking
anyone. How to build, test and release the launcher is in [`launcher/README.md`](../../launcher/README.md).

## Architecture

- **Two halves.** The window shows a web page (`launcher/ui/`: `index.html`, `style.css`, `i18n.js`, `app.js`,
  `music.js`; plain HTML/CSS/JS, no bundler). The page calls Rust functions ("commands") in `launcher/src/lib.rs`
  through Tauri's `invoke`. Long tasks (setup, downloads, copies) run on a background thread and report to the page
  through a `progress` event (`task`, `label`, `fraction`).
- **One settings file.** Commands read `launcher.json` from disk each time they need it and write it back, so the
  page never holds the only copy (see [Settings file](#settings-file-launcherjson)).
- **Windows, Linux and macOS:** a Tauri 2 desktop app. The game is a separate program (`shin.exe` or `shin`) that
  the launcher starts as a child process.
- **Android:** a Tauri mobile app. The launcher and the game are one APK; the game runs as a second activity in its
  own process ([Android](#android)).
- **iOS:** no Tauri. The game's own app shows the launcher's page and runs the same commands ([iOS](#ios)).
- **RecompLauncher:** a third-party launcher that can install Open Catbox and drive it through two windowless
  command lines ([RecompLauncher](#recomplauncher)).

## Glossary

| Term | Meaning |
| --- | --- |
| home | The folder where the launcher keeps its settings, saves and (by default) the game data. Where it is depends on the system and on how the launcher was installed ([Data layout](#data-layout)). |
| portable home | A home that holds everything, saves and web view data included (the alternative keeps saves in a separate `shin` folder). Used by the installed Windows copy when its install folder is writable (the home is then that folder), on Android and iOS, and under RecompLauncher when it gives a data folder. `Home.portable` in `src/home.rs`. |
| data folder | The folder with `data.rom`, `languages/`, `mods/` and `logs/`. `<home>/data` unless `data_dir` in `launcher.json` points elsewhere. |
| managed | Started by RecompLauncher (`RECOMPLAUNCHER=1`). The launcher then does not install, update or uninstall itself. `Home.managed` in `src/home.rs`. |
| language id | `en` (Catbox English), `enx` (Catbox X), `ja` (Japanese) or `zh` (Simplified Chinese). Each is a folder `languages/<id>/`. |
| `prod.keys`, `title.keys` | Key files the player dumps from their own Switch. They decrypt an NSP or XCI. |
| NSP, XCI, `.nup` | Dump formats: NSP is a digital download package, XCI a game-card image, `.nup` a community format of already-decrypted files. |
| NCA | The encrypted container inside an NSP or XCI that holds a program's files. |
| ExeFS, RomFS | The two file systems inside a program NCA: ExeFS holds the executable (`main`), RomFS holds the data files (`data.rom`, `patch.rom`). |
| BKTR | The patch format of a Switch update's RomFS: it describes the updated RomFS as changes over the base game's. |

## Setup: what it asks for

| File | Needed | Why |
| --- | --- | --- |
| The game (`01006A300BA2C000`): an NSP, an XCI or a `.nup` | yes | holds `data.rom`, all of the game's assets |
| 1.0.3 update NSP (`01006A300BA2C800`) | only for Japanese, unless the game file already holds it | holds the 1.0.3 executable (`main`) and the 1.0.3 Japanese script fixes (`patch.rom`) |
| `prod.keys` | for an NSP or XCI | the player's console keys (for example from Lockpick_RCM), to decrypt them |
| `title.keys` | only for personalised tickets | the title key, when an NSP's ticket is tied to one console |

Setup tells the game file's format from its first bytes, not from its name (`nx::detect` in `src/nx/mod.rs`):

- `NUP\x01` at offset 0: a `.nup`.
- `PFS0` at offset 0: an NSP.
- `HEAD` at 0x100, or at 0x1100 when the dump kept the key area in front: an XCI.

A merged NSP or XCI, or a `.nup`, can also hold the update. Setup uses that update when the player picks no separate
update file. Setup refuses compressed dumps (`.nsz`, `.xcz`) and asks the player to decompress them first.

The English translations ship their own `main` and `patch.rom`, so only Japanese needs the update. Setup recognises a
swapped file (the update chosen as the base game, or another game's title ID) and says so.

The setup screen asks only for what the chosen game file needs: picking a `.nup` hides the update and key rows, and
for an XCI the `title.keys` row appears only once an update NSP is picked.

## Setup: what it extracts and how it checks it

| File | From | Size | SHA-256 |
| --- | --- | --- | --- |
| `data.rom` | base game, RomFS | 11,086,969,856 bytes | `6d90eb0bacacf769a7e4634407622b047acd711c47debb28136d7bab3fd0e591` |
| `main` | update, ExeFS | | `4670d3404cca2ed30d8bd1dfac243f8d50082c7ebea1e0ef4c6fe7ae01a646f3` |
| `patch.rom` | update, RomFS (patched over the base) | 26,515,456 bytes | `4c82e74e13fe13e974545211b332c93f73d10a7f63ddcd461db73f47e341fcd8` |

The hashes are constants in `src/setup.rs`. The order of work in `setup::run`:

1. Setup checks that every file the player picked exists, then reads the game file.
2. It checks that the data folder's drive has the size of `data.rom` plus 1 GiB free.
3. It writes each output file into `<data>/.setup/`, hashing it while writing.
   - A hash that differs from the table above is a **warning**: the game may still run, but that dump is untested.
   - A `.nup` records each file's SHA-256 itself. A file that does not match its `.nup` checksum is an **error**
     ("The game file is damaged").
4. Only when every file is written does setup move them into place: `data.rom` into the data folder, and `main` and
   `patch.rom` into `languages/ja/` with `version.txt` set to `1.0.3`.
5. Setup deletes `<data>/.setup/` afterwards, whether it succeeded or failed.

**Use an existing game folder** skips extraction. The player picks a folder that already has a `data.rom`; the
launcher hashes it with a progress bar (an unknown hash only warns). The player then chooses:

- **Copy it here:** copies `data.rom` and `languages/` into `<home>/data`, reading each copy back to compare SHA-256.
- **Use it where it is:** saves the folder as `data_dir` in `launcher.json` and copies nothing.

Code: `check_game_folder`, `use_game_folder` in `src/lib.rs`; `copy_game_folder` in `src/home.rs`.

## Setup: how extraction works

Setup is native Rust (`src/setup.rs` and `src/nx/`); it downloads and starts no external tool. It reads files on
demand through one `Storage` trait, so the multi-gigabyte dump is streamed and never loaded whole. The formats follow
switchbrew.org (NCA, PFS0, HFS0, Gamecard, RomFS, Ticket).

1. **NSP (PFS0) or XCI (HFS0).** An NSP is a PFS0 archive: a file table followed by the files. Setup lists its NCAs
   and its tickets (`.tik`). An XCI is a game-card image: its header holds, at 0x130, the offset of a root HFS0 (a
   PFS0 with 0x40-byte entries). The root's `secure` partition is another HFS0 that holds the game's NCAs. Setup does
   not read the `update` partition, which holds only console firmware. A trimmed XCI lacks only the padding at the
   end, so it works too.
2. **NCA header.** Each NCA starts with a 0xC00-byte header encrypted with AES-128-XTS using `header_key`, in
   0x200-byte sectors. Unlike standard XTS, the tweak is the sector number as a big-endian 128-bit value. The
   decrypted header gives the content type (setup wants program NCAs), the title ID, the rights ID, the section table
   and the four section headers. An update's program NCA carries the base game's title ID too, so setup tells the two
   apart by the RomFS: the base game's is plain, the update's is a BKTR patch (step 6; `Nca::is_patch`).
3. **Title key.** When the NCA has a rights ID, its key is the title key. Setup takes it from the dump's common ticket
   with that rights ID, or from `title.keys` if the ticket is personalised, and decrypts it with `titlekek_XX`, where
   `XX` is the NCA's key generation. An NCA without a rights ID (a game card's NCAs have none) carries its key in its
   own key area, decrypted with `key_area_key_*_XX`.
4. **Sections (AES-CTR).** Setup checks each section header against its SHA-256 in the NCA header, then decrypts the
   section with AES-128-CTR. The counter's upper 8 bytes come from the section header; the lower 8 are the byte offset
   in the NCA divided by 16.
5. **ExeFS and RomFS.** The ExeFS is another PFS0, which holds `main`. The RomFS section starts with an IVFC hash
   tree whose last level is the RomFS itself. Its file table gives the offset and size of `data.rom` or `patch.rom` in
   the root directory.
6. **The update's RomFS (BKTR).** The update does not contain a full RomFS. Its RomFS is a patch over the base game's
   RomFS section, described by two bucket-tree tables in its section header (`src/nx/bktr.rs`):
   - *IndirectStorage* maps each range of the patched RomFS either to the base RomFS section or to the update's own
     data.
   - *AesCtrEx* splits the update's data into ranges. Each range is either unencrypted or encrypted with its own
     counter generation, which replaces the lower half of the counter's upper 8 bytes.

   Reading through both tables gives the 1.0.3 RomFS, from which setup copies `patch.rom` like any other file.

**`.nup`** ([format](https://github.com/a55uka/nup/blob/main/SPEC.md), `src/nx/nup.rs`) holds files that are already
decrypted and unpacked, so it needs no keys. It holds packages (base game, updates, DLC), each with `exefs/` and
`romfs/` file trees; an update package's tree is the whole patched RomFS. Before trusting the file, setup checks the
header and the table of contents against their SHA-256, and checks that every file lies inside the `.nup`. Files are
stored raw or as one zstd frame each. Setup takes:

- `romfs/data.rom` from the base package;
- `exefs/main` and `romfs/patch.rom` from an update package: the one whose `main` is the known 1.0.3 build, else the
  newest.

A `.nup` and a separate update NSP cannot be combined: the NSP's RomFS is a patch over the base RomFS image, which a
`.nup` does not contain.

## Privacy

- The dump and the keys never leave the device. Setup reads them in place and writes only the extracted game files
  into the data folder.
- Keys are never written to disk, logged or shown. Setup's error messages name a missing key, never its value, and
  `redact_hex` in `src/setup.rs` replaces any run of 32 or more hex digits with `<redacted>` before a setup error
  reaches the window.
- Nothing is uploaded. The launcher's only network traffic is:
  - checking translation versions and downloading patches on request (GitHub for English, SNSTeam and MEGA for Chinese)
    ([Languages](#languages));
  - checking this project's latest release for a launcher update: on start, while the launcher stays open, and from
    its buttons. Android lists the GitHub releases instead; iOS never checks ([Updates](#update));
  - listing this project's GitHub releases the first time the Version history tab opens;
  - sending a save between two devices on the local network, only when the player sends or receives one
    ([Moving a save to another device](#moving-a-save-to-another-device)).

## Data layout

The **home** is chosen once at start (`home::get` in `src/home.rs`):

| How the launcher runs | Home |
| --- | --- |
| Windows, installed copy (`Open Catbox.exe`) whose folder is writable | the install folder (portable home) |
| Windows, any other case, including builds from source | `%APPDATA%\OpenCatbox` |
| Linux | `$XDG_DATA_HOME/OpenCatbox`, else `~/.local/share/OpenCatbox` |
| macOS | `~/Library/Application Support/OpenCatbox` |
| Android | the app's external files folder ([Android](#android)) |
| iOS | the app's Documents folder ([iOS](#ios)) |
| Under RecompLauncher (Windows, Linux, macOS) | the folder in `RECOMPLAUNCHER_DATA` ([RecompLauncher](#recomplauncher)) |

A portable home holds everything:

```
<home>/
  Open Catbox.exe, shin.exe  the program (installed Windows copy only)
  launcher.json              the launcher's settings
  music.json                 the music player's settings and playlists
  data/                      the game data (below); data_dir in launcher.json can point elsewhere
  saves/SAVEDATA             the main save
  saves/settings.json        the game's PC settings, shared by all saves
  saves/story-mods.txt       the story mods this save was last played with (Mods)
  saves/backups/<time>/      the save manager's backups of SAVEDATA (`<time> auto` for automatic ones)
  saves/profiles/<name>/     the other saves, each a SAVEDATA with its own backups/ and story-mods.txt
  screenshots/               the game's screenshots, with thumbs/ (Screenshots)
  webview/                   the window's web view data (Windows: WebView2)
```

A home that is not portable (Windows `%APPDATA%\OpenCatbox`, Linux, macOS) has the same layout except that the
saves folder is `shin` beside the home (`%APPDATA%\shin`, `~/.local/share/shin`, `~/Library/Application
Support/shin`), which is also where `shin` looks for its save when started without the launcher, and the web view
keeps its data in Tauri's default folder. The player can move the data folder to an empty folder in Settings
(`move_data_dir`: a rename on the same drive, otherwise a copy that is read back and checked with SHA-256, then the
original is deleted).

```
data/
  data.rom                   the base game
  languages/
    en/                      Catbox English
      patch.rom
      exefs/main, exefs/<build id>.ips
      version.txt            the installed release tag
    enx/                     Catbox X, same layout
    zh/                      Simplified Chinese, same layout. version.txt holds the edition and version for a
                             download or the ZIP or folder name for an import.
    ja/                      from the 1.0.3 update
      patch.rom              the 1.0.3 Japanese script fixes
      exefs/main             (no .ips)
      version.txt            "1.0.3"
  mods/<name>/               the installed mods (Mods), each laid out like the game's data
  logs/shin.log              output of the last game run; shin.1.log to shin.4.log are the runs before
```

A language counts as installed when its `exefs/main` exists and, for `en`, `enx` and `zh`, its `patch.rom` too
(`langs::installed`).

## Settings file (`launcher.json`)

`launcher.json` in the home holds `Settings` from `src/lib.rs`:

| Key | Meaning |
| --- | --- |
| `language` | the language last played |
| `fullscreen` | start the game in borderless fullscreen |
| `debug_logging` | game log at debug level ([Logs](#logs)) |
| `data_dir` | the data folder, when it is not `<home>/data`: absolute, or relative to the home |
| `save_profile` | the picked save's name; absent for the main save |
| `mods` | the installed mods' order, top first, and which are on |
| `title_picture` | the title picture picked in Settings; absent to follow the save |
| `ui_language` | the launcher's own language, `en` or `zh`; absent to follow the system, as any other value does ([The launcher's own language](#the-launchers-own-language)) |
| `migrated_from` | set after the one-time move from `%APPDATA%` ([Moving in from %APPDATA%](#moving-in-from-appdata)) |

Every write goes through `<name>.tmp`, flushed and renamed over the file, so a power cut never leaves an empty file
(`write_safely`). The page's `save_settings` cannot overwrite `mods`, `data_dir` or `migrated_from`: those keep their
stored values, because other commands change them while the page's copy may be stale.

## Languages

Fan translations are never bundled. The launcher downloads them from their authors when the player picks them
(`src/langs.rs`).

- The launcher asks the GitHub releases API for the latest release of
  [andOlga/umineko-catbox-english](https://github.com/andOlga/umineko-catbox-english) (`en`) or
  [Foxdear/umineko-catbox-X-english](https://github.com/Foxdear/umineko-catbox-X-english) (`enx`) and downloads its
  `patch_atmos.zip` (the Atmosphère layout). It checks the download's size against the release.
- From the archive it keeps only `romfs/patch.rom`, `exefs/main` and the `exefs_patches/*/<build id>.ips` files.
  Archive entry names are not trusted: files are only ever written under these fixed names. The archive is unpacked
  into `languages/<id>.new/`, with the release tag in `version.txt`.
- When the unpack is complete, `swap_in` (`src/langs.rs`) puts it in place. It renames the installed copy to
  `languages/<id>.old/`, renames the new one to `languages/<id>/`, then deletes the old copy. If the new one cannot
  be renamed into place, the old copy is renamed back. If the installed copy cannot be moved aside (for example
  because the game is running from it), the install fails and the installed copy stays. If an earlier install left
  only `languages/<id>.old/` (its rollback failed), the next install first renames it back.
- **Check for updates** on the Languages tab compares each installed tag with the latest release and offers
  **Update**. The launcher checks translations only when the player presses this button.
- andOlga's README allows mirroring its downloads as long as they link back to the canonical page,
  <https://github.com/andOlga/umineko-catbox-english>. The launcher downloads straight from there, and anything this
  project offers of it links back to that page.
- **Catbox X** is Foxdear's revision of Catbox English, currently up to Episode 7, and comes only from its author's
  releases.
- **Japanese** is not downloaded: setup builds it from the 1.0.3 update in the player's own dump.
- **Simplified Chinese** (`zh`) has two editions in Languages. **Choose edition** on Play opens that tab.
  The launcher finds the public MEGA folder on [SNSTeam's download page](https://www.snsteam.club/download/saku/).
  Their GitHub release contains build resources. The folder holds the installable patches.
  - **Download** selects the latest numbered Atmosphère ZIP for Basic (基础版) or Restored (还原版).
    `src/langs/chinese.rs` checks the byte count and MEGA file MAC before opening the ZIP. The compressed download
    and the files unpacked from it each have a 2 GiB limit. Changing editions replaces the same Chinese installation.
    Update checks follow the installed edition. Local imports keep their own names and skip version comparisons.
  - **Install from .zip…** accepts both the Atmosphère (`patch_atmos.zip`)
    and Yuzu (`patch_yuzu.zip`) layouts, including Windows paths with `\` separators. Yuzu puts `romfs/patch.rom`,
    `exefs/main` and `exefs/<build id>.ips` together under `UminekoCatboxChinese/`.
  - **From folder…** (desktop only) takes the top-level folder of one unpacked patch. For Atmosphère choose
    the folder with both `contents/` and `exefs_patches/`. Selecting just `contents/` or a title inside it leaves
    out the system text patch and is rejected. For Yuzu or a pre-patched dump, choose the folder with `romfs/`
    and `exefs/`. A dump with Chinese already in `main` needs no separate IPS.
    The launcher searches five levels down without following links, skips `data.rom`, rejects duplicate archives,
    executables or IPS files and checks the IPS name against the build ID of `main`.
  - The copy is checked before it goes in: `patch.rom` must start with `ROM2` and `main` with `NSO0`, so a wrong
    pick fails here rather than at Play. It then goes in with `swap_in`, as a download does.
  - The patch is made for the 1.0.1 executable: its `exefs/main` comes with the 1.0.1 build's `.ips`, which holds the
    Chinese system texts ([engine-internals.md](engine-internals.md) §20). The update is not needed, as for English.

## The launcher's own language

The launcher itself is in English or Simplified Chinese, apart from the language the game is played in. **Settings →
Launcher language** picks **Auto (follow system)**, **English** or **简体中文**; the setup screen has the same list, for
a player whose system is in another language. A pick shows at once and is kept as `ui_language` in `launcher.json`.

**Which one shows** (`systemLanguage` in `ui/i18n.js`). Auto takes the first of the system's languages
(`navigator.languages`) that the launcher has, else English. Every `zh` counts as Chinese, Traditional (`zh-TW`,
`zh-HK`) too. The page is put in the system's language as soon as it loads, and in the picked one when the settings
arrive. No screen shows before that, so none appears in the wrong language first.

**The texts** are in `ui/i18n.js`, in two tables:

- `TEXTS`, the launcher's own, one `"key": ["English", "简体中文"],` a line. A missing Chinese text shows in English.
  - `index.html` holds the English too and names the key: `data-i18n` for an element's text, `data-i18n-title`,
    `data-i18n-placeholder` and `data-i18n-aria` for an attribute, and `data-i18n-html` for a text with elements in it.
    There `{1}`, `{2}`… are the element's own child elements, which are moved into place: no HTML is read from a text.
  - Scripts use `t("key", { name })`, which fills in `{name}`. `setText(element, () => …)` also writes the text again
    when the language changes, and `say` does so for messages.
- `FROM_RUST`, the Chinese for what the Rust side says (steps, warnings, errors), by its English. The Rust side always
  speaks English and knows nothing of the setting. A message that is not in the table, such as an error of the system's,
  shows as it came, after "出错了：" when it is an error. A message inside another (the holes in `OWN_WORDS`: `{error}`,
  `{step}`, `{what}`) is translated too; a name or a path is not, even one that reads like a message.

**When the language changes,** `setLanguage` writes the page's texts again and `redraw` in `app.js` draws the lists the
scripts make (cards, saves, mods, screenshots, the tracks). The changelog's entries, the episodes' names and the
licences stay in English.

**Look.** `<html lang>` follows the language, and `style.css` section 9 goes by it: the system's Song typeface beside
Cinzel and Cormorant Garamond (Microsoft YaHei on Windows), larger small labels, and no capitals or italics.

**To add or change a text,** edit `TEXTS` and, for a text of the page, its English in `index.html`.
`launcher/tests/ui_texts.rs` fails when a key is missing, unused or has other `{names}` in one language, when the page's
English is not the table's, when a text is not marked, and when a Rust message in `FROM_RUST` is no longer worded so.

## Starting the game

**Play** calls `launch`, which calls `launch_with` in `src/lib.rs`. It refuses to start when `data.rom` or the
chosen language is missing, or (except on Android) when the game it started earlier is still running. Then it:

1. backs up the picked save if it changed since its newest backup ([Saves](#saves));
2. writes the story-mod record beside the save ([Mods](#mods));
3. stores the chosen language in `launcher.json`;
4. runs, from `shin`'s own folder:

```
shin --assets-dir <data> --patch-dir <data>/languages/<lang> --exefs <data>/languages/<lang>/exefs
     --savedata <picked save> --settings <main save folder>/settings.json --screenshot-dir <home>/screenshots
     [--fullscreen] [--mod <data>/mods/<name> ...]
```

- `--settings` always points at the `settings.json` beside the main save, so all saves share one set of PC settings.
- `--fullscreen` is added when the launcher's Fullscreen setting is on. The game then starts in borderless fullscreen
  for that run only; F11 still toggles it, and the game's own settings are left unchanged.
- The game's stdout and stderr go to the log ([Logs](#logs)); on Windows it starts with `CREATE_NO_WINDOW`
  ([No console windows](#no-console-windows)).
- How the game uses these folders is in [engine-internals.md](engine-internals.md) §20; the options are defined in
  `shin/src/cli.rs`.

`find_shin` looks for `shin` (`shin.exe` on Windows) in this order:

1. next to the launcher, in any launcher built without debug assertions (an installed copy, a package, or
   `cargo build --release`);
2. in `target/release/` of the source checkout, in any launcher built without the `installer` feature.

A debug launcher never uses a `shin` next to itself, because a debug `shin` overflows its stack at startup.

On Android and iOS the same command line is built but handed over differently ([Android](#android), [iOS](#ios)).

## Mods

The **Mods** tab lists the folders in `<data>/mods/` (`src/mods.rs`; the player's side of the mod format is in
[modkit.md](modkit.md)). A mod is a folder laid out like the game's data (`picture/…`, `bgm/…`), whose files replace
the game's, with an optional `mod.json`:

```json
{ "name": "Blue menus", "author": "Someone", "version": "1.0", "description": "Recolours the system menu." }
```

- **Adding.** **Add folder…** copies a folder in; links (symlinks) in it are skipped, so nothing outside the folder
  is copied. **Add .zip…** unpacks an archive; if everything in it sits in one top folder (as zipping a mod's folder
  produces), that folder level is dropped. Archive paths that would leave the mod's folder are refused, and on Windows
  also names it doesn't allow (with `:` or `?`, or ending in a dot); a `\` in a path is read as a folder separator,
  because Windows' built-in zipping writes them. Android and iOS offer only
  **Add .zip…**. The mod is named after the folder or archive, copied into `mods/<name>.part/` and renamed when
  complete, and goes on top of the list, turned on.
- **Managing.** Each mod can be turned off, moved up or down, or removed. Removing asks first, deletes the mod's
  folder, and is refused while the game runs. The order and on/off state are kept in `launcher.json` (`mods`);
  folders the player puts in `mods/` by hand appear at the bottom, turned on.
- **Playing.** **Play** passes the mods that are on as `--mod`, top first. The game layers them above the language,
  the top one above the rest, so where two mods replace the same file the higher one wins; the lower mod's card says
  which mod above it replaces some of its files. The game skips a missing or unusable mod folder with a warning in
  its log (`shin/src/asset/system/locate.rs`).
- **File types.** A mod's files can be in the game's own formats or common ones in their place: `name.png` for a
  picture (`name.pic`), `name.ogg` (Ogg Opus) for a sound (`name.nxa`), and a folder `name/` of PNGs for a texture
  archive (`name.txa`) or a sprite (`name.bup`), named as `sdu` decodes them. A `text.tsv` changes lines, choices,
  chapter titles, tips, character texts, music titles and menu texts; a `script.patch` changes the story itself. See
  [modkit.md](modkit.md), Status.
- **Story mods.** A mod with a `script.patch` is made for one language's script, identified by the script's hash
  (`script_hash`). The mod card says which installed languages its patch matches. Before each start the launcher
  records the story mods in use in `story-mods.txt` beside the save; when the player presses Play and the picked save
  was last played with different story mods, the launcher asks first (`story_check`).
- **Known issue: names ending in `.part`** (seen in v1.2.8, not fixed yet). A mod added from `foo.part.zip` or from a
  folder `foo.part` is stored in `mods/foo.part/`. `order` skips such folders as unfinished copies, so the mod is
  neither listed nor played. Adding a mod named `foo` later uses the same folder for its own copy, and deletes what is
  in it first. Renaming the mod before adding it avoids both. Possible fix: `add` refuses names ending in `.part`.

## Saves

Code: `src/saves.rs`; commands in `src/lib.rs`.

- **Several saves.** The main save is `saves/SAVEDATA`; the others ("profiles") are `saves/profiles/<name>/SAVEDATA`.
  The player picks one on the Play screen (`save_profile` in `launcher.json`, absent for the main save). **New save…**
  makes an empty one, with which the game starts from the beginning; the Saves view renames or deletes the others.
  All saves share one PC settings file (`--settings`).
- **What the Saves view shows** for the picked save: its slots (the automatic one and the numbered ones, with their
  dates, read with shin-core's `SaveData`), its play time, its progress ([Progress](#progress)) and its backups.
- **Backups.** Each backup is a folder under `backups/` beside the save, named by when it was made
  (`2026-11-07 22-41-05`). The launcher makes an automatic backup (`… auto`) before every game start, and before a
  restore, an import or a received save replaces the save, but only when the save differs from the newest backup. It
  keeps the newest 10 automatic backups; backups the player makes with **Back up now** stay until deleted.
- **Restore and Import….** **Restore** puts a backup back; **Import…** takes a file, for example a `SAVEDATA` backed up
  from the Switch. Both refuse a file shin-core cannot decode and back up the current save first. They then write
  the new save to `SAVEDATA.tmp`, flush it to disk and rename it over `SAVEDATA` (`replace_file` in `src/lib.rs`).
  If any step fails, `SAVEDATA` stays as it was. Both are refused while the game the launcher started is still running, because the
  game would write its own save back over it. On Android "running" means the app's `:game`
  process is alive, in front or in the background (`android::game_running`).
- **Export…** copies the save or a backup to a file the player picks.

## Progress

The Saves view shows how far the picked save has got in the picked language (`src/progress.rs`).

- The script is cut into the scenario select's 48 pieces. The script's first 48-way jump on the scenario id
  (`jt $v0`, right after the entry point) lists where each piece starts, and every line belongs to the piece starting
  nearest before it. The launcher finds that jump by reading from the entry point to the first `jt` with 48 targets,
  not by a fixed address.
- A piece's lines read are those in the save's read set (indexed by message id − 1, as the game's `MSGSET` marks
  them). A piece's state is its persist slot (scenario + 1): locked, new, available or finished, as the scenario
  select reads it.
- Each main episode shows its share of lines read. Each other tab of the scenario select (Tea Party, ????, Tsubasa,
  Hane, Saku) shows how many of its pieces are finished. The galleries show how much of the Picture, Music and Movie
  Boxes is unlocked.
- A finished episode can show less than 100 %: the share counts every line, including branches one playthrough does
  not see.
- The pieces are cached per language.

## Title picture

Behind the launcher is the title-screen picture the picked save has reached, as on the game's title screen
(`src/progress.rs`, `ui/app.js`).

- The choice uses shin-core's `format/save/title.rs` (`TITLE_BACKGROUNDS`, `title_row` on `persist_data[0]`,
  `title_picture_path`), which the game's title screen uses too.
- The `save_title` command returns the save's row, or nothing when the save file does not exist yet (the page then
  shows the first picture).
- The `title_picture` command reads `/title/bgNN.pic` from the picked language's `patch.rom` or from `data.rom` and
  returns it as a JPEG of the requested width: 1920 px on PC, 1280 on Android and iOS, 320 for the small pictures in
  Settings.
- **Settings → Title picture** offers **Follow my save** and one small picture for each row up to the one the save
  has reached. The pick is `title_picture` in `launcher.json`; a pick past what the picked save has reached falls back
  to the save's own.
- The page looks the picture up again when the settings or the language change, after a save action (import,
  restore, a received save) and when the window comes back to the front. It keeps each decoded picture for the
  session.
- The launcher ships no game files: before setup the backdrop is a plain sky drawn in CSS.

## Moving a save to another device

**Send…** and **Receive…** in the Saves view move the picked save between two launchers on the same local network
(`src/transfer.rs`).

1. **Send…** offers the save with a 6-digit code. The offer ends when the save has been fetched, after five minutes,
   after five wrong codes, or when the player presses **Stop**.
2. On the other device, **Receive…** asks for the code and looks for senders with a UDP broadcast on port 47913.
   The query is `OCATSAVE1?`, without the code. Every sender answers with its TCP port
   (`OCATSAVE1! <port> <device>`). The receiver asks up to 6 times, half a second apart. In the first half second
   that brings any answer, it keeps every sender that answers, 8 at most (`find` in `src/transfer.rs`). Where a
   network drops broadcasts, the player can type in the address the sender shows (for example
   `192.168.1.20:52341`).
3. Over TCP the receiver sends `OCATSAVE1 <code>` to each sender it found, one after another, and stops at the first
   that answers `OK <length> <device>` followed by the save. A sender with a different code answers `NO` and counts
   the try as one of its five wrong codes, so receiving while several devices send uses up the others' tries. After
   30 seconds the receiver tries no further sender. The sender answers each receiver on its own thread, gives each 3
   seconds in all to send its code, and serves at most 8 at once, so a slow or stuck receiver blocks neither the
   others nor **Stop**. The save goes to one receiver only, and to none after **Stop**.
4. The received save must decode. The player sees its summary and confirms; it then replaces the picked save as a
   restore does (backed up first, refused while the game runs).

A sender answers every query that starts with `OCATSAVE1?` the same way, with or without a code. If it answered only
the right code, someone on the network could find the code by asking for each one in turn.

Older launchers: up to version 1.2.2, the receiver put the code in the query (`OCATSAVE1? <code>`), and a newer
sender still answers it. A 1.2.2 or older sender answers only a query with its own code, so a newer receiver does not
find it; the player types in the address the sender shows instead.

Devices name themselves only by kind: "Windows PC", "Mac", "Linux PC", "Android device" or "iPhone or iPad", never by
their host name. The receiver shows any other name it gets as "other device". On Windows the first **Send…** may make
the firewall ask whether the launcher may use the network; on iOS the system asks once for local network access
(`NSLocalNetworkUsageDescription` in `ios/Info.plist`).

**Known weakness, left as it is.** The two launchers never set up a shared secret key. The 6-digit code stops a
device from guessing its way to a save (five wrong codes end the offer), but not a device on the network that answers
the broadcast as if it were a sender. The receiver sends the code to every device that answers, so such a device
learns the code. It can then hand back a save of its own, or use the code to fetch the real sender's save before the
receiver does. An older receiver (1.2.2 or before) still broadcasts the code to the whole network. The risk of a
swapped save is small: the player sees the save's summary and must confirm it, the save it replaces is backed up
first, and a damaged or crafted save is refused (the decoder returns an error instead of panicking). A copy taken
this way is an accepted risk: a save holds only the game's progress and settings, and up to 1.2.2 anyone on the
network could take it just by listening.
The note at the top of `src/transfer.rs` names the fix if transfers ever need to work beyond a home network: a
password-authenticated key exchange (PAKE, such as SPAKE2), in which both sides prove they know the code without
sending it.

**Untested:** finding senders on iOS, where a UDP broadcast needs Apple's multicast entitlement, which a sideloaded app
does not have. Typing the sender's address works there.

## Screenshots

The game saves a screenshot when the player presses F12 (rebindable on the game's Controls screen; in the story with
touch input, also a Screenshot button in the touch bar). The game writes it as `<date> <time>.png` into the folder the
launcher passes (`--screenshot-dir`, `screenshots/` in the home), plus a 480 px wide JPEG of it in `thumbs/`. Started
without the launcher, the game puts them in `screenshots/` next to its save file.

The Screenshots view (`src/screenshots.rs`) lists the thumbnails, newest first. Tapping one shows it at full size with
**Delete**, plus:

- **Share** on Android (the share sheet, through the app's FileProvider) and iOS (the system share sheet);
- **Show in folder** on PC; on iOS it opens the folder in the Files app.

## Logs

- **PC.** Each start writes the game's output to `<data>/logs/shin.log`; the four runs before are kept as
  `shin.1.log` (the newest) to `shin.4.log` (`rotate_logs` in `src/lib.rs`). The launcher sets `RUST_LOG=warn`;
  **Settings → Debug logging** raises shin's own crates to `debug`, which is what a bug report needs.
- **Android.** The game logs at `info` to `logs/shin.log` in the home (not in the data folder) and keeps the same four
  older logs (`shin/src/phone.rs`). Debug logging writes its filter to `log-filter.txt` in the home, which the game
  reads.
- **iOS.** The game logs at `info` to `logs/shin.log` in Documents. Debug logging does not change the iOS log filter.

## Music

The **Music** section plays the game's soundtrack from the player's own game data, on every system.

**Where the tracks come from** (`src/music.rs`):

- The track list is the Music Box's, in its order, titled by the BGM table's display names, read from the selected
  language's script (`/main.snr` in its `patch.rom`, else in `data.rom`).
- Choosing a track reads `/bgm/<name>.nxa` from the same archives and returns 12 bytes (loop start, loop end and
  sample rate, little-endian `u32`; the loop in samples after the pre-skip, as the game seeks) followed by the track's
  Opus frames repackaged as Ogg Opus, not re-encoded (`shin_core::format::audio::to_ogg_opus`, shared with
  `sdu audio remux`). The page decodes it with Web Audio.
- Changing the language only renames the tracks: the audio files are the same in every language, so the playing
  track goes on.

**The player** is separate from the rest of the launcher. Its code is `ui/music.js`; `app.js` only tells it the
language (`musicPlayer.setLanguage`) and that the game is starting (`musicPlayer.gameStarted`). Its settings are its
own file, `music.json` beside `launcher.json` (`music::Settings`, through the `music_settings` and
`save_music_settings` commands). The first time `music.json` is created, it takes the crossfade an older version kept
in `launcher.json` (`music_crossfade`). The volume, shuffle and repeat are kept in the page's local storage.

**Playback rules.** The player decides how a track plays; it does not read the Music Box's play-once flag.

- Every track has loop points (the play-once songs, and many looping tracks, loop the whole file). A track goes
  through its loop as many times as **Settings → Music → Times a track loops** says (1 by default, or 2 or 3), fades
  out over the last seconds (**Fade out at the end**: off, 2, 4 by default, or 8), and the next track starts.
- Changing tracks crossfades: the playing track fades out while the next fades in, each through its own gain node,
  and a track that has finished its loops starts the next one a crossfade before its end. The length is
  **Settings → Music → Crossfade between tracks** (off, 1, 2, 3 or 5 seconds; 2 by default). From silence or a pause
  a track just starts.
- With **Keep playing when the game starts** off (the default), starting the game pauses the music.
- The seek bar shows position and length and jumps on release. Web Audio cannot move a playing source, so a seek
  restarts the decoded track at the new position, with its loop points.
- Repeat cycles through: the list (the default; it starts over after the last track, reshuffled if shuffle is on),
  one track (it loops forever), and off (the music stops after the last track). Shuffle plays the list in a random
  order that starts with the chosen track. Previous restarts the track when it is more than 3 seconds in. Playing a
  track queues the list it was chosen from: all tracks or a playlist.
- A search box filters the list by title; each track keeps its number.

**Playlists** are stored in `music.json`, each a name and the `/bgm/` file names of its tracks (the same in every
language). The picker above the search box shows all tracks or one playlist, with New, Rename and Delete (Delete asks
again). In all tracks, each row's **+** adds it to a playlist or to a new one; in a playlist, **×** removes a row and
rows can be dragged into a new order. Playlist names must differ, ignoring case.

**Phones.** Phones let sound start only during a tap, so the player creates and resumes its audio output in the tap
that picks a track, before the track has loaded (`wakeAudio`). On every system, if the player's clock has not moved 2
seconds after a track starts, it resumes the audio once more and says "The music didn't start (audio <state>). Pick
the track again." On iOS the sound goes through an `<audio>` element, so it plays on when the phone locks, and the
lock screen shows the track ([ios-port.md](ios-port.md), Music in the background).

**Layout.** Where the window is wider than 760 px and taller than 500 px, the controls and the track list sit side
by side.

## Version history

The **Version history** tab lists every release with its notes and marks the installed one (`src/history.rs`).

- The list comes from this repository's `CHANGELOG.md`, embedded at build time (its `## vX.Y.Z — date` sections), so
  it shows offline.
- The first time the tab opens, the launcher also reads this project's GitHub releases (published ones only, not
  drafts or prereleases) and adds the versions the embedded changelog does not have yet, newest first. If GitHub
  cannot be reached, the tab says so and keeps the embedded list.

## No console windows

The launcher is built for the Windows GUI subsystem, so it opens no console. `shin.exe` stays a console program for
developers; the launcher starts it with `CREATE_NO_WINDOW` (`setup::no_window`) and sends its output to the log. Every
other helper the launcher starts on Windows (PowerShell for shortcuts and clean-up) also runs with `CREATE_NO_WINDOW`.

## Moving in from %APPDATA%

Before v0.2.1 the launcher kept everything in `%APPDATA%`. The first time a launcher with a portable home starts and
the home has no `launcher.json`, it brings things in once (`home::plan` and `home::migrate`):

- it adopts the old `%APPDATA%\OpenCatbox\launcher.json`;
- it moves game data in the old default folder into `<home>\data` (a rename on the same drive; otherwise a copy that
  is read back and checked with SHA-256, then the original is deleted), with a progress screen. If space is short or
  the copy fails, the data stays where it is and `data_dir` points at it. A custom data folder stays where it is;
- it copies `SAVEDATA` and `settings.json` from `%APPDATA%\shin` to `<home>\saves` if the home has no save yet, and
  keeps the originals;
- it shows a short notice once, saying what happened.

Nothing is brought in under RecompLauncher: the data and saves in `%APPDATA%` belong to the player's own copy.

## Installing, updating, uninstalling (Windows)

A Windows release is one file, `OpenCatbox-Setup.exe`: the launcher itself, with `shin.exe` embedded (how it is built:
[`launcher/README.md`](../../launcher/README.md)). It installs for the current Windows user only, so it never asks for
administrator rights. The zip beside it in a release is for RecompLauncher ([RecompLauncher](#recomplauncher)). Code:
`src/install/windows.rs`.

### Install

Running the Setup shows the Install screen. It asks for a folder (default `%LOCALAPPDATA%\Programs\Open Catbox`, or
the folder of an earlier install; a folder the player browses to gets an `Open Catbox` folder of its own inside) and
whether to add a Start menu and a desktop shortcut. **Install** then:

1. writes `shin.exe`, then a copy of the Setup named `Open Catbox.exe`, into the folder, each first to a `.part` file
   that is then renamed over the target;
2. creates the chosen shortcuts (`Open Catbox.lnk`, through Windows' own shortcut object, so a desktop in OneDrive
   works);
3. adds Open Catbox to Installed apps: `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Open Catbox` with
   `DisplayName`, `DisplayVersion`, `Publisher` (Open Catbox Project), `DisplayIcon`, `InstallLocation`,
   `UninstallString` (`"<folder>\Open Catbox.exe" --uninstall`), `URLInfoAbout`, `EstimatedSize`, `NoModify` and
   `NoRepair`;
4. starts the installed copy and closes.

The installed copy recognises itself by its file name (`Open Catbox.exe`), never shows the Install screen, and on its
first start brings in settings, data and saves from `%APPDATA%` ([Moving in from %APPDATA%](#moving-in-from-appdata)).
Running the Setup again offers the registered folder, which reinstalls over it.

### Update

The launcher checks for a new version on start, every hour while it stays open, when its window regains focus (at most
every 10 minutes, and not once an update is offered), and when the player presses **Check for updates** in Settings,
in Version history or in the sidebar. A check reads
`https://github.com/vVKamiVv/Open-Catbox-Project/releases/latest/download/latest.json`. If it names a newer version, a
banner offers it. **Update now**:

1. downloads that version's `OpenCatbox-Setup.exe` through Tauri's updater plugin, which checks its minisign signature
   against the public key in `tauri.conf.json` and refuses a file that does not match;
2. saves it to `%TEMP%\OpenCatbox-update-<version>\`, starts it as `OpenCatbox-Setup.exe --update <install folder>`,
   and closes. (A launcher that is not installed starts the new Setup without arguments, which shows its Install
   screen.)

The new Setup opens no window. It:

1. replaces `shin.exe`, then `Open Catbox.exe`, retrying for up to a minute while the old launcher exits; data, saves
   and settings are not touched;
2. points the shortcuts that exist at the new launcher, and updates the Installed apps entry;
3. starts the new launcher and has its temporary copy deleted once it has exited.

If a file cannot be replaced (for example `shin.exe` while the game is running), the Setup starts the old launcher
with `--update-failed <reason>`, and the banner shows the reason. Because `shin.exe` is replaced first, a running game
stops the update before anything has changed. If `shin.exe` was replaced but `Open Catbox.exe` cannot be, the Setup
puts the old `shin.exe` back (or removes the new one if there was none), so the old launcher keeps the game it came
with.

### Uninstall

The player uninstalls from Installed apps (which starts `Open Catbox.exe --uninstall`) or from **Settings →
Uninstall…**. The Uninstall screen asks whether to **Also delete the game data, languages, mods, saves and
screenshots** (off by default). If ticked, `home::delete_user_data` deletes only files and folders the launcher or the
game made, so other files in a data folder of the player's own survive:

- in the data folder: `data.rom`, `languages/`, `logs/`, `.setup/`, `mods/`;
- in the saves folder: `SAVEDATA` and its temporary and backup files (`.tmp`, `.unreadable`, `.bak`, and
  `.launcher.tmp`, which only older launchers left), `backups/`, `profiles/`, `settings.json`, `settings.tmp`,
  `settings.unreadable`, `story-mods.txt`, and the numbered copies the game sets aside (`SAVEDATA.unreadable2`,
  `settings.unreadable2` and on);
- in the home: `launcher.json`, `music.json` (and their `.tmp` files), `screenshots/`.

The data and saves folders are then removed if empty. Uninstalling then removes the shortcuts and the Installed apps
entry, and the launcher closes. A hidden PowerShell then deletes `Open Catbox.exe` and `shin.exe` (a running program
cannot delete itself), the web view's data (`<home>\webview`, and Tauri's default
`%LOCALAPPDATA%\io.github.vvkamivv.opencatbox`) and the program folder if nothing else is in it. Saves are deleted
only when the box is ticked.

## Linux and macOS

The same launcher runs on Linux and macOS; only installing and updating differ (`src/install/other.rs` replaces the
Windows installer).

- **Packages:** on Linux an AppImage, a `.deb` and an `.rpm`; on macOS a `.dmg` with one app for both Apple Silicon
  and Intel. `shin` is packed beside the launcher (Tauri's `externalBin`), and `find_shin` finds it there. The
  release workflow `.github/workflows/release-unix.yml` builds them once a release is published, from
  `bundle.linux.json` and `bundle.macos.json` (passed to `tauri build --config`, so plain builds need no copy of
  `shin`).
- **Home:** never portable: an AppImage is read-only, and writing into a signed app breaks its signature. The home is
  in the user's data folder ([Data layout](#data-layout)), with the saves in `shin` next to it, where the game looks
  by default. Under RecompLauncher the home is RecompLauncher's data folder instead.
- **No Install screen and no Uninstall button:** the package installs and removes the app.
- **Updates:** Tauri's updater plugin downloads the new AppImage, package or app, checks its signature, puts it in
  place itself, and the launcher restarts. `latest.json` has entries for `linux-x86_64` (and `-appimage`, `-deb`,
  `-rpm`) and `darwin-aarch64`/`darwin-x86_64`, which the release workflow adds next to the Windows entry.
- **Movies:** the `.deb` and `.rpm` depend on GStreamer and recommend its H.264 plugin (`gstreamer1.0-libav`,
  `gstreamer1-plugin-openh264`); see [linux-macos-port.md](linux-macos-port.md).
- **The AppImage's folders:** its `AppRun` puts them in `LD_LIBRARY_PATH`, `PATH`, `GTK_PATH` and more, for itself and
  every program started from it. The system's programs then load the packed, older libraries and stop: Arch's ffmpeg
  with an "undefined symbol" in libcurl (from the packed libnghttp2), `gio open` in the same way. So the launcher takes
  them back out (`leave_appimage`) for the game and for the browser. On Linux, links go through its own command,
  `open_link`, because the opener plugin would start the browser with them.
- **The AppImage's GStreamer:** the packed one (Ubuntu 22.04's 1.20) cannot load a newer system's plugins, where the
  H.264 decoder is. The game finds the packed libraries by its run path (`$ORIGIN/../lib`), so `start_game` puts the
  system's library folder in `LD_LIBRARY_PATH` when GStreamer is installed there, and the game uses that one, as it does
  with the `.deb` and `.rpm`. Without it, the system's ffmpeg decodes the movies.
- **No packed libxkbcommon:** `release-unix.yml` takes it out of the AppImage. On X11 the game loads
  `libxkbcommon-x11`, which only the system has; with an older libxkbcommon next to it, it stops at
  `xkb_context_ref: Assertion 'ctx->refcnt' failed`. The `.deb` recommends `libxkbcommon-x11-0` and
  the `.rpm` `libxkbcommon-x11`. A hard dependency could stop the updater, which installs with `dpkg -i` or `rpm -U`.
- **WebKitGTK:** on Linux the launcher sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` (unless already set), because the
  DMA-BUF renderer leaves the window blank on NVIDIA drivers, virtual machines and WSL.
- **macOS signing:** ad hoc only. macOS blocks the first start once; the player allows it in System Settings →
  Privacy & Security → Open Anyway (the project README tells players this).

## Android

On Android the launcher and the game are one app: the launcher is its main screen, and the game a second activity in
its own process (`launcher/gen/android`, `GameActivity.kt`). How the port was built and checked is in
[android-port.md](android-port.md).

- **Home:** the app's external files folder (`Android/data/io.github.vvkamivv.opencatbox/files`), laid out as a
  portable home (`data/`, `saves/`, `logs/`). Android deletes it when the app is uninstalled, saves included, so the
  launcher warns before setup that the data takes about 11 GB and that uninstalling deletes it.
- **Picked files:** Android's file picker returns `content://` links. `content_path` in `src/android.rs` opens them
  through Android's ContentResolver; setup's dumps and keys, a mod's `.zip`, and a save to import or export are read
  and written through the picker's file descriptor (`open_picked`, `create_picked` in `src/lib.rs`).
- **Play** writes the game's command line (the same as on PC) to `launch.txt` in the home, one argument per line,
  and Debug logging's filter to `log-filter.txt`, then starts the game's activity, which reads both. When
  RecompLauncher opened the app, it also writes RecompLauncher's achievements channel to `rl-session.txt`
  ([RecompLauncher](#recomplauncher)).
- **Graphics** (Settings → Troubleshooting, only on Android): Automatic, OpenGL ES or Vulkan. It is kept in
  `graphics.txt` in the home, not in `launcher.json`; Automatic removes the file. The game writes `gl` there itself when
  Vulkan fails ([android-port.md](android-port.md)).
- **Hidden on Android:** folder buttons (show, move, pick), Fullscreen, the Install screen and Uninstall.
- **Updates:** the launcher lists this project's GitHub releases at start and while it stays open. When the newest
  release is not the installed version, **Update now** opens that release's `OpenCatbox.apk` in the browser, and
  Android's installer puts it over the old app, keeping the data (why it works this way: [`launcher/README.md`](../../launcher/README.md#updates-on-android)).
  The check is off when RecompLauncher opened the app, because RecompLauncher updates the APK.
- **Packages:** `OpenCatbox.apk`, built and signed by `.github/workflows/release-android.yml` once a release is
  published (`android/build-apk.ps1`).
- **Small screens:** below 760 px of width or 500 px of height, the menu becomes a strip across the top that scrolls
  sideways, without the name and footer; the Play section drops its tagline, and the open section takes the rest of
  the screen. Held sideways (500 px of height or less), the Play section also drops its message window and Play stays
  pinned at the bottom of the scrolling column (`style.css`). iOS uses the same rules.

## iOS

On iOS the launcher has no Tauri and no process of its own. The game's app (`shin/src/ios.rs`) shows the launcher's
page in a web view and runs its commands, the same ones as elsewhere, through `src/ios.rs` and `ui/ios-bridge.js`
(which stands in for `window.__TAURI__`). How the port was built is in [ios-port.md](ios-port.md).

- **Home:** the app's Documents folder, which the Files app shows, laid out as on Android (`data/`, `saves/`,
  `logs/`).
- **Picked files:** the system's document picker; a dump is used where it is, not copied.
- **Play** starts the game in the same app, in the launcher's place; the title screen's Exit brings the launcher
  back.
- **Layout and hidden controls** are as on Android (the page gets the `android` class), except that **Show folder**
  opens the folder in the Files app.
- **Music:** plays on when the phone locks, with the track and its buttons on the lock screen ([Music](#music)).
- **Updates:** AltStore or SideStore update the app from the release's `altstore.json`, so the launcher's own update
  check is off.
- **Packages:** `OpenCatbox.ipa`, unsigned, built by `.github/workflows/ios.yml` once a release is published.

## RecompLauncher

[RecompLauncher](https://recomplauncher.com) is a third-party program that installs and updates ports from their
GitHub releases and sets them up from the player's own copy. It reads `recomplauncher.json` from the release download
(source: `launcher/recomplauncher.json`). The launcher's side is `src/recomp.rs`, on Windows, Linux and macOS. When
the launcher is started any other way, none of this applies.

### How RecompLauncher starts the launcher

RecompLauncher sets `RECOMPLAUNCHER=1` and `RECOMPLAUNCHER_DATA`, a data folder of the game's own
(`<install>/recompdata`). The launcher then (`home.rs`, `Home.managed`):

- uses that folder as the home on every system, laid out as a portable home: `launcher.json`, `data/`, `saves/`
  (`SAVEDATA`, `settings.json`), `screenshots/`, `webview/`;
- brings nothing in from `%APPDATA%`, because the data and saves there belong to the player's own copy;
- turns off the updater, installing and uninstalling: the commands refuse (`src/lib.rs`). If the window opens, Check
  for updates is hidden and Settings says "RecompLauncher keeps Open Catbox up to date.";
- keeps the data folder where RecompLauncher put it, because RecompLauncher's `done` check and folder links point
  into `RECOMPLAUNCHER_DATA`. Moving it (`move_data_dir`) and using an existing game folder where it is
  (`use_game_folder` without copying) are refused with "RecompLauncher keeps the game data in its own folder.", and
  **Move…** and **Use it where it is** are hidden. **Copy it here** still works, because it copies into the data
  folder.

With `RECOMPLAUNCHER=1` but no `RECOMPLAUNCHER_DATA`, the home stays the usual one; the rest still applies.

### The two windowless command lines

`recomp::run` checks the command line first thing in `run` (`src/lib.rs`). Any other command line opens the window.

**`--prepare --game=<NSP, XCI or .nup> [--update=<1.0.3 NSP>] [--prod-keys=<file>] [--title-keys=<file>]
[--translation=en|enx]...`** is RecompLauncher's setup step:

1. It deletes what an interrupted run left: `<data>/.setup`, `languages/<id>.zip.part` and `languages/<id>.new`
   (RecompLauncher ends the whole process tree when the player cancels).
2. It runs the setup screen's setup (`setup.rs`) when `data.rom` is missing, or when Japanese is not set up yet and
   either `--update` is given or the game file holds the update. Once the game is unpacked, later runs need no copy,
   except to add Japanese: that is unpacked from the game and the update together, so an update without the game
   prints `wrong-input game …` and "Choose your copy of the game again to add Japanese."
3. It downloads each `--translation`, or updates it when a newer release is out. Offline, the installed one stays.
4. It prints `progress <0 to 1> <text>` lines throughout, setup's warnings as plain lines, and
   `wrong-input <input> <reason>` when one of the player's files is wrong (`game`, `update`, `prod` or `title`).
   A missing `prod.keys` for an NSP or XCI maps to `prod`; errors while reading the game file, including an update
   inside it, and a damaged `.nup` map to `game`.
5. It ends with `progress 1 Ready`, or `progress 1 Already built` when nothing changed, and exits with 0. On failure,
   including when no language is set up at the end, it prints the reason last and exits with 1.

**`--play [--lang=<id>] [--fullscreen]`** starts the game the way the Play button does (`launch_with`, with
`launcher.json`'s save, mods and Debug logging), waits for it and exits with the game's exit code.

- The language is the first of these that is installed: `--lang`, the last one played, then `en`, `enx`, `ja`, `zh`.
- The game runs fullscreen with `--fullscreen`, or in RecompLauncher's Big Picture mode
  (`RECOMPLAUNCHER_MODE=bigpicture`).
- RecompLauncher's Stop ends only the process it started, so the game must end with the launcher. On Windows the game
  is put in a job object that closes it when the launcher ends (`end_with_launcher`). On Linux and macOS the game
  replaces the launcher's process (`exec`), after the story record and `launcher.json` are written.
- Button prompts set to Auto start in the style of the controller RecompLauncher names (`RECOMPLAUNCHER_PAD`, `xbox`
  or `playstation`; `shin/src/ui/prompts.rs`) until a pad is used. A pad of unknown make gets that style too.
- Exit code 2: the game or a language is not set up (no `data.rom`, or no language installed). RecompLauncher's
  message for code 2 tells the player to set the game up again. Any other error starting the game (`shin` missing, or
  it cannot start) exits with 1, with the reason on stderr.

### Achievements

The launcher starts the game with its own environment, so the game sees RecompLauncher's `RL_SESSION` and reports
the PS4 version's trophies to it as achievements: see [achievements.md](achievements.md).

### On Android

RecompLauncher's Android app (from 0.95 Beta 1) installs a game's APK and opens it with the string extras
`RECOMPLAUNCHER` = `1` and `RL_SESSION` = `tcp:<port>:<key>`, its achievements channel.

- `MainActivity.kt` copies both extras into the launcher's environment, in `onCreate` and again in `onNewIntent`.
- With `RECOMPLAUNCHER=1` the home is still the app's folder, but `Home.managed` is set, so the update notice is off
  (RecompLauncher updates the APK).
- On Play, `start_game` writes `RL_SESSION` to `rl-session.txt` in the home for the game's process, which reads it once
  and removes it ([achievements.md](achievements.md)).
- There is no `--prepare` or `--play` on Android: the player sets the game up in the app, and RecompLauncher offers the
  player's copies in Android's file picker, which setup already uses.
- RecompLauncher opens only games its Android catalog lists, matching the package name and the signing certificate.
  If the catalog stops listing Open Catbox, RecompLauncher on Android can no longer open it.

### Where the data lives

In `RECOMPLAUNCHER_DATA` (`{data}` in `recomplauncher.json`): the game data in `{data}/data` (`data.rom`,
`languages/`, `logs/`), the saves and the game's `settings.json` in `{data}/saves`, the screenshots in
`{data}/screenshots`.

### What `recomplauncher.json` declares

Format 1; [schema](https://recomplauncher.com/schema/recomplauncher.json).

- `inputs`: the game (`game`: a `.nup`, an `.xci` or an `.nsp`), the 1.0.3 update NSP (`update`, optional, needed only
  for Japanese), and the player's `prod.keys` (`prod`) and `title.keys` (`title`, optional: needed only for an NSP with
  a personalised ticket, which setup's error says). Each format's `requires` lists the other inputs RecompLauncher
  shows for it: a `.nup` needs nothing more (it holds its own update, if any), an XCI the update and `prod.keys`, an NSP
  those and `title.keys`, and an update NSP `title.keys`.
- `check.ids` on the game input lists the game's title ID and the update's (`01006A300BA2C000`, `01006A300BA2C800`).
  When the player picks a copy of another game, RecompLauncher refuses it. For an NSP, RecompLauncher reads the title
  ID from the names of its tickets; if there are several (the game merged with its update), it takes the game's own
  ID, the one ending in 000; if there are none, it reads the `[0100…]` in the file name. For an XCI or a `.nup`, it
  reads only the file name. RecompLauncher accepts a copy whose ID it can't read. (RecompLauncher's code as of commit
  469b7a56, 2026-12-11.)
- `prepare`: the setup step above. It counts as done when `{data}/data/data.rom` exists, and `keeps_copy` says it can
  run again without the player's copy. Its two options are the translations, Catbox English (on by default) and
  Catbox X (off), which add `--translation=en` and `--translation=enx`.
- `start`: the same program with `--play`. Both `prepare` and `start` try `Open Catbox.exe`, `Open Catbox.app`,
  `OpenCatbox-x86_64.AppImage`, then `AppRun`.
- `settings`, on the game's page in RecompLauncher: a Language choice (Last played, which passes no argument so
  `--play` picks as above; or `--lang=en`, `enx` or `ja`) and the game's own `settings.json` options
  (`shin/src/port_settings.rs`): window mode, V-Sync, frame cap, supersampling, button prompts, confirm button and
  Discord status, with the game's defaults.
- `handles_discord_presence`: `true`, because the game sends its own Discord status (`shin/src/discord.rs`).
  RecompLauncher then shows none of its own while the game runs; without the field, players saw both. With the game's
  Discord status turned off, neither shows. RecompLauncher reads the field from the installed release,
  since its v0.95.0-beta.3; older versions skip it and still show their own status.
- `saves`: `{data}/saves`, which RecompLauncher backs up.
- `folders` (game data, logs, saves, screenshots), an "Open screenshots" action, the message for exit code 2, and
  `system`: oldest supported systems and graphics APIs (Windows 10 / Direct3D 12 feature level 11_0, Linux glibc 2.35 /
  Vulkan 1.1, macOS 11 / Metal 2), per-system and shared minimum/recommended PC requirements (4 GB / 8 GB RAM, 12 GB /
  14 GB storage), and notes.

### Release files for RecompLauncher

RecompLauncher runs no installers, so each release also has downloads with `recomplauncher.json` inside:

- `OpenCatbox-<version>-windows-x64.zip`, from `launcher/scripts/release.ps1` (listed in `SHA256SUMS.txt`):
  `Open Catbox.exe`, `shin.exe` and `recomplauncher.json`. Unzipped by hand, it is a portable copy: its home is its
  own folder, as an installed copy's is.
- `OpenCatbox-<version>-linux-x86_64.tar.gz`, from `.github/workflows/release-unix.yml`: the AppImage unpacked, with
  `AppRun` and `recomplauncher.json` at the top.
- `OpenCatbox-<version>-macos-arm64.zip`, from the same workflow: `Open Catbox.app` with `recomplauncher.json` beside
  it. The app is universal; the name says Apple Silicon, the Macs RecompLauncher runs on.
- `OpenCatbox-<version>-linux-x86_64.AppImage`: the AppImage again, under the name RecompLauncher's standard asks
  for. The updater, the website and older links keep using `OpenCatbox-x86_64.AppImage`, and the website's list of
  older versions leaves this copy out.
- The AppImage itself has `recomplauncher.json` at its root: the workflow unpacks it, adds the file, packs it again
  with appimagetool 1.9.1 (checksum pinned) and the image's own runtime, and signs it again for the updater.
- Before a release, the workflow can be run by hand with `dry_run` for any branch. It builds the Linux and macOS files
  and keeps them as the run's artifacts, uploading nothing, so they can be tried in RecompLauncher first.

### Known limits

- XCI reading is tested only on built test files, not on a real XCI of the game.
- No verified-dump checksums: `dumps` (the CRC32s of known good copies) is left out, because none has been verified.
  RecompLauncher's verified badge needs them, so it doesn't show. `check.ids` only makes sure that the copy is this game.
- The Mac zip's app is only ad hoc signed, like the `.dmg`'s.
- Linux and macOS are not yet tested under RecompLauncher itself.
- Android is not yet tested with RecompLauncher itself: the extras, `rl-session.txt` and the TCP channel were tested
  in an Android emulator against a stand-in for RecompLauncher's end of the channel.
- The key inputs are `.keys` file inputs with role `key`, which RecompLauncher requires since 0.95 Beta 1.
  RecompLauncher 0.90 Beta 70 and older want the old form (`"shared": "switch.prod-keys"`, no formats, and `requires`
  naming only keys) and reject this file.
- Tested on Windows with RecompLauncher 0.95 Beta 1 (build `7fdecf5`): the Developer tab's check, setup from an NSP
  and the update and from a real `.nup`, settings written to `settings.json`, Play in English and Japanese, Stop
  closing the game within a second, the save backup, and the title ID check (an XCI named with another game's ID is
  refused). Achievements were not tested: RecompLauncher opens `RL_SESSION` only for a signed-in account and a listed
  game with an achievement list.
- A `.nup` packed from hactool 1.4.0's output holds a bad `patch.rom`: hactool unpacks the update's RomFS wrongly with
  `--basenca` (same sizes, other bytes). Setup then warns "The update's patch.rom is not the known 1.0.3 one" and
  continues. A `.nup` packed with the [NUP tool](https://github.com/a55uka/nup) (`nup pack`) from the NSPs is correct.

## Design

The page is in `launcher/ui/`: `index.html`, `style.css` (fonts and colours as CSS variables at the top, then
commented sections: base, layout, components, screens, motion, phones, Chinese), `i18n.js` (the texts,
[The launcher's own language](#the-launchers-own-language)), `app.js` and `music.js`.

- **Look.** Maroon and gold over the save's title picture, or a plain CSS sky before setup ([Title picture](#title-picture)).
- **Sidebar.** A dark sidebar on the left holds the name, OpenCatbox in Cinzel ("Open" in blue, "Catbox" in red), the
  nine sections numbered 01 to 09 (Play, Music, Languages, Saves, Screenshots, Mods, Settings, Version history, About;
  the open one on a maroon bar with a gold edge), and at the bottom the version and Check for updates.
- **Panels.** Each section is a panel with a gold frame, its title under a small Roman-numeral line
  ("IV · The ledger").
- **Play.** The title picture with うみねこのなく頃に咲 down the right (Shippori Mincho B1), the line "Without love, it
  cannot be seen.", and a message window in which OpenCatbox says how far the chosen save is, beside a card with the
  language, the save and Play (Enter also plays). The Play page sits at the bottom of the window (`safe flex-end`, so
  a window too short for it still scrolls to its top).
- **Narrow windows.** The window's minimum size is 1100 × 680 (`tauri.conf.json`). Below 1280 px of width the card
  wraps under the message window; when such a window is also at most 900 px tall, the big line is hidden and Play
  stays pinned at the bottom while the rest scrolls. At 1100 px of width or less the vertical title hides and the right
  padding narrows from 80 px to 40 px. Phones: see [Android](#android), Small screens.
- **Music** has the player on the left (a disc, the controls, the playlists) and the soundtrack on the right.
- **Saves** has the save file, its slots as cards, Back up now, Export, Import and the story progress on the left, and
  sending to another device (red Send, blue Receive) and the list of backups on the right.

**The project website** (`site/`, `site/style.css`) uses the same maroon and gold on a faint gold checkerboard, in
Cinzel, Cormorant Garamond and Shippori Mincho B1 (the launcher's fonts from `launcher/ui/fonts`; Shippori is cut to
the letters it uses with fontTools' subsetter). The homepage has a link to the latest release's changes, the
headline and a download button (for the visitor's system, with the latest version and its size when the release has
it), a screenshot in a gold frame with the game's message window under it, then four numbered features: the likeness
to the original in red truth, the extras marked with golden butterflies, the touch buttons and swipes, and the
launcher speaking in a message window. Getting started is "The Epitaph" in four twilights. Downloads, Modding,
Credits and Changelog share the header, the boxes with cut corners and the footer. The Changelog page
(`changelog.html`) reads `CHANGELOG.md` and shows each release in its own box, newest first, without Unreleased;
`changelog.html#v1.2.0` jumps to one. `.github/workflows/pages.yml` publishes the site with `CHANGELOG.md` and the
launcher's fonts and icon.

- **Touch buttons on the homepage.** Drawn by `style.css` over a screenshot, for a phone (20:9) or a tablet (4:3), with
  the sizes and places of `shin/src/ui/touch_bar.rs`. Change both together.
- **Effects.** `site/effects.js` draws the butterflies, the red strokes and the parts that open as they are reached.
  Each page's head sets the class `motion` unless the visitor asks for reduced motion; without it, or without the
  script, every page stands complete. Only `.fx`, which the script sets, hides anything until it is reached.

**Icons.** A blue O and a red C in Cinzel on dark maroon, drawn by `launcher/make-icons.py`
(`python launcher/make-icons.py`, needs Pillow, fontTools and brotli). It writes every system's sizes to
`launcher/icons/`, `ios/Assets.xcassets/` and `launcher/gen/android/app/src/main/res/mipmap-*`, and the README's name
picture, `site/name.png`.
