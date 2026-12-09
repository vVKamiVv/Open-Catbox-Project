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

Because the port controls the engine, it can accept common formats where a mod puts them, instead of modders needing encoders:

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
- An example mod of the port's own making (a menu picture and one changed line), with no game files in it.

## Status

Work happened on the `modkit` branch until all five steps were done (decision 1); released in v0.4.0
(2026-11-29).

- **Step 1, mod folders: done (2026-11-28).** `--mod <folder>` (repeatable, first on top) layers folders above the
  language (`locate.rs`, `LayeredAssetIo::try_with_dir_on_top`); the launcher's Mods tab adds mods from a folder or
  a `.zip`, turns them on and off, orders and removes them, and says which mods replace files of the ones below
  (`launcher/src/mods.rs`; launcher.md, Mods).
- **Step 2, common formats: done (2026-11-28).** A mod folder (or the language's `patch/`) may hold, in place of a
  game file at the same path:
  - **a picture** `name.png` for `name.pic`. It is cut into blocks as the game's pictures are (`image_blocks`) and
    placed as the game's picture was when it is the same size, else around its centre.
  - **a sound** `name.ogg` (Ogg Opus, mono or stereo, every packet the same length: encoders' default) for
    `name.nxa`. A `LOOPSTART` tag (samples) sets where looping music starts again (`read_ogg_opus`).
  - **a texture archive** as a folder `name/` for `name.txa`: each `<texture>.png` replaces the texture of that name,
    the rest stay the game's; other files there are left alone, as the folder may also hold pictures (`title/` holds
    `/title.txa`'s textures and `/title/bg01.pic`'s PNG) (`texture_archive.rs`, `read_archive`).
  - Several mods' folders for the same texture archive or sprite stack, the higher one's PNGs winning.
  - `text.tsv`, `script.patch` and `mod.json` may start with a UTF-8 byte-order mark.
  - **a sprite** as a folder `name/` for `name.bup`, with the PNGs `sdu bustup decode` writes: `base.png`,
    `<expression>_face1.png`, `_face2.png`, `_mouth_<n>.png`, `_eye_<n>.png`. Only the parts given are built again
    (a part keeps the game's place and shape, and only the pixels the game draws come from the PNG); the rest stay
    the game's blocks (`bustup.rs`, `read_sprite`).

  The lookup is `LayeredAssetIo` (`read_from_layers`, `common_format`): at each folder layer the game's name is
  looked for first, then the common form, which then carries the game's own file from the layers below. The
  galleries' Save buttons read the same forms. Checked on Episode 1 line 301 against captures of the unchanged game:
  a PNG background, the message box textures and a sprite's parts from `sdu`'s output draw identically (0 pixels
  over 2 %); a whole sprite base in a PNG differs in about 160 pixels at the game's half-pixel tile seams.

  On the way, `sdu`'s picture and sprite decoders, the sprite bake and the galleries' saved pictures were one pixel
  off (each block's texture border pasted at its position), and the sprite tidy-up cleared each part's last drawn
  row and column: all now draw blocks as the game does (`picture::draw_block`).
- **Step 3, text mods: done (2026-11-28).** A mod's `text.tsv` (at its root, as the language's `patch/` may also have)
  changes texts without touching the script: one `key<TAB>text` per line, `#` for comments, `\n` for a line break,
  the game's markup (`@r`, `@v…`) kept as the script has it. Every layer's table is read at startup and merged, a
  higher mod's entry winning (`shin/src/asset/texts.rs`; the format in `shin-core/src/format/text_table.rs`).

  | Key | Text | Applied in |
  |---|---|---|
  | `msg:<number>` | a line, by message number (what `--capture-messages` takes) | the script VM (`Scenario::set_texts`) |
  | `choice:<address>`, `choice:<address>:<n>` | a choice's title and option `n` | the script VM |
  | `chapter:<address>` | an episode or chapter title (`SAVEINFO`) | the script VM |
  | `tip:<n>:title`, `tip:<n>:content` | tip `n` | the scenario's tables, when it loads |
  | `char:<n>:<segment>:name`, `…:description` | the Characters screen | the scenario's tables |
  | `music:<n>` | music track `n`'s title | the scenario's tables |
  | `exe:<address>` | a text the engine keeps in its executable | `executable::text_at`, `text_at_pointer` |

  Lines, choices and chapter titles are changed as the VM issues their commands, so playing, the backlog, loading
  and the save slots all see the mod's text; the save-point count is untouched, so text mods keep saves working.
  `sdu scenario export-text <main.snr> <text.tsv>` writes every key of the script with its current text (the English
  script: 72,958 lines, 147 choice entries, 236 chapter titles, 68 tip entries, 876 character texts, 224 music
  titles; no key twice). Checked: line 301 of Episode 1 shows a mod's text in the game; run on the real script, a
  table changes a chapter title by address, a tip and a music title.

  The executable's texts the port reads, for `exe:` keys:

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
  | `71001db528 + 8 × id`, evidence entries from `71001db270` | the murder mystery's testimonies and evidence (pointers) | `murderer/check.rs` |
- **Step 4, story mods: done (2026-11-28).** A mod's `script.patch` changes the script itself: it adds, replaces or
  removes instructions, and the game works out every address again (`shin-core/src/format/scenario/script_text.rs`;
  the game side `shin/src/asset/script_patches.rs`).
  - **The listing.** `sdu scenario export-script <main.snr> <file>` writes the script one instruction per line,
    address first, in RON: `000a97c8  Command(MSGSET((msg_id:301,auto_wait:true,text:"Rudolf@r...")))`. A place
    something jumps to is marked `L_<address>:`, and jumps name it so. Every instruction type has this text form
    (serde on the instruction types; numbers as integers or register names like `"$v0"`); all 446,935
    instructions of the English script write and read back unchanged. The listing of the English script is 38 MB.
  - **The patch.** `@script <hash>` (from the listing's header) names the script it was made for; `@replace <from>
    <to>` replaces the instructions from one address up to, not including, another (with none: removes them);
    `@insert <at>` puts instructions before one, and jumps to that address reach them first. Instructions are
    written as in the listing (a leading address is ignored, so lines can be copied), and a patch's own code jumps
    to its own `name:` labels or to `L_<address>` in the game's. For example, a line before Episode 1's line 301:

    ```text
    @script c600e23a623c4527
    @insert 000a97c8
    Command(MSGSET((msg_id:90001,auto_wait:true,text:"Kyrie@r\"A new line.\"")))
    ```

    New lines take message numbers above the script's highest (72,967 in the English script), so read flags and
    text tables do not mix them up. `sdu scenario apply-patch <main.snr> <out> <patches...>` applies patches as the
    game does, to check one.
  - **Applying.** At startup the game reads every layer's `script.patch` (top first). One made for another script
    (another language or version) is skipped with a warning in the log; the rest are applied together when the
    script loads (about a second for the whole script): replacements that overlap, inserts inside replaced code
    and the game's jumps into removed code are refused, and then the script is left unchanged and the reason
    logged. The header's size and highest message number are updated.
  - **The launcher.** The Mods tab says which installed languages a mod's story patch was made for (by the
    script's hash), or that none fits. Each save remembers the story mods it was played with (`story-mods.txt`
    beside it); pressing Play with others asks first, since a save's place is counted in save points, which added
    or removed lines move (engine-internals §14).
  - **Checked.** The patch above in the game: the new line shows before line 301, and line 301's frame is unchanged
    (0 pixels differ). On the English script with that patch, all 166,362 jump targets land on the same instruction
    as before (`relinks_a_real_script`, run with `SHIN_TEST_SCRIPT`). When patches apply, the whole script is
    written anew, and 125 lines take a shorter but equivalent encoding of their text, so addresses after them
    shift; nothing in the port depends on fixed script addresses (they appear only in logs and the developer
    overlay).
- **Step 5, the guide and an example: done (2026-11-29).** The website's Modding page (`site/modding.html`) covers
  installing, getting `sdu` and the game's files, the folder layout, each format, text tables, story patches and
  sharing. `examples/example-mod/` replaces the title screen's logo texture (`title/logo.png` for `/title.txa`'s
  `logo`, drawn from the launcher icon's wings and fonts) and line 110, the second of Episode 1, with a `text.tsv`;
  the Pages build offers it zipped as `example-mod.zip`. Checked in the game with the English script: the title
  shows the new logo in the game logo's place, and line 110 the new text.
- **`sdu` in the releases (2026-11-29).** So modders need no Rust, each release carries `sdu` too:
  `sdu-extractor-windows-x64.zip` (built and checked by `launcher/scripts/release.ps1` as `shin.exe` is), and
  `sdu-extractor-linux-x86_64.tar.gz` and `sdu-extractor-macos-universal.tar.gz` (a universal binary) from
  `.github/workflows/release-unix.yml`. The guide and the Downloads page link the latest ones. Up to v1.0.2 they were
  `sdu-windows.zip`, `sdu-linux.tar.gz` and `sdu-macos.tar.gz`; "extractor" in the name tells RecompLauncher they are
  a tool, not the game.

## Risks

- **Saves.** A save holds a count of save points passed, and loading replays the script to it (engine-internals §14).
  Text mods keep the count and so keep saves working; a script mod that adds or removes lines, choices or minigames
  moves it, and saves made without the mod can land elsewhere. The launcher's several saves help: one save per mod
  set, and a warning when a save was made with other script mods.
- **What a mod may contain.** A mod ships only what it adds or changes. A changed picture is still based on the
  game's; whether to share it is the modder's call, but the kit itself never bundles game files, and the example mod
  uses only the port's own art (`examples/`).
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
