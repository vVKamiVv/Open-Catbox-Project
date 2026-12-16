# Mods

How mods work in the port: where the game looks for a mod's files, which formats a mod may use, how text tables and
story patches change the game's text and script, and what a mod can break. Mods arrived in v0.4.0 (2026-11-29).

This page is the technical reference. For a step-by-step walkthrough (downloading `sdu`, extracting the game's files,
making and sharing a first mod), read the website's
[Modding page](https://vvkamivv.github.io/Open-Catbox-Project/modding.html) (source: `site/modding.html`). For how
the launcher installs, orders and turns mods on, read [launcher.md, Mods](launcher.md#mods).

A mod changes what the game shows or plays: pictures, sprites, music, voices, movies, text and the story script. It
does not change the engine. Engine changes are Rust code in this repository.

Mods work only in this port. The original Switch game does not read them.

## What a mod is

A mod is a folder laid out like the game's data (`picture/…`, `bgm/…`). A file in it at the same path as a game file
replaces that file. A mod may also hold:

| File | Where in the mod | What it does |
|---|---|---|
| `mod.json` | root | Optional. `name`, `author`, `version`, `description`, shown in the launcher's Mods tab |
| `text.tsv` | root | Changes texts without touching the script ([Text tables](#text-tables)) |
| `script.patch` | root | Changes the story script ([Story patches](#story-patches)) |

All three are UTF-8 text and may start with a byte-order mark, as some Windows editors write.

`examples/example-mod/` is a complete small mod: a `mod.json`, a `text.tsv` that changes one line, and
`title/logo.png`, which replaces the title screen's logo texture. It contains no game files. The website build offers
it zipped as `example-mod.zip`.

## How the game finds a mod's files

The launcher installs mods into `data/mods/<name>/` and passes each mod that is turned on to the game as
`--mod <folder>`, top of the Mods tab first ([launcher.md, Mods](launcher.md#mods)). Without the launcher, pass
`--mod` yourself; it can be repeated.

The game builds one file system out of layers. For each file it reads, the first layer that has the file wins
(`shin/src/asset/system/locate.rs`; `LayeredAssetIo` in `shin/src/asset/system/server/mod.rs`). From top to bottom:

1. each `--mod` folder, the first given on top;
2. the language's `patch/` folder, then its `patch.rom` (both in the folder `--patch-dir` names, which the launcher
   sets to `data/languages/<language>/`);
3. a `data/` folder, then `data.rom`, in the data folder.

So where two mods replace the same file, the one higher in the Mods tab wins, and every mod wins over the translation
and the base game. The Mods tab shows which mods have files covered by a mod above them.

File and folder names are matched without regard to case, as inside the game's archives, so a mod works the same on
Linux's case-sensitive file systems.

The language's `patch/` folder also accepts loose files and the formats below, but the launcher replaces the whole
language folder when the translation updates, so files put there are lost. Use a mod folder instead.

**A mod can only replace files the game already has.** The script finds pictures, sounds and movies by number through
tables at the start of `main.snr`, and a story patch changes only the script's code, not those tables
(`shin-core/src/format/scenario/script_text.rs`, `apply_and_move`). A file at a path the game never asks for is
ignored. If a story patch uses a picture, sprite, mask, sound, music or movie number that has no entry in its table
(too large, or negative), the game logs a warning, loads nothing for it and unlocks nothing in the galleries
(`shin-core/src/format/scenario/info.rs`, `shin/src/adv/unlocks.rs`).

## Getting the game's files and the tools

`sdu` is the repository's command-line data tool. Each release ships it, so modders need no Rust:
`sdu-extractor-windows-x64.zip`, `sdu-extractor-linux-x86_64.tar.gz` and `sdu-extractor-macos-universal.tar.gz` (a
universal binary). Releases up to v1.0.2 named them `sdu-windows.zip`, `sdu-linux.tar.gz` and `sdu-macos.tar.gz`; the
word "extractor" tells RecompLauncher they are a tool, not the game. The Windows archive is built by
`launcher/scripts/release.ps1`, the other two by `.github/workflows/release-unix.yml`.

`sdu` reads the game's files from your own setup and converts them to common formats. It does not convert back: there
is no PNG to `.pic`, no audio to `.nxa`, and no `.rom` packing. The game reads the common formats directly instead (next
section).

| Command | Does |
|---|---|
| `sdu rom extract <file.rom> <folder>` | Unpacks `data.rom` (the base game) or a language's `patch.rom` |
| `sdu picture decode <name.pic> <name.png>` | A picture to PNG |
| `sdu texture-archive decode <name.txa> <folder>` | A texture archive to one PNG per texture |
| `sdu bustup decode <name.bup> <folder>` | A sprite to one PNG per part |
| `sdu bustup bake <name.bup> <folder>` | A sprite to one finished PNG per state (for viewing, not for mods) |
| `sdu audio decode <name.nxa> <name.wav>` | A sound to WAV |
| `sdu audio remux <name.nxa> <name.ogg>` | A sound to Ogg Opus, losslessly |
| `sdu mask decode`, `sdu font decode`, `sdu sysse decode` | Masks, fonts and system sounds, for viewing |
| `sdu scenario export-text <main.snr> <text.tsv>` | Every text of the script as a text table |
| `sdu scenario export-script <main.snr> <listing>` | The script as a listing to copy into a story patch |
| `sdu scenario apply-patch <main.snr> <out> <patches...>` | Applies story patches as the game does, to check them |

A file in the language's `patch.rom` overrides the same file in `data.rom`, so extract both and take the language's
copy where both have one. The script, `main.snr`, is at the root of each.

## Formats a mod may use

A mod may hold a game file in the game's own format, or one of these common formats in its place. The lookup is in
`read_from_layers` and `common_format` (`shin/src/asset/system/server/mod.rs`): in each folder layer the game's file
name is looked for first, then the common form. A common form found there wins at that layer and also gets the
game's own file from the layers below, so it can change only part of it. The galleries' Save buttons read the same
files.

| Game file | Common form in a mod | Rules |
|---|---|---|
| `name.pic` (picture) | `name.png` | A PNG the same size as the game's picture takes the game's picture's anchor point, so it lands in the same place; a PNG of any other size is anchored at its own centre (`shin/src/asset/picture.rs`) |
| `name.nxa` (sound, music, voice) | `name.ogg` | Ogg **Opus** only, mono or stereo; Ogg Vorbis is refused. Every packet must have the same length, as encoders write by default (20 ms). A `LOOPSTART` tag, in samples at 48 kHz, sets where looping music starts again; without it, the start (`read_ogg_opus` in `shin-core/src/format/audio/ogg.rs`) |
| `name.txa` (texture archive) | folder `name/` | Each `<texture>.png`, named as `sdu texture-archive decode` writes it, replaces the texture of that name; the others stay the game's. PNGs with other names are ignored (`read_archive` in `shin/src/asset/texture_archive.rs`) |
| `name.bup` (sprite) | folder `name/` | The PNGs `sdu bustup decode` writes: `base.png`, `<expression>_face1.png`, `<expression>_face2.png`, `<expression>_mouth_<n>.png`, `<expression>_eye_<n>.png`. Only the parts given are replaced; each keeps the game's position and shape, and only the pixels the game draws come from the PNG (`read_sprite` in `shin/src/asset/bustup.rs`) |
| `name.mp4` (movie) | none needed | Movies are already `.mp4` |
| `.msk` (mask), `.fnt` (font) | none | Only the game's format works, and `sdu` cannot write it |

The same folder can serve a texture archive and pictures at once: `title/` holds `/title.txa`'s textures and also
`/title/bg01.pic`'s replacement `bg01.png`.

Several mods may each hold a folder for the same texture archive or sprite. Their PNGs combine, and where two give the
same texture or part, the higher mod's wins.

Limits, so that a broken file cannot stop the game or fill its memory:

- **Size.** A picture, texture, sprite or mask may have at most 134,217,728 pixels (width × height, 128 × 1024 ×
  1024), about twice the game's largest picture (an ending scroll of 1920 × 30660). This holds for PNGs and for files
  in the game's own formats (`MAX_PIXELS` in `shin-core/src/format/picture/mod.rs`). A PNG's width and height may
  also each be at most 65535 (`decode_png` in `shin/src/asset/picture.rs`). A larger file is refused and does not
  load.
- **Too large for the graphics card.** A picture within these limits that the graphics card still cannot hold draws
  as nothing, and the game goes on. Each different GPU error is logged once, not every frame
  (`shin-render/src/init.rs`).
- **Masks.** A mask that does not load leaves its plane without a mask, with a warning in the log.
- **Sprite part names.** A sprite's PNG names come from the parts listed in its `.bup`. A name with `/`, `\`, `:` or
  `..` in it is never looked up, so no PNG replaces that part.
- **Paths.** A `\` in a path the game asks for counts as a folder separator, so `..\` cannot lead out of a mod's
  folder.
- **Links.** The launcher's **Add folder…** skips links (symlinks) inside the folder, so nothing outside the mod is
  copied in.

Known difference: a sprite whose whole base is replaced from a PNG can differ from the original in a few pixels along
the game's tile seams, where the game samples half a pixel into the neighbouring tile. Pictures, texture-archive textures
and the other sprite parts, made from `sdu`'s output, draw the same as the original.

## Text tables

A mod's `text.tsv` changes texts the player reads without touching the script. The format is in
`shin-core/src/format/text_table.rs`; the game side is `shin/src/asset/texts.rs`.

- One entry per line: a key, a tab, then the new text.
- A line starting with `#` is a comment.
- In the text, `\n` is a line break, `\t` a tab and `\\` a backslash.
- The game's own markup (`@r`, `@v…` and the rest) is written as the script has it.

Example, from `examples/example-mod/text.tsv`:

```text
msg:110	@r(This line was changed by the example mod.)
```

At each game start the game reads `text.tsv` from every layer and merges them; where two give the same key, the higher
layer's text wins. A table that cannot be read is skipped with a warning in the log (`data/logs/shin.log`).

| Key | Changes | Applied |
|---|---|---|
| `msg:<number>` | a line of the story, by its message number | as the script shows the line |
| `choice:<address>` | a choice's title | as the script shows the choice |
| `choice:<address>:<n>` | a choice's option `n`, counted from 0 | as the script shows the choice |
| `chapter:<address>` | an episode or chapter title (`SAVEINFO`) | as the script sets it |
| `tip:<n>:title`, `tip:<n>:content` | tip `n`, counted from 0 | when the script file loads |
| `char:<n>:<segment>:name`, `char:<n>:<segment>:description` | an entry of the Characters screen | when the script file loads |
| `music:<n>` | music track `n`'s title | when the script file loads |
| `exe:<address>` | a menu or dialog text the engine keeps in its executable | when the text is shown |

Addresses are hexadecimal without `0x`. You rarely need to work them out:
`sdu scenario export-text <main.snr> <file>` writes every `msg:`, `choice:`, `chapter:`, `tip:`, `char:` and `music:`
key of the script with its current text. Copy the lines you want to change into your `text.tsv`. The message number is
also the one `shin --capture-messages` takes.

Lines, choices and chapter titles are replaced as the script runs, so the story, the backlog, loading and the save
slots all show the mod's text. A text table does not change the script's save points, so saves keep working with or
without it.

### Executable texts (`exe:` keys)

Menu words and dialog questions are not in the game data; the engine reads them from the game's executable
(`shin/src/asset/executable.rs`, `text_at` and `text_at_pointer`). These are the ones the port reads, with the English
patch's text:

| Address | English | Where |
|---|---|---|
| `710015b467` | `%dh %dm` (play time) | system menu |
| `7100164021` | `%dm` | system menu |
| `7100162ebe` | Go back to the title screen? | system menu |
| `710015c8eb` | Start reading from the selected line? | backlog |
| `710015dd4e`, `7100161aae`, `7100162105`, `7100163263`, `7100161ac7` | Current position, In-game position, Highlight position, Start, End | chapter list |
| `710015dd7a` | クイズ (the minigames' label) | chapter list |
| `710015fb2d`, `71001619f6`, `710015eedb` | Return to the last chapter?, Skip this chapter?, the Japanese skip-to-unread question | story |
| `7100162147`, `7100162fd0`, `7100162c2a`, `7100162c58`, `710015f8f8`, `71001632c1` | Place this bookmark…?, Move this bookmark…?, Continue reading…?, Remove this bookmark?, Unused bookmark, loading... | save menu |
| `710015f024` | Writing save data.@rPlease do not close the game. | saving |
| `710015f87a`, `7100161d8e` | Reset ALL settings to default?, the sleep notice | config |
| `7100161a50`, `7100161d57`, `7100163da3` | Yes, No, OK | dialogs |
| `710016468c`, `710016119c` | Start the game?, the "unlock all" warning | scenario select |
| `7100161ace`, `710015c930`, `710015f8dc` | damaged, newer and unreadable save notices | startup |
| `71001db528 + 8 × id`; evidence entries from `71001db270` | the murder mystery's testimonies and evidence (read through pointers) | `shin/src/layer/user/murderer/check.rs` |

## Story patches

A mod's `script.patch` changes the story script itself: it adds, replaces or removes instructions, and the game
recomputes every address in the script. The format is in `shin-core/src/format/scenario/script_text.rs`; the game
side is `shin/src/asset/script_patches.rs`.

### The listing

`sdu scenario export-script <main.snr> <file>` writes the script one instruction per line: the address, then the
instruction in RON (a Rust data notation). For example:

```text
000a97c8  Command(MSGSET((msg_id:301,auto_wait:true,text:"Rudolf@r...")))
```

A place something jumps to is marked with a line `L_<address>:`, and jumps name it the same way. Numbers are written as
integers or as register names such as `"$v0"`. The listing's header line `@script <hash>` identifies the script it was
made from. The English script's listing is about 38 MB.

### The patch format

```text
@script c600e23a623c4527
@insert 000a97c8
Command(MSGSET((msg_id:90001,auto_wait:true,text:"Kyrie@r\"A new line.\"")))
```

- `@script <hash>`: the script the patch was made for, copied from the listing's header. The hash is a fingerprint of
  that language's `main.snr`.
- `@replace <from> <to>`: the instructions from `<from>` up to, not including, `<to>` become the instructions that
  follow. With no instructions after it, they are removed.
- `@insert <at>`: the instructions that follow go before the instruction at `<at>`. Jumps to `<at>` reach the new
  instructions first.
- Instructions are written as in the listing. A leading address is ignored, so lines can be copied as they are.
- New code jumps to the game's code by `L_<address>`, and to places of its own by labels it declares as `name:` lines.

The example above adds a line before Episode 1's line 301. A new line needs a message number that the script does not
use yet, above the highest one `sdu scenario export-text` lists, so read flags and text tables do not confuse it with
an existing line. The game raises the script header's line count to cover it.

Check a patch with `sdu scenario apply-patch <main.snr> <out> <patches...>`. It applies patches the way the game does
and stops with the reason when they cannot apply. Unlike the game, it also stops on a patch made for another script
instead of skipping it.

### How the game applies patches

At each game start the game reads `script.patch` from every layer, top first, and applies them when the script
loads (about a second for the whole script):

- A patch made for another script (another language, or another version of the translation) is skipped with a
  warning in the log.
- The remaining patches are applied together. If they cannot all apply (two replacements overlap, an insert falls
  inside replaced code, or the game's code jumps into removed code), **none** of them is applied: the script stays
  unchanged and the reason is logged.
- Applying rewrites the whole script. Even outside the patched code, some lines re-encode their text in a shorter but
  equivalent form, so addresses after them shift. Nothing in the port depends on fixed script addresses: `choice:`
  and `chapter:` keys in text tables move with the code (`shin/src/asset/scenario.rs`), so a text table made from the
  unpatched script still works.

In the launcher, the Mods tab says which installed languages a story patch fits, or that it fits none
([launcher.md, Mods](launcher.md#mods)).

## Saves and compatibility

- **Saves.** A save stores how many save points the story has passed, and loading replays the script up to that
  count ([engine-internals.md](engine-internals.md) §14). Text tables and file replacements do not change the count,
  so they keep saves working. A story patch that adds or removes lines, choices or minigames moves the save points, so
  a save made with a different set of story mods can open in the wrong place. The launcher remembers which story mods
  each save was played with (`story-mods.txt` beside the save) and asks before Play when they differ. Keep one save
  per set of story mods.
- **Languages.** A story patch is made against one language's `main.snr` and is skipped for any other. A text
  table's `choice:` and `chapter:` keys are script addresses, which differ between the languages' scripts, so make a
  text table from the script of the language it is for.
- **Clashes.** Two mods replacing the same file: the higher one wins, and the Mods tab shows the overlap.
- **What the save can hold.** The save file stores the size of its persistent data (the values `SSET` writes and
  `SGET` reads, kept across playthroughs) and of its read-line, read-choice and unlock sets as 16-bit numbers. So a
  story patch can use persistent slots 0 to 65,471, and line, choice and unlock numbers 0 to 2,088,959. A value past
  these is not stored, and the game logs a warning (`PersistData::set` and `IndexSet::add` in
  `shin-core/src/format/save/`).
- **Achievements.** Starting the game with any mod marks RecompLauncher achievements earned in that run as Casual
  ([achievements.md](achievements.md)).

## What a mod may contain

A mod ships only what it adds or changes. A changed picture is still based on the game's art; whether to share it is
the modder's decision. The project's own tools and examples never include game files, and the example mod uses only
the port's own art (`examples/`).

## Status and history

The modkit was planned on 2026-11-28 as five steps, built on the `modkit` branch, and released complete in v0.4.0
(2026-11-29). Code comments still refer to the steps by number:

| Step | What | Described in |
|---|---|---|
| 1 | Mod folders, `--mod`, the launcher's Mods tab (`launcher/src/mods.rs`) | [How the game finds a mod's files](#how-the-game-finds-a-mods-files) |
| 2 | Common formats in place of the game's | [Formats a mod may use](#formats-a-mod-may-use) |
| 3 | Text tables | [Text tables](#text-tables) |
| 4 | Story patches | [Story patches](#story-patches) |
| 5 | The website's Modding page and `examples/example-mod/` | [What a mod is](#what-a-mod-is) |

`sdu` has been attached to every release since v0.4.0 ([Getting the game's files and the tools](#getting-the-games-files-and-the-tools)).

## Design decisions (2026-11-28)

1. **The whole workflow shipped at once.** Mod folders, common formats, text tables, story patches and the guide were
   released together in v0.4.0; no partial version was released.
2. **Mods run on the port only.** Nothing has to work on the original engine, so mods use the common formats above
   and `sdu` has no encode commands. This can be revisited.
3. **Installed from files only.** The Mods tab adds a mod from a `.zip` or a folder the player picks. There is no
   download list.
