# Modkit: the plan

Whether players can make mods for the port, what is in the way, and the order to do it in. Written 2026-11-28;
progress is under "Status" below. File references are as of v0.3.2. The decisions are at the end.

A mod here means anything that changes what the game shows or plays without changing the engine: pictures, sprites,
music, voices, movies, text, and at the far end the script itself. Engine changes stay Rust code in this repository.

## Where it stands

**Loose files already override the game's.** The game builds one file system from layers, first match wins
(`shin/src/asset/system/locate.rs`, `LayeredAssetIo` in `asset/system/server/mod.rs`):

1. a `patch/` folder, then `patch.rom`, both in the language's folder (`--patch-dir`);
2. a `data/` folder, then `data.rom`, in the data folder.

A file put at the right path in `patch/` already replaces the original, in the game's own format. The Catbox English
patch is in effect a mod made this way: a `patch.rom` of 185 pictures, 15 texture archives, 2 sounds and its own
`main.snr`, plus its own `main` for the engine's built-in text.

**Every format can be read.** `sdu` (the repository's data tool) extracts from the player's own `data.rom` and
converts to common formats: `rom extract`, `picture decode` (PNG), `bustup decode` and `bake` (PNG per part or per
state), `texture-archive decode`, `mask decode`, `font decode`, `audio decode` (WAV) and `remux` (Opus, lossless),
`sysse decode`, `scenario disassemble`. The game's data holds 105,970 `.nxa` sounds, 2,601 `.pic` pictures, 581
`.bup` sprites, 372 `.txa` texture archives, 232 `.mp4` movies, 30 `.msk` masks, 3 `.fnt` fonts and one script.

**The script writes back.** Every instruction type in `shin-core` can be written as well as read (`Instruction` is
`BinWrite`). A test on 2026-11-28 read all 446,935 instructions of the English `main.snr` and wrote each back: 446,810
came out byte for byte. The other 125 are message texts stored with a different but equivalent encoding choice.

**Missing:**

- **Nothing writes the game's formats.** `sdu` only decodes: no PNG to `.pic`, `.txa` or `.bup`, no audio to `.nxa`,
  no `.rom` packing.
- **One patch layer.** It belongs to the chosen language, and the launcher replaces it when the translation updates.
  There is no place for several mods side by side.
- **The script is one file.** `main.snr` (13 MB) holds every episode, and its jumps are absolute addresses into it.
  The assembler (`shin-asm`) knows 4 of the 59 commands (EXIT, WAIT, MSGINIT, MSGSET), and the disassembler's
  output is a debug listing, not something it reads back.
- **Built-in text lives in the program.** Menu words and dialog questions come from the game's `main` executable
  (`shin/src/asset/executable.rs`, `text_at`), not from the data.

## The order of work

### 1. Mod folders

- `mods/<name>/` in the data folder, each laid out like the game's data (`/picture/...`, `/bgm/...`), with a small
  `mod.json`: name, author, version, description.
- The game layers the enabled mods above the language (`--mod <folder>`, repeatable, highest first), using the same
  `try_with_dir` the patch folder uses.
- A **Mods** tab in the launcher: the installed mods, on/off, their order, "Open folder", and adding one from a `.zip`
  or a folder.

### 2. Common formats in

The engine is ours, so it can accept common formats where a mod puts them, instead of modders needing encoders:

- **Pictures:** a `.png` in place of a `.pic` (same name). The loader decodes the PNG into the same texture the PIC
  would give.
- **Sound:** an `.ogg` (Opus) in place of an `.nxa`, which already holds Opus; `audio remux` shows the mapping.
- **Texture archives and sprites:** a folder of PNGs plus a small JSON of what `sdu` decodes (the names and
  positions of the textures; for a sprite, its base, expressions, mouths and eyes), so decode, edit, then drop the
  folder in works.
- **Movies** are already `.mp4`; masks and fonts last (few files, rarely modded).

Mods run on the port only (decision 2), so `sdu` needs no `encode` commands for now.

### 3. Text mods

- A text table per mod: message number to new text (`msg_id`, as `MSGSET` carries it), applied when the script loads.
  Typo fixes, retranslations and edited lines need nothing else.
- A table for the built-in text (`text_at` addresses to new text), so menus and dialogs can be changed too.
- `sdu scenario export-text` writes the current lines as a table to start from.

### 4. Script mods

- A readable script format that the disassembler writes and the assembler reads back, with jumps as labels, so code
  can be added or removed and the addresses are worked out again. The round trip above shows the writing side works;
  what is missing is the text form of all 59 commands.
- A mod then ships the changed script, or a patch to it (added and replaced blocks by label), so that two mods
  editing different scenes can both apply.

### 5. Documentation and an example

- A modding guide on the website: extracting, the folder layout, what each format needs.
- An example mod of the port's own making (a recoloured menu picture and one changed line), with no game files in it.

## Status

Work happens on the `modkit` branch and stays unreleased until all five steps are done (decision 1).

- **Step 1, mod folders: done (2026-11-28).** `--mod <folder>` (repeatable, first on top) layers folders above the
  language (`locate.rs`, `LayeredAssetIo::try_with_dir_on_top`); the launcher's Mods tab adds mods from a folder or
  a `.zip`, turns them on and off, orders and removes them, and says which mods replace files of the ones below
  (`launcher/src/mods.rs`; launcher.md, Mods). Mods still need the game's own formats until step 2.

## Risks

- **Saves.** A save holds a count of save points passed, and loading replays the script to it (engine-internals §14).
  Text mods keep the count and so keep saves working; a script mod that adds or removes lines, choices or minigames
  moves it, and saves made without the mod can land elsewhere. The launcher's several saves help: one save per mod
  set, and a warning when a save was made with other script mods.
- **What a mod may contain.** A mod ships only what it adds or changes. A changed picture is still based on the
  game's; whether to share it is the modder's call, but the kit itself never bundles game files, and the example mod
  uses only the port's own art.
- **Mods that clash.** Two mods replacing the same file: the higher one wins, and the Mods tab says which files
  overlap.
- **Translations.** A script mod is made against one language's `main.snr`; it is marked with that language and
  refused with another.

## Decisions (2026-11-28)

1. **The whole workflow before the first release.** Steps 1 to 5, script mods included, ship together; no partial
   modkit is released.
2. **Mods run on the port only.** Nothing has to work on the original engine yet, so mods use the common formats of
   step 2 and `sdu` gets no `encode` commands. This can be revisited later.
3. **Installed from files only.** The Mods tab adds a mod from a `.zip` or a folder the player picks; there is no
   download list, as no mods exist yet.
