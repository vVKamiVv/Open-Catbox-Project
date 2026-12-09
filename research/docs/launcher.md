# The launcher, step by step

The Open Catbox launcher (`launcher/`) turns your own Switch dump into the files the port reads, downloads the
English translations from their authors, and starts the game. This page explains what it does and why, for players
who want to know what happens to their files and for contributors who want to work on it. Build instructions are in
[`launcher/README.md`](../../launcher/README.md).

## What setup asks for

| File | Needed | Why |
| --- | --- | --- |
| The game (`01006A300BA2C000`): an NSP, an XCI or a `.nup` | yes | holds `data.rom`, all of the game's assets |
| 1.0.3 update NSP (`01006A300BA2C800`) | only for Japanese, unless the game file holds it | holds the 1.0.3 executable (`main`) and the 1.0.3 Japanese script fixes (`patch.rom`) |
| `prod.keys` | for an NSP or XCI | your console's keys (for example from Lockpick_RCM), to decrypt them |
| `title.keys` | only for personalised tickets | the title key, when an NSP's ticket is tied to one console |

The game file is told apart by its contents, not its name: `PFS0` at the start is an NSP, a gamecard header (`HEAD`
at 0x100, or 0x1100 when the dump kept the key area in front) an XCI, `NUP\x01` a `.nup`. A merged NSP or XCI and a
`.nup` can hold the update too; it is used when no update is picked on its own. Compressed dumps (`.nsz`, `.xcz`)
are refused with a message to decompress them first.

The English translations bring their own `main` and `patch.rom`, so the update is only needed for Japanese. Setup
recognises a swapped file (the update chosen as the base game, or another title) and says so. On the setup screen,
picking a `.nup` hides the update and key rows, and an XCI shows `title.keys` only once an update NSP is picked.

## What is extracted, and how it is checked

| File | From | Size | SHA-256 |
| --- | --- | --- | --- |
| `data.rom` | base game, RomFS | 11,086,969,856 bytes | `6d90eb0bacacf769a7e4634407622b047acd711c47debb28136d7bab3fd0e591` |
| `main` | update, ExeFS | | `4670d3404cca2ed30d8bd1dfac243f8d50082c7ebea1e0ef4c6fe7ae01a646f3` |
| `patch.rom` | update, RomFS (patched over the base) | 26,515,456 bytes | `4c82e74e13fe13e974545211b332c93f73d10a7f63ddcd461db73f47e341fcd8` |

Each file is hashed while it is written. A different hash is a warning, not an error: the game may still run, but
that dump is untested. A `.nup` records each file's SHA-256 itself; a file that doesn't match it is an error ("The
game file is damaged"). Everything is written to `<data>\.setup` first and only moved into place when all of it
succeeded; the folder is deleted afterwards, on failure too. Once the game file is read, setup checks that the data
folder has the size of `data.rom` plus 1 GB free.

**Use an existing game folder** skips extraction: pick a folder with a `data.rom`, which is hash-checked with a
progress bar (an unknown hash only warns), then choose **Copy it here** (into the home's data folder) or **Use it where
it is** (saved as `data_dir`).

## How extraction works

Setup is native Rust (`launcher/src/setup.rs` and `launcher/src/nx/`); no external tool is downloaded or started.
Files are read on demand through one `Storage` trait, so the multi-gigabyte dump is streamed, never loaded whole.
The formats follow switchbrew.org (NCA, PFS0, HFS0, Gamecard, RomFS, Ticket).

1. **NSP (PFS0) or XCI (HFS0).** An NSP is a PFS0 archive: a file table followed by the files. Setup lists its NCAs
   and its tickets (`.tik`). An XCI is a gamecard image: its header gives the offset of a root HFS0 (a PFS0 with
   0x40-byte entries) at 0x130, whose `secure` partition is another HFS0 with the game's NCAs. The `update`
   partition holds only firmware and is not read. A trimmed XCI only lacks the padding at the end.
2. **NCA header.** Each NCA starts with a 0xC00-byte header encrypted with AES-128-XTS using `header_key`, with
   0x200-byte sectors whose tweak is the sector number as a big-endian 128-bit value (unlike standard XTS). The
   decrypted header gives the content type (program NCAs are the ones setup wants), the title ID, the rights ID,
   the section table and the four section headers. An update's program NCA carries the base title ID too, so
   setup tells the two apart by the RomFS: the base game's is plain, the update's is a BKTR patch (step 6).
3. **Title key.** When the NCA has a rights ID, its key is the title key: from the dump's common ticket with that
   rights ID, or from `title.keys` if the ticket is personalised. It is decrypted with `titlekek_XX`, where `XX` is
   the NCA's key generation. Without a rights ID (a cartridge's NCAs have none), the key comes from the NCA's key
   area, decrypted with `key_area_key_*_XX`.
4. **Sections (AES-CTR).** Each section header is checked against its SHA-256 in the NCA header, then the section
   is decrypted with AES-128-CTR: the upper 8 bytes of the counter come from the section header, the lower 8 are the
   byte offset in the NCA divided by 16.
5. **ExeFS and RomFS.** The ExeFS is another PFS0, which holds `main`. The RomFS section starts with an IVFC hash
   tree whose last level is the RomFS itself; its file table gives the offset and size of `data.rom` or
   `patch.rom` in the root directory.
6. **The update's RomFS (BKTR).** The update does not contain a full RomFS: it is a patch over the base game's
   RomFS section, described by two bucket-tree tables in its section header.
   - *IndirectStorage* maps each range of the patched RomFS either to the base RomFS section or to the update's
     own data.
   - *AesCtrEx* splits the update's data into ranges, each encrypted with its own counter generation (it replaces
     the lower half of the counter's upper 8 bytes) or not encrypted at all.

   Reading through both gives the 1.0.3 RomFS, from which `patch.rom` is copied like any other file.

**`.nup`** ([format](https://github.com/a55uka/nup/blob/main/SPEC.md), `launcher/src/nx/nup.rs`) is a community
format of files already decrypted and unpacked, so it needs no keys. It holds packages (base game, updates, DLC),
each with `exefs/` and `romfs/` file trees; an update's tree is the whole patched RomFS. Setup checks the header and
the table of contents against its SHA-256 before trusting it, and every file's place inside the file. It takes
`romfs/data.rom` from the base package, and `exefs/main` and `romfs/patch.rom` from an update package (the one whose
`main` is the known 1.0.3 build, else the newest). Files are stored raw or as one zstd frame each. A `.nup` and an
update NSP can't be combined: the NSP's RomFS is a patch over the base RomFS image, which a `.nup` doesn't have.

## Privacy

- Your dump and keys never leave your computer or device. Setup reads them in place and only writes the extracted game
  files into the data folder.
- Keys are never written to disk, logged or shown: error messages name a missing key, never its value, and any
  run of 32 or more hex digits is replaced with `<redacted>` before an error reaches the window.
- Nothing is uploaded. The launcher's only network traffic is reading the translations' GitHub releases and
  downloading them, when you ask, checking this project's latest release for a launcher update (on start, while it
  stays open, and from its buttons; on Android by listing the releases; never on iOS), listing this project's
  releases when the Version history tab is first opened, and, only when you send or receive a save, the save itself
  between two devices on your local network (below).

## Data layout

Everything lives in the launcher's own folder, the **home**: the install folder when it is writable, otherwise (and
for builds from source) `%APPDATA%\OpenCatbox`. Under RecompLauncher it is the data folder RecompLauncher gives the
game ([RecompLauncher](#recomplauncher) below).

```
<home>/
  Open Catbox.exe, shin.exe
  launcher.json              the launcher's settings
  music.json                 the music player's settings and playlists
  data/                      the game data (below); data_dir in launcher.json can point elsewhere
  saves/SAVEDATA             the main save, and settings.json (the PC settings, shared by all saves)
  saves/backups/<time>/      the save manager's backups of SAVEDATA (`… auto` for the automatic ones)
  saves/profiles/<name>/     the other saves, each a SAVEDATA with its own backups/
  screenshots/               the game's screenshots, with thumbs/ (below)
  webview/                   the window's WebView2 data
```

With the home in `%APPDATA%`, the saves stay in `%APPDATA%\shin`, as before. The data folder can be moved in
Settings (to an empty folder).

```
data/
  data.rom                   the base game
  languages/
    en/                      Catbox English
      patch.rom
      exefs/main, <build id>.ips
      version.txt            installed release tag
    enx/                     Catbox X, same layout
    ja/                      from the 1.0.3 update
      patch.rom              the 1.0.3 Japanese script fixes
      exefs/main             (no .ips)
      version.txt            "1.0.3"
  mods/<name>/               the installed mods (below), each laid out like the game's data
  logs/shin.log              output of the last game run (shin.1.log to shin.4.log: the runs before)
```

## Languages

The English translations are never bundled; they are downloaded from their authors when you choose them.

- The launcher asks the GitHub releases API for the latest release of
  [andOlga/umineko-catbox-english](https://github.com/andOlga/umineko-catbox-english) or
  [Foxdear/umineko-catbox-X-english](https://github.com/Foxdear/umineko-catbox-X-english) and downloads its
  `patch_atmos.zip` (the Atmosphère layout). The download size is checked against the release.
- Only three things are kept: `romfs/patch.rom`, `exefs/main` and the `exefs_patches/*/<build id>.ips` files.
  Archive entry names are not trusted: files are only ever written under these fixed names. The language is
  unpacked into a staging folder and swapped in when complete, with the release tag in `version.txt`.
- **Check for updates** compares each installed tag with the latest release and offers **Update**.
- andOlga's README allows mirroring its downloads as long as they link back to the canonical page,
  <https://github.com/andOlga/umineko-catbox-english>; the launcher downloads straight from there, and anything
  this project offers of it links back to that page.
- **Catbox X** is Foxdear's revision of Catbox English, currently up to Episode 7, and comes only from its author's
  releases.
- **Japanese** is not downloaded: it comes from the 1.0.3 update in your own dump (see setup above).

## Starting the game

The launcher runs, from `shin.exe`'s own folder:

```
shin.exe --assets-dir <data> --patch-dir <data>\languages\<lang> --exefs <data>\languages\<lang>\exefs --savedata <the picked save> --settings <home>\saves\settings.json --screenshot-dir <home>\screenshots [--fullscreen] [--mod <data>\mods\<name> ...]
```

`--fullscreen` is added when the launcher's Fullscreen setting is on: the game then starts in borderless fullscreen
for that run (F11 still toggles it, and the game's own Advanced tab is left as it was). How the game uses these folders is
in [engine-internals.md](engine-internals.md) §20. `shin.exe` is looked for next to the launcher (where installing
puts it), then, in builds from source, in `target\release\` of the checkout.

## Mods

Mods came in v0.4.0 ([modkit.md](modkit.md)). The **Mods** tab lists the folders in `data\mods\`. A mod is a folder
laid out like the game's data (`picture\…`, `bgm\…`), whose files replace the game's, with an optional `mod.json`:

```json
{ "name": "Blue menus", "author": "Someone", "version": "1.0", "description": "Recolours the system menu." }
```

- **Add folder…** copies a folder in; **Add .zip…** unpacks an archive, dropping a single folder that holds
  everything (as zipping a mod's folder makes). Archive paths that would leave the mod's folder are refused; a `\`
  in them is read as a folder separator, as Windows' own zipping writes them. On Android and iOS only **Add .zip…** is
  offered. The mod is named after the folder or archive, copied into a staging folder and moved in when complete,
  and goes on top, turned on.
- Each mod can be turned off, moved up or down, or removed (its folder is deleted, after asking; not while the game
  runs). The order and the on/off are kept in `launcher.json` (`mods`); folders put in `mods\` by hand appear at the
  bottom, turned on.
- **Play** passes the mods turned on as `--mod`, top first. The game layers them above the language, the top one
  above the rest, so where two replace the same file the higher one wins; a mod covered that way says which mod
  above it replaces some of its files. A missing folder is skipped with a warning in the log.
- A mod's files can be the game's own formats or common ones in their place: `name.png` for a picture
  (`name.pic`), `name.ogg` (Ogg Opus) for a sound (`name.nxa`), and a folder `name\` of PNGs for a texture archive
  (`name.txa`) or a sprite (`name.bup`), named as `sdu` decodes them; and a `text.tsv` changes lines, choices,
  chapter titles, tips, character texts, music titles and menu texts, and a `script.patch` changes the story itself. A
  mod card says which installed languages its story patch was made for, and Play asks first when the picked save was
  last played with other story mods (`story-mods.txt` beside it). See [modkit.md](modkit.md), Status.
- Code: `launcher/src/mods.rs`; the game side in `shin/src/asset/system/locate.rs`.

## Settings and logs

- Settings are stored in `<home>\launcher.json`: the last language, fullscreen, debug logging, an optional `data_dir`
  (absolute, or relative to the home), the picked save (`save_profile`), the mods' order and on/off (`mods`), the
  title picture picked in Settings (`title_picture`, none to follow the save) and `migrated_from` after the one-time
  move below.
- **Saves** (`src/saves.rs`): several saves can be kept, one picked on the Play screen (`save_profile` in
  launcher.json, none for the main one); **New save…** makes an empty one, with which the game starts from the
  beginning, and the Saves view renames or deletes the others. Each is its own `SAVEDATA`; the PC settings stay one
  file for all of them (shin's `--settings`). For the picked save, the Saves view shows its slots (the automatic one and the numbered ones, with their dates, read with
  shin-core's `SaveData`) and play time, and its backups, each a folder under `saves/backups` named by when it was
  made. A backup is made before every start of the game when the save changed since the newest backup; the newest 10
  of those automatic ones are kept, the player's own (**Back up now**) until deleted. **Restore** and **Import…** (for
  example a `SAVEDATA` backed up from the Switch) first back up the current save, refuse a file shin-core cannot decode,
  and write through a temporary file renamed over the save; both are refused while the game the launcher started is
  still running, since it would write its own save back (on Android: while the app's `:game` process is alive, in
  front or in the background, which `android::game_running` asks Android). **Export…** copies the save or a backup
  to a file.
- **Progress** (`src/progress.rs`): the Saves view also shows how far the picked save has got in the picked language.
  The script is cut into the scenario select's 48 pieces: its first 48-way jump on the scenario id (`jt $v0` right
  after the entry point, `0x9cb9d` in 1.0.3) lists where each starts, and every line belongs to the piece starting
  nearest before it. A piece's lines read are those in the save's read set (message id − 1, as MSGSET marks them);
  its state is its persist slot (scenario + 1: locked, new, available, finished), as on the scenario select. Each
  main episode is shown with its share of lines read, each other tab (Tea Party, ????, Tsubasa, Hane, Saku; names
  from the scenario select's pictures) with how many of its pieces are finished, and the galleries with what is
  unlocked of what the Picture, Music and Movie Boxes list. A finished episode can show less than 100 %: the share
  counts every line, including branches one playthrough does not see. The pieces are cached per language.
- **Title picture** (`src/progress.rs`, `ui/app.js`): behind the launcher is the title-screen picture the picked save
  has reached, as on the game's title screen. The choice is shin-core's `format/save/title.rs` (`TITLE_BACKGROUNDS`,
  `title_row` on `persist_data[0]`, `title_picture_path`), which the game's title screen uses too. `title_reached` (the
  `save_title` command) gives the save's row, none when the save file does not exist yet (the page then shows the
  first); `title_picture` (the command of the same name) reads `/title/bgNN.pic` from the picked language's `patch.rom`
  or `data.rom` and returns it as a JPEG of the width asked (1920 px, 1280 on Android and iOS, 320 for the small ones in
  Settings). Nothing of the game is in the launcher: before setup the backdrop is a plain sky drawn in CSS. **Settings →
  Title picture** offers **Follow my save** and one small picture for each row up to the one the save has reached; the
  pick is `title_picture` in launcher.json, and a pick past what the picked save has reached falls back to the save's
  own. The picture is looked up again when the settings or the language change, after a save action (import, restore, a
  received save) and when the window comes back to the front; each decoded picture is kept for the session.
- **Moving a save to another device** (`src/transfer.rs`): **Send…** offers the picked save on the local network
  with a 6-digit code, for five minutes, until it is fetched, or until five wrong codes; **Receive…** on the other
  device fetches it with the code. The receiver finds the sender with a UDP broadcast on port 47913
  (`OCATSAVE1? <code>`, answered with the sender's TCP port); where a network drops broadcasts, the address the
  sender shows (`192.168.1.20:52341`) can be typed in as well. Over TCP the receiver sends `OCATSAVE1 <code>` and gets
  `OK <length> <device>` and the save, or `NO`. Each receiver is answered on a thread of its own, with 3 s in all to
  send its code and at most 8 at once, so a slow or stuck one holds up neither the others nor **Stop**; the save goes
  to one receiver only, and none after **Stop**. The received save must decode; the player sees its summary and
  confirms, and it then replaces the picked save as a restore does (backed up first, refused while the game runs).
  Devices name themselves only by kind ("Windows PC", "Android device", "iPhone or iPad"). On Windows the first
  **Send…** may make the firewall ask whether the launcher may use the network; on iOS the system asks once for the
  local network (`NSLocalNetworkUsageDescription` in `ios/Info.plist`).

  Known weakness, left as it is: the receiver's broadcast carries the code in the clear, so another device on the same
  network could answer first and offer a save of its own. The risk is small: the player sees the save's summary and
  must confirm it, the save it replaces is backed up first, and a damaged or crafted save is refused (the decoder
  returns an error instead of panicking). The fix, if it is ever needed, is to broadcast without the code and have the
  sender prove it knows the code (a challenge with an HMAC of it); old and new versions would then not talk to each
  other. Also untested: finding the sender by code on iOS, where a UDP broadcast needs Apple's multicast entitlement,
  which a sideloaded app does not have; typing the sender's address works there as well.
- **Screenshots** (`src/screenshots.rs`, the Screenshots view): the game saves one on F12 (rebindable on its
  Controls screen; in the story with touch, also a Screenshot button in the touch bar), as `<date> <time>.png` in the
  folder the launcher passes (`--screenshot-dir`, `screenshots` in the home), with a 480 px wide JPEG of it in
  `thumbs/` that the view lists. A tap shows it at full size, with **Delete**, and **Share** on Android (the share
  sheet, through the app's FileProvider) and iOS (the system's share sheet), and **Show in folder** elsewhere (on iOS
  it opens the folder in the Files app). Run without the launcher, the game puts them
  in `screenshots` next to its save file.
- The game's output goes to `<data>\logs\shin.log`, a new one on each start; the four runs before are kept as
  `shin.1.log` (the newest) to `shin.4.log`, on phones too. By default it is run with
  `RUST_LOG=warn`; **Settings → Debug logging** raises shin's own crates to `debug`, which is what a bug report
  needs. On Android the game logs at `info` to `logs/shin.log` in the app's folder, and Debug logging writes its
  filter to `log-filter.txt` next to `launch.txt`, which the game reads. On iOS it also logs at `info` to
  `logs/shin.log` in Documents; Debug logging does not change the iOS log filter.

## Music

The music player is a menu item of its own, **Music** (`#view-music`), on every system; up to v1.1.0 it sat beside Play
on PC, with Hide and Show buttons. Its volume is remembered in the page's local storage. Where the window is wider
than 760 px and taller than 500 px, its controls and the track list sit side by side. The player lists the Music Box's tracks in its order, titled
by the BGM table's display names, from the selected language's script (`/main.snr` in its `patch.rom`, else `data.rom`).
Choosing one reads `/bgm/<name>.nxa` from the same archives and hands the page its Opus frames repackaged as Ogg Opus
(not re-encoded; `shin_core::format::audio::to_ogg_opus`, shared with `sdu audio remux`), after 12 bytes with the loop
start, loop end (samples after the pre-skip, as the game seeks) and sample rate. The page decodes it with Web Audio.
Phones let sound start only during a tap, so the player makes and resumes its audio output in the tap that picks a
track, before the track has loaded (`wakeAudio`). On every system, if the player's clock has not moved 2 seconds after a
track starts, it resumes the audio once more and says "The music didn't start (audio <state>). Pick the track again." On
iOS the sound goes out through an `<audio>` element, so it plays on when the phone locks, and the lock screen shows the
track ([ios-port.md](ios-port.md), Music in the background).
Nothing of the game is in the launcher: it all comes from the data set up on this computer.

The player is apart from the rest of the launcher: its code is `ui/music.js` (the launcher's `app.js` only tells it
the language, through `musicPlayer.setLanguage`, and that the game is starting, through `musicPlayer.gameStarted`),
and its settings are its own file, `music.json` beside `launcher.json` (`music::Settings`, through the
`music_settings` and `save_music_settings` commands). How a track plays is the player's rule, not the game's: the
Music Box's play-once flag is not read. Every track has loop points (the play-once songs, and many looping tracks
too, loop the whole file), so a track goes through its loop as many times as **Settings → Music → Times a track
loops** says (once by default, then twice or 3 times), fading out over the last seconds (**Fade out at the end**:
off, 2, 4 by default, or 8), and the next one starts. With **Keep playing when the game starts** off (the default),
starting the game pauses it. Changing the language only renames the tracks: the files are the same in every
language, so what is playing goes on. The first time, `music.json` takes the crossfade 0.2.6 kept in `launcher.json`
(`music_crossfade`).

A search box filters the list by title (each track keeps its number). A seek bar, separate from the volume, shows
the position and length and jumps on release; Web Audio cannot move a playing source, so a seek restarts the
decoded track at the new position, with its loop points. Changing tracks crossfades: the playing track fades out
while the next fades in, each through its own gain, and a track played once starts the next one a crossfade before
its end. The length is **Settings → Music → Crossfade between tracks** (Off, 1, 2, 3 or 5 seconds; 2 by default); from
silence or a pause a track just starts.

Shuffle and repeat sit beside the transport buttons; both are remembered in local storage. Repeat cycles through the
list (the default; it starts over after the last track, reshuffled if shuffle is on), one track (it loops forever) and off (the music stops after the last track). Shuffle plays the
list in a random order that starts with the chosen track. Previous starts the track over when it is more than 3
seconds in. Playing a track queues the list it was chosen from: all tracks or a playlist.

Playlists are stored in `music.json`, each a name and the `/bgm/` file names of its tracks
(the same in every language). The picker above the search box shows all tracks or one playlist, with New, Rename
and Delete (Delete asks once more). In all tracks, each row's + adds it to a playlist or to a new one; in a
playlist, × removes a row and rows can be dragged into a new order. Names must differ, ignoring case.

## Version history

The **Version history** tab lists every release with its notes, the installed one marked. They come from this
repository's `CHANGELOG.md`, built into the launcher (its `## vX.Y.Z — date` sections), so the list shows offline.
The first time the tab opens, the launcher also reads this project's GitHub releases (published ones only) and adds the
versions the built-in changelog does not have yet, newest first; if GitHub cannot be reached, the tab says so and
keeps the built-in list (`launcher/src/history.rs`).

## No console windows

The launcher is built for the Windows GUI subsystem, so it opens no console. `shin.exe` stays a console program for
developers, but the launcher starts it with `CREATE_NO_WINDOW` and sends its output to the log instead.

## Moving in from %APPDATA%

Before v0.2.1 everything lived in `%APPDATA%`. The first time an installed launcher starts with a home that has no
`launcher.json`, it brings things in once:

- the old `%APPDATA%\OpenCatbox\launcher.json` is adopted;
- game data in the old default folder is moved into `<home>\data` (a rename on the same drive; otherwise copied,
  read back and checked with SHA-256, then deleted), with a progress screen. If space is short or the copy fails,
  the data stays where it is and `data_dir` points at it. A custom data folder is kept as it is;
- `SAVEDATA` and `settings.json` from `%APPDATA%\shin` are copied to `<home>\saves` if it has no saves yet; the
  originals are kept;
- a short notice says what happened, once.

## Installing, updating, uninstalling

On Windows a release is one file, `OpenCatbox-Setup.exe` (the zip beside it is for RecompLauncher, below): the
launcher itself, with `shin.exe` inside. It installs for the
current Windows user only, so it never asks for administrator rights, and it never opens a console window
(the launcher is a GUI program; every helper it starts runs with `CREATE_NO_WINDOW`).

**Install.** Run the Setup and the Install screen asks for a folder (default
`%LOCALAPPDATA%\Programs\Open Catbox`; a folder you browse to gets an `Open Catbox` folder of its own inside) and for a
Start menu and a desktop shortcut. **Install** then:

1. writes `shin.exe` and a copy of the Setup named `Open Catbox.exe` into the folder, each to a `.part` file first,
   swapped in whole;
2. creates the chosen shortcuts (`Open Catbox.lnk`, through Windows' own shortcut object, so a desktop in OneDrive
   works);
3. adds Open Catbox to Installed apps: `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Open Catbox` with
   `DisplayName`, `DisplayVersion`, `Publisher` (Open Catbox Project), `DisplayIcon`, `InstallLocation`,
   `UninstallString` (`"<folder>\Open Catbox.exe" --uninstall`), `URLInfoAbout`, `EstimatedSize`, `NoModify` and `NoRepair`;
4. starts the installed copy and closes. On its first start the installed copy brings in settings, data and saves from
   `%APPDATA%` (above), and never shows the Install screen. Running the Setup again offers the registered folder,
   which reinstalls over it.

**Update.** On start, again every hour while it stays open and when its window regains focus (at most every 10
minutes, and not once an update is offered), and from **Check for updates** in Settings or Version history, the
launcher reads
`https://github.com/vVKamiVv/Open-Catbox-Project/releases/latest/download/latest.json`. If it names a newer version, a
banner offers it. **Update now** downloads that version's `OpenCatbox-Setup.exe` and checks its signature (minisign,
against the public key built into the launcher; a file that does not match is refused), saves it to a temporary folder,
starts it as `OpenCatbox-Setup.exe --update <install folder>` and closes. The new Setup opens no window: it waits for the
old launcher to exit (up to a minute), replaces only `shin.exe` and `Open Catbox.exe` (data, saves and settings are
left alone), points the shortcuts that exist at it,
updates the version in Installed apps, starts the new launcher and has its temporary copy deleted. If it cannot (for
example while the game is running), nothing is half replaced: the launcher starts again and says why in the banner.

**Uninstall.** From Installed apps, or **Settings → Uninstall…**. The Uninstall screen asks whether to **Also delete the
game data, languages, mods, saves and screenshots** (off by default). If ticked, only known files are deleted
(`data.rom`, the languages, the mods the launcher added (`mods/`), the logs, `.setup`, `SAVEDATA*`, `settings.json` and
its `settings.tmp`, `story-mods.txt`, the save backups and the other saves (`backups/`, `profiles/`), `launcher.json`,
`music.json`, `screenshots/`) and folders only when left empty, so other files in a data
folder of your own survive. Uninstalling then removes the shortcuts and the Installed apps entry, closes, and a hidden PowerShell then deletes
`Open Catbox.exe` and `shin.exe` (a running program cannot delete itself), the web view's data
(`<home>\webview`, and the older `%LOCALAPPDATA%\io.github.vvkamivv.opencatbox`) and the program folder if nothing else
is in it. Saves are deleted only when the box is ticked.

## Linux and macOS

The same launcher runs on Linux and macOS; only installing and updating differ (`src/install/other.rs` in place of
the Windows installer).

- **Packages:** on Linux an AppImage, a `.deb` and an `.rpm`; on macOS a `.dmg` with the app (Apple Silicon and
  Intel in one). `shin` is packed beside the launcher (Tauri's `externalBin`), and `find_shin` looks for it there
  by its own name. Built by `.github/workflows/release-unix.yml` once a release is published, from
  `bundle.linux.json` and `bundle.macos.json` (passed to `tauri build --config`, so plain builds need no copy of
  shin).
- **Home:** never portable (an AppImage is read-only, and writing into a signed app breaks its signature): the
  user's data folder, `~/.local/share/OpenCatbox` (`$XDG_DATA_HOME`) or `~/Library/Application Support/OpenCatbox`.
  The game's saves are under `shin` next to it, where the game looks by default. Under RecompLauncher the home is
  its data folder instead (below).
- **No installer screen and no Uninstall button:** the package installs and removes the app.
- **Updates:** the updater plugin downloads and puts the new AppImage, package or app in place itself, then the
  launcher restarts. `latest.json` has entries for `linux-x86_64` (and `-appimage`, `-deb`, `-rpm`) and
  `darwin-aarch64`/`darwin-x86_64`, added by the release workflow next to Windows'.
- **Movies:** the `.deb` and `.rpm` depend on GStreamer and recommend its H.264 plugin (`gstreamer1.0-libav`,
  `gstreamer1-plugin-openh264`); see `linux-macos-port.md`.
- **WebKitGTK:** the launcher sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` (unless already set), as the DMA-BUF renderer
  leaves the window blank on NVIDIA drivers, virtual machines and WSL.
- **macOS signing:** none (ad hoc only). The first start is blocked once; the player allows it in System Settings →
  Privacy & Security → Open Anyway (README).

## Android

On Android the launcher and the game are one app: the launcher is its main screen, and the game a second activity
in its own process (`launcher/gen/android`, `GameActivity.kt`). How it was built and checked is in
[android-port.md](android-port.md).

- **Home:** the app's external files folder (`Android/data/io.github.vvkamivv.opencatbox/files`), laid out as a
  portable home (`data/`, `saves/`, `logs/`). Android deletes it when the app is uninstalled, saves included, so
  the launcher warns before setup that the data takes about 11 GB and that uninstalling deletes it.
- **Picked files:** Android's file picker gives `content://` links, which `launcher/src/android.rs`
  (`content_path`) opens through Android's ContentResolver; setup's dumps and keys, a mod's `.zip` and a save to
  import or export are read and written through the picker's descriptor (`open_picked`, `create_picked`).
- **Play** writes the game's command line (the same as on PC) to `launch.txt` in the home, one argument a line, and
  Debug logging's filter to `log-filter.txt`, then starts the game's activity, which reads both. Opened from
  RecompLauncher, it also writes its achievements channel to `rl-session.txt` (RecompLauncher below).
- **Hidden:** folders to show, move or pick, Fullscreen, the installer and Uninstall.
- **Updates** (after v0.5.0): the launcher reads this project's releases at start and while it stays open; when one
  is newer, **Update now** opens its `OpenCatbox.apk` in the browser, and Android's installer puts it over the old
  one, keeping the data (`launcher/README.md`). Off when RecompLauncher opened the app, as it updates the APK.
- **Packages:** `OpenCatbox.apk`, built and signed by `.github/workflows/release-android.yml` once a release is
  published (`android/build-apk.ps1`).
- **Small screens:** below 760 px of width or 500 px of height, the menu becomes a strip across the top that scrolls
  sideways, without the name and footer, the Play section drops its tagline, and the open section takes the rest of the
  screen. Held sideways (at or below 500 px of height) the Play section also drops its message window and Play stays
  pinned at the bottom of the scrolling column (`style.css`). iOS uses the same rules.

## iOS

On iOS the launcher has no Tauri and no process of its own: the game's app (`shin/src/ios.rs`) shows the launcher's
page in a web view and runs its commands, the same ones as elsewhere, through `launcher/src/ios.rs` and
`ui/ios-bridge.js`. How it was built is in [ios-port.md](ios-port.md).

- **Home:** the app's Documents folder, which the Files app shows, laid out as on Android (`data/`, `saves/`,
  `logs/`).
- **Picked files:** the system's document picker; a dump is used where it is, not copied.
- **Play** starts the game in the same app, in the launcher's place; the title's Exit brings the launcher back.
- **Laid out and limited as on Android** (the page's `android` class), except that **Show folder** opens the folder in
  the Files app.
- **Music:** plays on when the phone locks, with the track and its buttons on the lock screen (Music above).
- **Updates:** AltStore or SideStore update the app from the release's `altstore.json`, so the launcher's own update
  check is off.
- **Packages:** `OpenCatbox.ipa`, unsigned, built by `.github/workflows/ios.yml` once a release is published.

## RecompLauncher

[RecompLauncher](https://recomplauncher.com) installs and updates ports from their GitHub releases and sets them up
from the player's own copy. It reads `recomplauncher.json` from the release download (source:
`launcher/recomplauncher.json`). The launcher's side is `launcher/src/recomp.rs`, on Windows, Linux and macOS. Started
any other way, nothing changes.

**How it starts the launcher.** With `RECOMPLAUNCHER=1` and `RECOMPLAUNCHER_DATA`, a data folder of the game's own
(`<install>/recompdata`). Then (`home.rs`, `Home.managed`):

- the home is that folder, on every system, laid out as a portable home: `launcher.json`, `data/`, `saves/`
  (`SAVEDATA`, `settings.json`), `screenshots/`, `webview/`;
- nothing is brought in from `%APPDATA%`: the data and saves there belong to the player's own Open Catbox;
- the updater, installing and uninstalling are off (`lib.rs`: the commands refuse). If the window opens, Check for
  updates is hidden and Settings says "RecompLauncher keeps Open Catbox up to date.";
- the data folder stays where RecompLauncher put it, as its `done` check and folders point into
  `RECOMPLAUNCHER_DATA`: moving it (`move_data_dir`) and using an existing game folder where it is
  (`use_game_folder` without copying) are refused with "RecompLauncher keeps the game data in its own folder.", and
  **Move…** and **Use it where it is** are hidden. **Copy it here** still works: it copies into the data folder.

With `RECOMPLAUNCHER=1` but no `RECOMPLAUNCHER_DATA`, the home stays the usual one; the rest is still off.

**Two command lines, without a window.** `recomp::run` reads them first thing in `lib.rs` `run`; any other command
line opens the window as before.

- `--prepare --game=<NSP, XCI or .nup> [--update=<1.0.3 NSP>] [--prod-keys=<file>] [--title-keys=<file>]
  [--translation=en|enx]...`: RecompLauncher's setup step.
  - It first removes what a stopped run left: `<data>/.setup`, `languages/<id>.zip.part` and `languages/<id>.new`
    (RecompLauncher ends the whole process tree when the player cancels).
  - It runs the setup screen's setup (`setup.rs`) when `data.rom` is missing, or when Japanese is not set up yet and
    the update is given or the game file holds it. Once the game is unpacked, it needs no copy, except to add
    Japanese later: that is unpacked from the game and the update together, so the update without the game prints
    `wrong-input game` and "Choose your copy of the game again to add Japanese."
  - `prod.keys` missing for an NSP or XCI is setup's error, which maps to `wrong-input prod`. Errors while reading
    the game file, an update inside it included, map to `game`; a damaged `.nup` too.
  - Then it downloads each translation ticked, or updates it when a newer release is out (offline, the installed one
    stays).
  - It prints `progress <0 to 1> <text>` lines, and `wrong-input <input> <reason>` when one of the player's files is
    wrong (`game`, `update`, `prod` or `title`).
  - It ends with `progress 1 Ready`, or `progress 1 Already built` when nothing changed. On failure (also when no
    language is set up) it prints the reason last and exits with 1.
- `--play [--lang=<id>] [--fullscreen]`: starts the game the way the Play button does (`launch_with`, with
  `launcher.json`'s save, mods and Debug logging), waits for it and exits with its code.
  - The language is the first of these that is set up: `--lang`, the last one played, then `en`, `enx`, `ja`.
  - It runs full screen with `--fullscreen`, or in RecompLauncher's Big Picture mode
    (`RECOMPLAUNCHER_MODE=bigpicture`).
  - RecompLauncher's Stop ends only the process it started, so the game ends with the launcher: on Windows the game
    is put in a job object that closes it when the launcher ends (`end_with_launcher`); on Linux and macOS the game
    takes the launcher's place (`exec`), after the story record and `launcher.json` are written.
  - Button prompts set to Auto start in the style of the controller RecompLauncher names (`RECOMPLAUNCHER_PAD`,
    `xbox` or `playstation`; `ui/prompts.rs`), until a pad is used; a pad of unknown make gets that style too.
  - Exit code 2: the game or a language isn't set up (no `data.rom`, or no language installed); RecompLauncher's
    message for it says to set the game up again. Any other error starting the game (`shin` missing, it cannot
    start) exits with 1, with the reason on stderr.

**Achievements.** The launcher starts the game with its own environment, so the game sees RecompLauncher's
`RL_SESSION` and reports the PS4 version's trophies to it as achievements: see [achievements.md](achievements.md).

**On Android.** RecompLauncher's Android app (0.95 Beta 1) installs a game's APK and opens it with the string extras
`RECOMPLAUNCHER` = `1` and `RL_SESSION` = `tcp:<port>:<key>`, its achievements channel. `MainActivity.kt` puts both
in the launcher's environment, in `onCreate` and again in `onNewIntent`. With `RECOMPLAUNCHER=1` the home is still
the app's folder, but `Home.managed` is set, so the update notice is off (RecompLauncher updates the APK). On Play,
`start_game` writes `RL_SESSION` to `rl-session.txt` in the home for the game's process, which reads it once and
removes it (achievements.md). There is no `--prepare` or `--play` here: the player sets the game up in the app, and
RecompLauncher offers the player's copies in Android's file picker, which setup already uses. RecompLauncher opens
only games its Android catalog lists, matching the package and the signing certificate; that catalog is open to
everyone since 2026-12-03 and lists Open Catbox.

**Where the data lives.** In `RECOMPLAUNCHER_DATA` (`{data}` in `recomplauncher.json`): the game data in
`{data}/data` (`data.rom`, `languages/`, `logs/`), the saves and the game's `settings.json` in `{data}/saves`, the
screenshots in `{data}/screenshots`.

**What `recomplauncher.json` declares** (format 1;
[schema](https://recomplauncher.com/schema/recomplauncher.json)):

- `inputs`: the game (`game`: a `.nup`, an `.xci` or an `.nsp`), the 1.0.3 update NSP (`update`, optional, needed
  only for Japanese) and the player's `prod.keys` (`prod`) and `title.keys` (`title`, optional: needed only for an
  NSP with a personalised ticket, which setup's error says). The formats' `requires` show the other rows only when
  needed: a `.nup` asks for nothing more (it holds its own update, if any), an XCI for the update and `prod.keys`,
  an NSP for those and `title.keys`, and an update NSP for `title.keys`. The game input's `check.ids` lists the
  game's title ID and the update's (`01006A300BA2C000`, `01006A300BA2C800`): RecompLauncher refuses another game's
  copy when it picks it, and shows the game as a Verified Copy. It reads the ID from an NSP's ticket, and from the
  `[0100…]` in an XCI's or `.nup`'s file name; a file with no ID in its name is taken. The update's ID is there for a
  merged NSP whose update ticket comes first.
- `prepare`: the setup step above. It is done when `{data}/data/data.rom` is there, and `keeps_copy` says it can run
  again without the player's copy. Its two ticks are the translations: Catbox English (on by default) and Catbox X
  (off), which add `--translation=en` and `--translation=enx`.
- `start`: the same program with `--play`. Both try `Open Catbox.exe`, `Open Catbox.app`,
  `OpenCatbox-x86_64.AppImage`, then `AppRun`.
- `settings`, on the game's page: a Language choice (Last played, with no argument, so `--play` picks as above; or
  `--lang=en`, `enx` or `ja`) and the game's own `settings.json` options (`port_settings.rs`): window mode, V-Sync,
  frame cap, supersampling, button prompts, confirm button and Discord status, with the game's defaults.
- `saves`: `{data}/saves`, which RecompLauncher backs up.
- `folders` (game data, logs, saves, screenshots), an "Open screenshots" action, the message for exit code 2, and the
  oldest systems: Windows 10, glibc 2.35, macOS 11.

**Release files.** RecompLauncher runs no installers, so each release also has downloads with `recomplauncher.json`
inside:

- `OpenCatbox-<version>-windows-x64.zip`, from `launcher/scripts/release.ps1` (listed in `SHA256SUMS.txt`):
  `Open Catbox.exe`, `shin.exe` and `recomplauncher.json`. Unzipped by hand, it is a portable copy: its home is its own
  folder, as an installed copy's.
- `OpenCatbox-<version>-linux-x86_64.tar.gz`, from `.github/workflows/release-unix.yml`: the AppImage unpacked, with
  `AppRun` and `recomplauncher.json` at the top.
- `OpenCatbox-<version>-macos-arm64.zip`, from the same workflow: `Open Catbox.app` with `recomplauncher.json` beside
  it. The app is universal; the name says Apple Silicon, the Macs RecompLauncher runs on.
- `OpenCatbox-<version>-linux-x86_64.AppImage`: the AppImage again, named as RecompLauncher's standard asks; the
  updater, the website and older links keep using `OpenCatbox-x86_64.AppImage`, and the website's list of older
  versions leaves the copy out.
- The AppImage itself has `recomplauncher.json` at its root: the workflow unpacks it, adds the file, packs it again
  with appimagetool 1.9.1 (checksum pinned) and the image's own runtime, and signs it again for the updater.
- Before a release, the workflow can be run by hand with `dry_run` for any branch: it builds the Linux and macOS
  files and keeps them as the run's artifacts, uploading nothing, so they can be tried in RecompLauncher first.

**Known limits.**

- XCI is tested only on built test files: no real XCI of the game was at hand.
- No verified-dump checksums: `dumps` (the CRC32s of known good copies) is left out, as none has been verified. The
  verified badge comes from `check.ids` instead.
- The Mac zip's app is ad hoc signed only, like the `.dmg`'s.
- Linux and macOS are not yet tested under RecompLauncher itself.
- Android is not yet tested with RecompLauncher itself: the extras, `rl-session.txt` and the TCP channel were tried
  in BlueStacks against a stand-in for RecompLauncher's end of the channel.
- The key inputs are `.keys` file inputs of role `key`, RecompLauncher's rule since 0.95 Beta 1. RecompLauncher 0.90
  Beta 70 and older want the old form (`"shared": "switch.prod-keys"`, no formats, and `requires` naming only keys)
  and reject this file.
- Tried on Windows in RecompLauncher 0.95 Beta 1 (its tagged build) with this file unchanged: the Developer tab's check
  passes, the four inputs are taken, setup from the NSP and the update (English downloaded, Japanese built), settings
  written to `settings.json`, Play with English and Japanese, Stop closing the game within a second, and the save
  backup holding the save. Achievements were not: RecompLauncher opens `RL_SESSION` only for a signed-in account, for
  a listed game with an achievement list.
- The title ID check was tried in RecompLauncher 0.95 Beta 1's final tagged build (`7fdecf5`): an XCI named with
  another game's ID is refused ("That's a different game's disc image"), one named without an ID or with Open Catbox's is
  taken, both NSPs are taken, and setup, Play and Stop work as before. Not tried with a real XCI.
- A real `.nup` was tried in the same build: the base game and the 1.0.3 update unpacked from the NSPs and packed
  with the [NUP tool](https://github.com/a55uka/nup) (`nup pack`, commit `a4840f0`). RecompLauncher takes it under its
  own name and renamed, asks for no update or keys with it, and setup gives `data.rom` and the 1.0.3 `patch.rom` with
  their known SHA-256; English and Japanese play. hactool 1.4.0 unpacks the update's RomFS wrongly (`--basenca`: the
  same sizes, other bytes), so a `.nup` packed from its output holds a bad `patch.rom`; setup then says "The update's
  patch.rom is not the known 1.0.3 one" and goes on.

## Design

The launcher lives in `launcher/ui/` (`index.html`, `style.css` with the colours and fonts as CSS variables at the top, `app.js`
and `music.js`).

The launcher is maroon and gold over the save's title picture, or a plain CSS sky before setup (Title picture
above); up to v1.1.0 it was an animated night sky drawn on a canvas (`sky.js`, now removed). A dark sidebar on the
left holds the name, OpenCatbox in Cinzel ("Open" in blue, "Catbox" in red), the sections numbered 01 to 09 (the open
one on a maroon bar with a gold edge), and at the bottom the version and Check for updates. Each section is a panel
with a gold frame, its title under a small Roman-numeral line ("IV · The ledger"). Play shows the picture with
うみねこのなく頃に咲 down the right (Shippori Mincho B1), the line "Without love, it cannot be seen." and a message window
in which OpenCatbox says how far the chosen save is, beside a card with the language, the save and Play (Enter also
plays). The Play page sits at the bottom of the window (`safe flex-end`, so a window too short for it still scrolls
to its top); below 1280 px of width the card wraps under the message window, and when such a window is also at most
900 px tall the big line is hidden and Play stays pinned at the bottom while the rest scrolls; at or below 1100 px of
width the vertical title hides and the right padding narrows from 80 px to 40 px. At 1280 px wide the 80 px right
padding still leaves room for a scrollbar, so the two stay side by side. Music has the player on the left (a disc, the controls, the playlists) and the soundtrack on the right. Saves
has the save file, its slots as cards, Back up now, Export, Import and the story progress on the left, and sending
to another device (red Send, blue Receive) and the list of backups on the right. On small screens the sidebar becomes a strip across the top (Android above).

The website (`site/`, `site/style.css`) uses the same maroon and gold on a faint gold checkerboard, in Cinzel,
Cormorant Garamond and Shippori Mincho B1 (the launcher's fonts, `launcher/ui/fonts`; Shippori is cut to the letters
it uses, with fontTools' subsetter). The homepage has a link to the latest release's changes, the headline and the
download button (for the visitor's system, with the latest version and its size, when the release has it), a
screenshot in a gold frame with the game's message window over it, a slanted maroon band of facts, the features as
red truth and blue truth, the launcher speaking in a message window, and Getting started as "The Epitaph" in four
twilights. Downloads, Modding, Credits and Changelog share the header, the boxes with cut corners and the footer. The
Changelog page (`changelog.html`) reads `CHANGELOG.md` and shows each release in its own box, newest first, without
Unreleased; `changelog.html#v1.2.0` jumps to one. `.github/workflows/pages.yml` publishes the site with
`CHANGELOG.md`, the launcher's fonts and icon.

The icons are a blue O and a red C in Cinzel on dark maroon, drawn by `launcher/make-icons.py`
(`python launcher/make-icons.py`, with Pillow, fontTools and brotli), which writes every system's sizes to `launcher/icons/`,
`ios/Assets.xcassets/` and `launcher/gen/android/app/src/main/res/mipmap-*`, and the README's name, `site/name.png`.
