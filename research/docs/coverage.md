# Documentation coverage

This page answers "is every part of the code documented, and where?". The tables list every crate and subsystem of
the repository and the documents that describe it.

- **Before**: the state at release v0.2.0 (November 2026), kept as a baseline. Rows for parts added after v0.2.0 show
  "–".
- **Now**: the state when this page was last updated, after the documentation pass that added
  [architecture.md](architecture.md), engine-internals §19-§22 and the module docs listed here.

Status values:

- **documented**: what the part does and how it fits is written down (a doc section, a README, or a module doc
  comment).
- **partial**: the part is mentioned, or only some of it is described.
- **missing**: nothing beyond the code itself.

Abbreviations: `EI §n` is section n of [engine-internals.md](engine-internals.md); `audit/…` is a report in
[audit/](audit/); a "module doc" is the `//!` comment at the top of the named source file. Source paths in the game
section are under `shin/src/`, and in the launcher section under `launcher/src/`.

## The game (`shin`)

| Subsystem | Where documented | Before | Now |
|---|---|---|---|
| App, scenes and scene switching (`app.rs`) | EI §15 (the original's scenes); [architecture.md](architecture.md) (Scenes, One frame); `app.rs` module doc | partial | documented |
| Frame loop: input → update → render → present | [architecture.md](architecture.md) (One frame); `shin-window/src/lib.rs` module doc | missing | documented |
| Story screen (`adv/mod.rs`): VM loop, task pool, story buttons | EI §10, §15; [audit/commands.md](audit/commands.md); `adv/mod.rs` module doc | documented | documented |
| Script commands (`adv/command/`, 49 used) | EI §10 (inventory, semantics); audit/commands.md (every command); `adv/command/mod.rs` module doc | documented | documented |
| Scene model (`adv/vm_state/`) | EI §14 (context fields); `vm_state/mod.rs`, `save.rs` module docs | partial | documented |
| Saving, loading, replay, restore (`adv/vm_state/save.rs`, `adv/restore.rs`, `savedata.rs`) | EI §14; module docs | documented | documented |
| HUD: scene and song titles, icons, notifications (`adv/hud.rs`) | audit/commands.md, audit/text.md; alignment-plan #7; module doc | documented | documented |
| Menus: dialog, system menu, hidden window, config, save/load, thumbnails, jump dialog, backlog, chapter list (`adv/menu/`) | EI §15, §17.1; module docs | documented | documented |
| Characters, Tips, manual (`adv/menu/chars.rs`, `tips.rs`, `manual.rs`) | EI §15, §17.1; module docs | documented | documented |
| Title flow: opening movie, title, scenario select, bridge; the title's background table, shared with the launcher (`shin-core` `format/save/title.rs`) | EI §15; module docs | documented | documented |
| Galleries: Picture, Music, Movie, Character Box | EI §15, §17.1; module docs | documented | documented |
| Gallery export (`export.rs`, port-only) | EI §19; `export.rs` module doc | partial | documented |
| Layer tree and containers (`layer/`: root group, screen, page, planes) | [audit/layers.md](audit/layers.md); [architecture.md](architecture.md); `layer/mod.rs` module doc | partial | documented |
| Layer properties, tweeners, wobblers | EI §2; audit/layers.md | documented | documented |
| Picture, bustup, tile and movie layers | audit/layers.md; EI §8, §16 | documented | documented |
| Rain layer | EI §6 | documented | documented |
| Quiz, cake game, culprit game, last choice | EI §13; module docs | documented | documented |
| Choice menu (`select_layer.rs`) | EI §12; module doc | documented | documented |
| Layer effects (blur, mosaic, raster, ripple, dissolve, ghosting) | EI §11; audit/layers.md | documented | documented |
| Transitions (`wiper/`) | EI §7; `wiper/mod.rs` module doc | documented | documented |
| Message window and text layout | [audit/text.md](audit/text.md); EI §10; `message_layer/mod.rs` module doc | documented | documented |
| Fonts (`asset/font.rs`, FNT format) | audit/text.md (which fonts, where); EI §22 (format) | partial | documented |
| BGM, sound effects, system sounds (`audio/`) | EI §10 (status bits, SEONCE, SYSSE), §15 (shared BGM); audit/systems.md; `audio/mod.rs` module doc | documented | documented |
| Voices, panning, lip-sync | EI §16 | documented | documented |
| Movies (`layer/user/movie_layer.rs`) | EI §8, §15 (transparent movies) | documented | documented |
| Assets: server, cache, ROM layering, `..` paths (`asset/`) | EI §3, §20; [architecture.md](architecture.md) (Assets); `asset/mod.rs` module doc | partial | documented |
| Asset location and `--patch-dir` languages (`asset/system/locate.rs`) | EI §20; README; launcher.md | partial | documented |
| Executable texts and IPS (`asset/executable.rs`) | EI §3, §20; module docs | documented | documented |
| Bindings and Controls screen (`bindings.rs`, `config_menu/controls.rs`) | EI §18; module docs | documented | documented |
| Button prompts (`ui/prompts.rs`) | EI §18; module doc | documented | documented |
| Confirm button option (`bottom_confirms`) | EI §18; `shin-input/src/lib.rs` module doc; README | missing | documented |
| Touch gestures and scrolling (`ui/gesture.rs`) | EI §17, §17.1; module doc | documented | documented |
| Touch effect (`ui/touch_effect.rs`) | EI §17.2; module doc | documented | documented |
| Port settings and the Advanced tab (`port_settings.rs`) | EI §18; module doc | documented | documented |
| Window modes, supersampling, frame cap | EI §18 (Rendering); `shin-window/src/lib.rs` module doc | documented | documented |
| Discord status (`discord.rs`, v0.3.2) | EI §18; module doc; README | – | documented |
| RecompLauncher achievements (`achievements.rs`, v1.1.0; Android v1.2.1) | [achievements.md](achievements.md); EI §18; launcher.md (RecompLauncher); [android-port.md](android-port.md); module doc | – | documented |
| Touch buttons, touch as an input device (`ui/touch_bar.rs`, v0.5.0) | EI §18 (Touch buttons); [android-fixes.md](android-fixes.md) §2; module doc | – | documented |
| Android: start-up, folders, settings, gallery exports, graphics backend (`android.rs`, `shin-android`, v0.5.0) | [android-port.md](android-port.md); EI §18, §19; module docs | – | documented |
| Quick save and quick load (`adv/mod.rs`, v0.6.0) | EI §14, §18 (Bindings) | – | documented |
| Screenshots (`App::save_screenshot`, `capture.rs`, v1.0.0) | EI §18 (Screenshots), §21; launcher.md (Screenshots) | – | documented |
| iOS: start-up, folders, settings, the launcher's page, the document picker, the share sheet, haptics, the lock screen's player, files from other apps (`ios.rs`, `ios/`, `phone.rs`, v1.0.0) | [ios-port.md](ios-port.md); EI §18, §19, §20; module docs | – | documented |
| Frame-rate independence | EI §18 | documented | documented |
| `--capture-messages` (`capture.rs`) | EI §21; alignment-plan.md; reverse-engineering-guide.md; module doc | partial | documented |
| Dev overlays and time control (`--dev`, `render/overlay.rs`) | EI §21; README | partial | documented |
| Other command-line flags (`cli.rs`) | EI §21; `shin --help` | partial | documented |

## Engine crates

| Crate / subsystem | Where documented | Before | Now |
|---|---|---|---|
| `shin-core` formats: ROM2, PIC4 | EI §4, §5; module docs | documented | documented |
| `shin-core` formats: BUP4, NXA1, SYSSE, SNR tables, executable, save, route, text encoding | module docs; EI §14, §22 | documented | documented |
| `shin-core` formats: MSK4, TXA4, FNT4 | one-line module docs → EI §22 | partial | documented |
| `shin-core` VM (`vm/`) | `vm/mod.rs` module doc; EI §10, §14 (random generator, replay) | documented | documented |
| `shin-core` text parser and layouter (`layout/`) | audit/text.md | documented | documented |
| `shin-core` time, ticks and tweens (`time/`) | EI §2 (tweeners), §18 (60 Hz frames); no prose on the easing types beyond audit/layers.md | partial | partial |
| `shin-render` (render passes, programs, pipelines, dynamic buffer, render textures) | crate doc (one line); [architecture.md](architecture.md); render programs in EI §7, §11 and audit/layers.md | partial | documented |
| `shin-render-shaders` (WGSL, build-time bindings) | module doc; [architecture.md](architecture.md); reverse-engineering-guide.md (Shaders) | partial | documented |
| `shin-render-shader-types` | module doc | missing | documented |
| `shin-audio` | module doc; [architecture.md](architecture.md) | partial | documented |
| `shin-video` (MP4, AAC, H.264 decoders) | `shin-video/README.md` (lists Media Foundation, GStreamer, VideoToolbox, MediaCodec); module docs of the decoders; EI §8; android-port.md (step 4, MediaCodec) | partial | documented |
| `shin-input` (keyboard, mouse, SDL3 controllers on desktop since v1.1.0) | module doc; [architecture.md](architecture.md) | missing | documented |
| `shin-input` on Android: touch, pinch, the Back button, controllers (`raw_input_state.rs`, `android.rs`, v0.5.0) | android-port.md (steps 2, 3, 5); EI §17, §18; `android.rs` module doc | – | documented |
| `shin-window` | module doc; [architecture.md](architecture.md) | missing | documented |
| The engine crates on iOS: controllers through GameController (`shin-input/src/ios.rs`), an output that can be paused (`shin-audio/src/ios_output.rs`), the launcher in the game's event loop (`shin-window`'s `Prelude`, `run_window_after`, `end_game`), v1.0.0 and v1.0.1 | ios-port.md; EI §8, §18; architecture.md; module docs and doc comments | – | documented |
| `shin-tasks` and the threads | `shin-tasks/README.md`; module doc; [architecture.md](architecture.md) (Threads) | partial | documented |
| `shin-primitives` | crate doc; [architecture.md](architecture.md) | partial | documented |
| `shin-derive` | per-macro docs; crate doc | partial | documented |
| Patched winit (`third_party/winit`, v0.5.0) | `third_party/winit/PATCHED.md`; android-port.md (step 5) | – | documented |
| `shin-asm` | `shin-asm/README.md` (work in progress) | documented | documented |
| `sdu` and its subcommands | README; crate doc; `sdu --help` (every subcommand); [architecture.md](architecture.md) | documented | documented |

## Launcher

| Subsystem | Where documented | Before | Now |
|---|---|---|---|
| Setup from the dump (`setup.rs`) | [launcher.md](launcher.md); module doc | documented | documented |
| Switch dump reader: NSP (PFS0), XCI (HFS0), NCA, keys, RomFS, BKTR, `.nup` (`nx/`) | launcher.md; module docs | documented | documented |
| Translations and languages (`langs.rs`) | launcher.md; module doc | documented | documented |
| Starting the game (`lib.rs` `launch`) | launcher.md (including `--fullscreen`) | partial (stale) | documented |
| Install, update, uninstall (`install/`), the move in from `%APPDATA%` (`home.rs`) | launcher.md; launcher/README.md; module docs | documented | documented |
| Auto-updater (signature check, `latest.json`) | launcher.md; launcher/README.md | documented | documented |
| Version history tab (`history.rs`) | launcher.md (Version history); launcher/README.md; module doc | missing | documented |
| Releases (`scripts/`) | launcher/README.md | documented | documented |
| Music player (`music.rs`, `ui/music.js`, v0.2.7) | launcher.md (Music); launcher/README.md; module doc | – | documented |
| Saves: slots, backups, several saves (`saves.rs`, v0.3.1) | launcher.md (Settings and logs); launcher/README.md; module doc | – | documented |
| Mods: folders, order, `--mod`, PNG/Ogg/folder forms, text tables, script patches (`mods.rs`, `locate.rs`, `server/mod.rs`, `text_table.rs`, `script_text.rs`; v0.4.0) | launcher.md (Mods); [modkit.md](modkit.md); module doc | – | documented |
| Linux and macOS: packages, home, updates (`install/other.rs`, `release-unix.yml`, v0.3.0) | launcher.md (Linux and macOS); [linux-macos-port.md](linux-macos-port.md); launcher/README.md | – | documented |
| Android: one app with the game, picked files, home, the update notice (v0.5.1), RecompLauncher on Android (v1.2.1) (`android.rs`, `gen/android`, `android/build-apk.ps1`, `release-android.yml`, v0.5.0) | android-port.md (steps 5, 6); launcher.md (Android); launcher/README.md | – | documented |
| Save progress for the Saves tab (`progress.rs`, v1.0.0); the title picture behind the launcher (v1.2.0) | launcher.md (Settings and logs: Progress, Title picture); launcher/README.md; module doc | – | documented |
| Moving a save to another device (`transfer.rs`, v1.0.0) | launcher.md (Settings and logs); launcher/README.md; module doc | – | documented |
| Screenshots tab (`screenshots.rs`, v1.0.0) | launcher.md (Settings and logs); launcher/README.md; module doc | – | documented |
| iOS: the page without Tauri, its bridge and the AltStore sources (`ios.rs`, `ios_tauri.rs`, `ui/ios-bridge.js`, `.github/workflows/ios.yml`, v1.0.0) | ios-port.md; launcher.md (iOS); launcher/README.md; module docs | – | documented |
| RecompLauncher: its home, the `--prepare` and `--play` command lines, `recomplauncher.json`, the portable release downloads (`recomp.rs`, v1.1.0; Android v1.2.1) | launcher.md (RecompLauncher); launcher/README.md; module doc | – | documented |
| UI (`ui/`) and design, and the website's (`site/`) | launcher.md (Design) | documented | documented |
| The launcher's own language (`ui/i18n.js`, `ui_language`, `tests/ui_texts.rs`) | launcher.md (The launcher's own language); launcher/README.md | – | documented |

## Research tooling

| Subsystem | Where documented | Before | Now |
|---|---|---|---|
| Ghidra scripts, symbol map, class inventory | [reverse-engineering-guide.md](reverse-engineering-guide.md); [class-inventory.md](class-inventory.md) | documented | documented |
| Comparison with the original (`tools/compare/eden_capture.py`) | reverse-engineering-guide.md; alignment-plan.md | documented | documented |

## Totals

| | Documented | Partial | Missing |
|---|---|---|---|
| Before | 42 | 20 | 6 |
| Now | 87 | 1 | 0 |

88 rows, 68 of which existed at v0.2.0. The launcher's "Starting the game" row counts as partial in the Before
column because its note on fullscreen was out of date.

## Not implemented, and documented as such

These parts of the original are not implemented in the port because Umineko's script never uses them, and the
documents say so (EI §2 and §10, audit/layers.md):

- the layer types Umineko never loads: Animation, Effect, FocusLine;
- the six wipers Umineko never uses (they crossfade instead, `shin/src/wiper/mod.rs`);
- the commands the script never uses, listed in EI §10 (they finish at once).

## Still open

- `shin-core`'s time module (ticks, tweens, easings) has no description of its own; the rules it implements are in
  audit/layers.md and EI §2.
- What the shared asset folder that `locate_assets` searches was meant to be (EI §20).
- The unanswered questions about the original, kept in EI §9 and in the last section of each audit report.
