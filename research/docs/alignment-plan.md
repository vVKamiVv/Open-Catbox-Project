# Aligning shin with the original engine: audit results and plan

Status checked against the code on 2026-12-08.

This page records how closely the port matches the original game, what was fixed to get there, and what is left.
"shin" here means this repository's engine (the Rust crates described in [architecture.md](architecture.md)); "the
original" is the Switch release's executable, version 1.0.3. Hex addresses such as `0x7100012430` are functions or
data in that executable, as loaded in Ghidra (base `0x7100000000`; see
[reverse-engineering-guide.md](reverse-engineering-guide.md)). Offsets such as `ADV+0x470` are fields inside one of
the original's objects. Eden is the Switch emulator the original is run in to compare screens with the port.

An audit in November 2026 compared every part of shin with the original, area by area. The full reports, with an
address for every claim, are in [`audit/`](audit/):
[commands](audit/commands.md) (script VM, commands, the story screen),
[layers](audit/layers.md) (layers, effects, transitions, shaders),
[text](audit/text.md) (message window, layout, fonts, the original's `TextObject` class) and
[systems](audit/systems.md) (menus, audio, video, settings, input, assets).

**The audit's verdict: align shin piece by piece instead of rewriting it.** Its core already matched the original:
the VM run loop; the split of each command into a model update (`apply_state`, the original's listener) and an
execute part; the message text layouter (line extents within 1 px of the original on captured lines); the layer
render programs 8-25 with their blend states and colour and alpha maths; the effect chain (blur, mosaic, raster,
ripple, dissolve, ghosting); and the mask wiper. The differences were either local or in a few structural places,
listed below.

How to read the table:

- Each row starts with its status today (**Done**), then "Audit found:", which is what the audit saw in November
  2026, not the port today.
- "Checked" means the finding was confirmed by reading shin's code again when the audit reports were merged into
  this page; the other findings come from the audit reports' own reading of both codebases.
- Size is the audit's effort estimate: S small, M medium, L large.
- Settings are named as in the save file: `v5` is the original's setting number 5 (`Settings` in
  `shin-core/src/format/save/mod.rs`).

## What the player notices most

| # | Finding | Area | Size |
|---|---|---|---|
| 1 | **Done** (voices play, pan to their bustups with setting v5 and drive the lip-sync; engine-internals §16). Audit found: **No voices**: `VoicePlayer::play` is an empty stub and VOICEPLAY only logs; 39,649 lines carry `@v`. Checked | systems, text | M-L |
| 2 | **Done**, voice and movie volumes included. Audit found: **Settings are parsed but never applied**: text speed 80 instead of v9 (default 50; text types 2.5 x too fast; checked), auto delay 80 instead of v10, no volume setting (BGM/SE about 1.4 x, system sounds 1.8 x louder than the Switch default), window opacity, voice-on-advance | systems, text | S each |
| 3 | **Done** (blinking is ported but Umineko's bustups have no eye frames; the mouth level is the original's 50 ms table, and voices pan to their bustups with setting v5). Audit found: **Bustups never blink or move their lips**: property 27 (set 154 times) is ignored; the original blinks every `(1 − r²)·240 + 80` ticks and moves the mouth with the voice level (`0x7100036a00`) | layers | M |
| 4 | **Done** (rollback, the chapter jumps and event skip too; event skip checked in play in an Episode 1 event, by B and by a long press). Audit found: **Skip has none of the original's rules**: a held Ctrl instead of the R/L toggles with sounds and icon; it ignores events, unread lines (v11) and the system flag; read lines are never recorded; instant commands can't see it (fades not zeroed, one-shot SEs still play). Checked (held Ctrl) | commands, systems | M |
| 5 | **Done.** Audit found: **Event lines wait for a click**: MSGSET passes no flags (`read | event << 1`), so the 72 event lines don't play by themselves. Checked (flags empty) | commands | S |
| 6 | **Done.** Audit found: **MSGCLOSE closes the box mid-line** after an un-waited line (35 places in the script `main.snr`, e.g. at `0x31ce57`) | commands | S |
| 7 | **Done** (the scene and song titles, skip/auto icons, notifications and the event-skip hint, `adv/hud.rs`; the touch buttons a leftward flick slides in are drawn too, `adv/touch_buttons.rs`, `0x7100019580`). Audit found: **Banners missing**: the scene title (AUTOSAVE, bottom left, size 48, 240 frames), the song title (BGMPLAY, top left with ♪), and 123 "characters/tips updated" notifications with their sounds | commands, text, systems | M |
| 8 | **Done**: a re-issued loop keeps playing and takes the new volume (`0x71000f2580`); stops and crossfades last at least 4 frames (`0x71000f2b30`); voice focus ducks BGM and loops to 0.5 while a voice plays (setting v4, `0x7100010fb0`). Audit found: **Looping sound effects restart** when re-issued (about 750 places); the original keeps them and changes the volume. BGM crossfades and stops need at least 4 frames; voice focus (BGM and loops ducked to 0.5) is missing | systems | S |
| 9 | **Done.** Audit found: **Layer containers clear to opaque black** instead of transparent, so plane 1's 407 dissolves show black where plane 0 should show. Checked (`layer_group.rs:417/424`, `page_layer.rs:109`) | layers | S |
| 10 | **Done** in code (both now pass the parent's transform); on screen unverified. Audit found: **Screen shake and zoom applied twice** while a screen or page effect (ghosting, ripple, blur) runs: `screen_layer.rs`/`page_layer.rs` pass their own transform into the effect chain instead of the parent's (`0x71000e67f0`, `0x710009f360`) | layers | S |
| 11 | **Done** (layer banks still break ties between layers without an id, such as the screen and the message window). Audit found: **Layers with equal RenderPosition stack in reverse** (`0x7100081110`: lower layer id below) | layers | S |
| 12 | **Done**: the Check screen matches Eden line for line. Audit found: **Check and choice texts**: the wrong font (the original uses system.fnt, not newrodin-medium; this caused a 1.3 % width difference) and not justified | text | S |
| 13 | **Done.** Audit found: read lines, CG/BGM/movie unlocks and UNLOCK are not recorded (needed by skip, galleries, the title) | systems, commands | S |
| 14 | **Done**, transparent movies included (compared: the Episode 8 fire, below). Audit found: movies ignore their repeat flag (8 uses) and the volume settings | systems | M |
| 15 | **Done**: the opening movie, title, scenario select with its door bridge and curtain wipe, system menu, config, save/load with thumbnails, hidden window, the shared dialog, the backlog and its chapter list, the Picture, Music, Movie and Character Boxes, Characters, Tips and the manual, all compared with Eden; the original's touch gestures (drags, flicks, taps, long presses) on every one of them with the mouse; the shared BGM player. Audit found: no menus or game flow: title, save/load, config, backlog, system menu, scenario select, galleries | systems | L |
| 16 | **Done** (EXIT clears no layer banks, as in the original: `0x7100004b10` slides the touch buttons out, hides the banners and turns input off, and the title fades in over the last scene). Audit found, smaller (details in the audit reports): wobbler phase reset, wobble slots 44-55 rewired, negative shader `× param.xyz`, blend type 2 equation, MaskWiper scale flag 0x8, TextObject outline clipped by 1 px, SYSCALL 0's system flag, EXIT's teardown, auto mode, the nine unused commands that would panic | all | S each |

## Structural changes

The audit also proposed nine changes to shin's structure, each of which prevents a whole class of bugs rather than
one. The area in parentheses, such as (systems), is the audit report the item came from; the text after "Done"
says what was built.

1. **One settings/Global handle owned by the app**, read by every subsystem as the original reads its global pointer at
   `0x71002264f0` (systems). Done as far as it prevents bugs: one accessor (`App::save_data`/`save_data_mut`) reaches the save
   data whichever scene holds it, and `AdvState::apply_settings` hands the settings to the message layer and the
   sound players every frame, so none hard-code them. Kept as is: the data itself moves from scene to scene (in the
   ADV it is `vm_state.global`, which the VM commands write); making the app own it would change every scene's and
   command's signature for no change in behaviour.
2. **Skip/auto/wait state in the ADV** (`ADV+0x470..+0x494`) with `is_skipping`/`is_auto` exactly as
   `0x7100012430`/`0x71000122f0`, visible to every command's start (commands). Done (`adv/mod.rs`).
3. **One ADV overlay** drawn after the layers in the original order (`0x71000125a0`): fade, scene title, song title,
   skip/auto icons, notifications (commands). Done (`adv/hud.rs`).
4. **One TextObject type** with the original's parameter block and one font, building `LayoutParams` the way
   `0x7100101360` does (Justify, rubi 0.4 × size, width − padding) (text). Done: `TextBlock`
   (`layer/text_block.rs`) draws every text object (the HUD, menus, choices and the culprit game's Check text), all
   laid out from `text_block::object_layout` with the one `OUTLINE`; `hud::text_layout` adds the port's word wrap
   for the HUD and menus. The exception is the backlog, which is the original's separate `MessageBrowser` and keeps
   its own 2.5 px outline (`adv/menu/backlog.rs`).
5. **One layer container implementation** instead of three drifting copies (`LayerGroup`, `PageLayer`,
   `ScreenLayer`), always passing the parent transform and clearing to transparent (layers). Done: what they share
   is one piece, `layer/stack.rs` (children in drawing order with their stencil values, the opaque pass top down,
   the uncovered-pixel clear, the transparent pass bottom up, the offscreen render, and the rule for when a
   container needs an offscreen pass). The three types stay, as in the original, and keep only what differs: which
   children are drawn (a plane's layer banks sorted by render position; the planes from the topmost opaque one up;
   the transition), the mask, and the screen layer's colour clear.
6. **One property table and blend ids as in the original** (layers). Done: the 90 property ids are one enum and
   their defaults are the original's table at `0x7100170e08`, checked value by value (`initial_value`, with a test);
   `ColorBlendType` documents the original's blend state ids (2-4 straight, 5-7 premultiplied, from the lookup tables
   `0x7100226840` and `0x7100226d58`).
7. **Audio gain computed every frame** (`setting × duck × tween`) as the original does, kira only mixing (systems).
   Done as far as it is useful: `setting × duck` is set on each track every frame and multiplies with the sound's own
   `fade × volume`, the original's composition. The fades run on the engine's `Tweener` (shin-audio's
   `AudioSound`), stepped every audio frame on the mixing thread rather than every video frame; moving them to the
   game thread would step the gain 60 times a second and could be heard as zipper noise.
8. **A scene and task framework** (one current scene, a task pool of menus with input priority) before any menu,
   and **input as the engine's bit mask** with a binding table for keyboard, mouse and gamepad (systems). Done:
   the scenes (`app.rs`), the ADV task pool (`adv/menu/mod.rs`) and the binding table (`bindings.rs`); input is an
   `EnumMap<AppAction, ActionState>` in the Switch's button roles (`shin-input/src/action.rs`), not a single bit mask.
9. **A side-effect-free replayer** reused by the backlog, save thumbnails, rollback and jump (systems, commands);
   the load replay (`replay_command`) is its seed. Done: one `replay` (`adv/mod.rs`) drives load, rollback, the
   chapter jumps, event skip, the backlog and the save thumbnails.

## Order of work

The work was done in this order; all six steps are finished (rows 1-16), and so are the structural changes.

1. **Quick fixes** across every area: the settings handle (structural 1) with text speed, auto delay and volumes;
   MSGSET flags; MSGCLOSE; transparent container clears; the double transform; the layer sort; the looping-SE rule;
   recording read lines and unlocks; the Check and choice font and justification.
2. **Voices**, then lip-sync and blinking on top of them.
3. **Skip and auto as on the Switch** (structural 2), with the story screen's controls and gamepad input (the input
   half of structural 8).
4. **Overlays**: scene and song titles, notifications, skip/auto icons (structural 3).
5. **Scene and task framework**, then config, system menu, save/load menus, title and scenario select, the backlog on
   the replayer (structural 9), galleries.
6. The smaller items of row 16, alongside the areas they touch.

Each fix followed the same steps: change the code from the original's addresses given in the audit reports, compare
with the original in Eden on screen, then update [engine-internals.md](engine-internals.md).

### Later fixes from a review of TODO comments

A review of the code's TODO comments against the original (November 2026) found four more gaps, all now fixed:

- A finished movie keeps its last frame. The original shows the movie's linked still picture, which is that frame
  (`0x71000c3400`).
- Each wobbler takes its own random seed (`0x71000c7220`), so a layer's random X and Y shakes no longer move together
  along a diagonal.
- WIPE gives its loader up to 5 ms of its own frame (`0x71000064b0`), so a wipe starts on the same frame as the WIPE
  command.
- A quiz's answer after loading a save (December 2026). QUIZ keeps the answer in the layer bank, whether the quiz was
  played or replayed, and the scene rebuild hands it to the restored minigame, which shows it at once
  (engine-internals §13, "After loading"). Checked in play on the Episode 8 Halloween quiz: answered B, saved at the
  answer and loaded, the screen shows B lit and A at half glow. The cake game, the last choice and the culprit game
  were not played through this way.

Checked in Eden afterwards: skipping ends a movie that does not repeat. Episode 1's `no81` (1.6 s) passes in 0.24 s
with skip on, between lines 3896 and 3897. The movie layer's fast-forward (`0x71000c33d0`) drops the player, which
ends the movie and its MOVIEWAIT and leaves the movie's linked still on screen. The port now does the same (0.06 s
there; before the fix it played the whole 1.6 s).

## What is left

- Row 10 (screen shake and zoom applied twice) is fixed in the code but not yet checked on screen.
- The comparisons listed at the end of [Effects compared with the original](#effects-compared-with-the-original):
  the cake game, the culprit game's screens and the last choice.
- The quiz answer after loading is checked only on the Halloween quiz; the cake game, the last choice and the culprit
  game still need the same check.
- Smaller known differences from the original are marked in the code with comments that start with `shortcut:`
  (48 at commit 6be658f). To list them, run `grep -rn "shortcut:" --include=*.rs shin shin-* sdu launcher/src`
  from the repository root. Some only concern features Umineko never uses, such as clipping (layer properties 61-65).
- Questions about the original that are still open: engine-internals §9 and the last section of each audit report.

## Effects compared with the original

How the captures were made:

- The original: Eden with `research/tools/compare/eden_capture.py`, which stops the game on the given line; for
  transitions, a quick series of screenshots of Eden's window after that line, taken with a tool that is not in the
  repository.
- The port: `shin --episode N --capture-messages <id>`, which plays through the episode's own set-up to the line. Do
  not use `--unsafe-entry-point` for this: it skips the start-up block, so sprites and the text box come out wrong.

"Line" numbers are the script's message ids, as `sdu` and shin show them. "Within 32" is the share of pixels whose
largest colour-channel difference from the original is at most 32 on the 0-255 scale (see [Accuracy](#accuracy));
"mean difference" is the average difference per pixel on the same scale; the records do not say how the mean combined
the three colour channels. The within-32 figures in this table come from the first captures, taken at Eden's 3x scale
and scaled down, and resampling cost them up to 0.7 points (one to two points on the menus). The Accuracy section
re-measured the same lines from 1x captures.

| Effect | Where | Result |
|---|---|---|
| Blur (property 66) on the background | Ep2 line 7652 | Match: mean difference 0.43 in the background, 99.9 % of the upper half within 32 |
| Whirl wipe (WIPE 8, with ghosting 900) | Ep2 after line 11555 | Match: same spiral and unwinding; the line after it, 11556, mean difference 0.81, 99.6 % within 32 |
| Butterfly summoning (pictures 862, 854, 856 and the golden glow) | Ep2 lines 11555-11556 | Same stages and look frame by frame |
| Glass wipe (WIPE 9) | Ep5 after line 32648 | Match: same flash, lighting (lit faces up, dark sides) and fade at the end; shard paths are random in both |
| Mosaic (property 67, 255 to 0 over 60 frames) | Ep5 after line 34483 | Match: the same block sizes frame by frame over the same 10 frames, the grid anchored top left; the finished pictures within 0.3 |
| Ripple (property 82) with ghosting on the screen layer | Ep8 line 61681 | Match: mean difference 1.36, 99.3 % within 32 |
| Looping transparent movie (no0011, the fire) | Ep8 line 64886 | Match: the same looping flames over the garden and the same shake (the capture tool's own screenshot came before Eden's first movie frame; live grabs show the fire) |
| Halloween party quiz screen | Ep8, question 2 | Match: same layout, no offset; mean difference 6.4 against a small window grab of Eden (the rest is the grab's resampling) |
| Dissolve (properties 68/69, mode 1) on the plane | Tea party 1 after line 7409 | Match: the same left-to-right sweep into blown-away dots over white, at the same pace; the dots themselves differ (random in both) |
| Raster (properties 76-78) with ghosting on the screen layer | Tsubasa story 1 after line 66579 | Match: the same fade to white and the same wavy edges building with the same curve (edge darkness 0 to 67 in both); matched frames within 3.6 |

Still to compare: the cake game, the culprit game's screens and the last choice. The cake and culprit games were
played through in Eden but not captured; the last choice has not been looked at in Eden. The culprit game's
testimony text was compared (it breaks lines mid-word in English as the original does, engine-internals §13).

## Accuracy

**100 %** (99.9999 % to four decimals). This is the mean, over every side-by-side comparison with a recorded
per-pixel figure, of the share of pixels that match the original. A pixel matches when its largest colour-channel
difference from the original's pixel is at most 32 on the 0-255 scale:

`accuracy = (1/N) × Σ share_i`, where `share_i` = pixels at most 32/255 away from the original's ÷ pixels compared,
for comparison i, and N = 6.

| Comparison | Within 32 | Left out |
|---|---|---|
| Blur (property 66), Ep2 line 7652 | 100 % | nothing |
| Whirl wipe, Ep2 line 11556 right after it | 100 % | the click marker (▼) |
| Ripple with ghosting on the screen layer, Ep8 line 61681 | 100 % | the click marker (▼) |
| Characters screen, Episode 1 | 99.9999 % (3 px) | the grab's rounded window corners |
| Tips screen, Episode 1 | 100 % | the grab's rounded window corners |
| Tips episode list on the title | 99.9998 % (5 px) | the corners and the header band's drifting floral pattern |

Measured on 2026-11-07. Conditions:

- Every comparison covers the whole screen at 1920x1080.
- The original was captured in Eden at a resolution scale of **1x**, which renders at the Switch's native resolution,
  so neither side is resized. In Eden's `qt-config.ini` this is `resolution_setup=3`, Eden's default. Umineko's
  per-game settings (`custom/01006A300BA2C000.ini`) use that global value.
- Animated parts are left out rather than timed: the click marker blinks and the header band drifts, so a capture
  catches them at a different moment on each side.
- The port's menus are grabbed from the screen. Windows 11 rounds the window's bottom corners, which changes a few
  pixels; those corners are left out.
- The port runs with **Button prompts set to Switch**, because the original shows the Switch's buttons.

The eight pixels that still differ (3 + 5 in the table) are single text-outline pixels, drawn black in the port and
dark grey (33-38) in the original.

How to capture:

- The original: `research/tools/compare/eden_capture.py`. For story lines, `--messages <ids>`, with Eden's GDB stub
  turned on and Eden restarted before each run (the script's header explains why). For menus, `--shot <file.png>`.
- The port: `shin --capture-messages <ids>` for story lines, and a screen grab for menus.

Do not capture the original at 3x: Eden's screenshot then has to be scaled down, and the resampling alone costs one to
two percentage points on text-heavy screens. The earlier figure of 99.7 % was measured that way.

What closed the gap from 99.7 %:

- 1x captures for the story lines.
- The speaker's name plate, whose end cap was drawn 24 px short. The original (`0x71000b2db0`) places it at
  `+0xf8 + 40 + 178`, then draws a cap 96 px wide.
- The window edges over scrolled text in Tips, Config and the backlog. The original fades the text out there (vertex
  colours, opaque at the edge and clear inside); the port had drawn them opaque.

The quiz and the title are not in the number. The quiz was never recaptured at 1x: its only comparison is against a
small window grab of Eden (95.7 % within 32, mean difference 6.4). The title's menu items depend on the save, so the
two sides do not show the same items.

Compared with the original and found to match, but left out of the number because no within-32 share was recorded
for them (only a mean difference, a frame-by-frame look, or random patterns that differ in both by design): the
glass wipe, the mosaic (finished pictures within 0.3), dissolve, raster (matched frames within 3.6), the butterfly
summoning, the looping fire movie, the Character Box (mean difference under 2), the story choices, the Check text,
the backlog (rows within 2 px), the title, scenario select, bridge, system menu, config, save/load, Picture, Music
and Movie Boxes and the manual (see engine-internals §12 and §15). To add a comparison: capture both sides as
described above, measure the within-32 share and add a row to the table above (and update N). The script that
measured the figures above is not in the repository, so write your own: for each pixel, take the largest of the three
colour-channel differences, then count the share of pixels at 32 or less.
