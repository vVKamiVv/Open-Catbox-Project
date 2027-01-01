# Umineko no Naku Koro ni Saku (Switch): engine internals

Notes on how the Nintendo Switch release of *Umineko no Naku Koro ni Saku ~Nekobako to Musou no Koukyoukyoku~*
(Entergram, title ID `01006A300BA2C000`) works internally, gathered while porting it to PC on top of
[DCNick3/shin](https://github.com/DCNick3/shin), an open-source reimplementation of the engine.

Everything here describes **behaviour and data formats**, verified against the original executable and assets.
No game code or assets are reproduced. Addresses refer to the v1.0.3 executable (`exefs/main`, NSO build ID
`7616F8963DACCD70E20FF3904E13367F96F2D9B3`) as loaded by Ghidra's Switch loader (base `0x7100000000`).

Status markers: **confirmed** (read from code and/or checked in-game), **inferred** (consistent with the code but not
fully traced), **open** (not known yet). Sections 18 to 21, and paragraphs that start with "Port-only", describe what
the port adds; nothing in them is in the original.

### How to use this document

This is a reference, not a tutorial. Before changing a subsystem, read its section here for what the original engine
does, then follow the "In the port" pointers to the Rust code that reproduces it. File paths without a crate are in
`shin/src/` (for example `adv/command/quiz.rs` is `shin/src/adv/command/quiz.rs`); shader paths starting with `wgsl/`
are in `shin-render-shaders/`. For the crates, the frame loop and the threads, read [architecture.md](architecture.md)
first.

Addresses written `0x71...` are functions or data in the original executable (see the base address above); they let
anyone re-check a claim in Ghidra and do not exist in the port. Shorter hex numbers are one of three things: script
addresses, i.e. offsets in the bytecode `main.snr` (the text says "script address" or names a script site, e.g.
`0x0a1124`); field offsets inside an object, written `+0x500`; or plain values such as program ids (`0x24`) and sizes.

"Compared with the original" or "in Eden" means the original game was run in Eden, a Nintendo Switch emulator, and
its screen or audio was compared with the port's at the same point of the story. `research/tools/compare/` holds the
capture scripts.

### Glossary

| Term | Meaning |
|---|---|
| ADV | The engine's story scene (`shin::ADV`): it runs the script, shows the message box and owns the layers. In the port: `adv/` |
| VM | The bytecode interpreter that runs `main.snr` and hands each command to the ADV. In the port: `shin-core/src/vm` |
| Command | One script instruction with an effect on screen or sound (`MSGSET`, `WIPE`, ...), a class `shin::ADV::<NAME>` in the original and a module in `adv/command/` in the port |
| Layer | Anything drawn on screen by the script: a picture, a character sprite (bustup), a movie, rain, a minigame. Created by `LAYERLOAD` |
| Layer property | One of the numbered values of a layer (position, colour, effects, ...) that `LAYERCTRL` sets and animates. Scripts store them ×1000: `1000` means 1.0 |
| Tweener | An animated value: start, target, duration and easing. Every layer property is one |
| Plane, layerbank | A plane is a separate set of layer ids (`PLANESELECT` picks the current one); scripts address layers by id on the current plane. A layerbank is the slot that holds one loaded layer (`adv/vm_state/layers.rs`) |
| Wiper | A screen transition (crossfade, mask wipe, shattering glass...), started by `WIPE` |
| Program | A shader program, by its index in the original's program table (§7); the port has a WGSL file for each one it uses |
| NVN | The Nintendo Switch's graphics API, which the original draws with. The port uses wgpu |
| Save point | A command where the game can be saved and loaded (§14) |
| Route | The results of choices, quizzes and SGETs in a save, in the order they happened (§14) |
| Persist data | Values kept across all playthroughs in the save file (unlocks, flags), read by SGET and written by SSET |
| Setting vN | The Nth setting in the save file, named in `shin-core/src/format/save/mod.rs` (for example `v11_disallowskipunread`) |
| Catbox | The fan English translation of this release; it ships its own `patch.rom`, `main` and IPS patch (§3) |
| Eden | A Nintendo Switch emulator, used to run the original for comparisons |

---

## 1. How to reproduce this research

1. Dump your own copy (base game + v1.0.3 update) and keys with your console.
2. Unpack the NSPs with `hactool` (`-t pfs0`), then extract the program NCA with the update applied
   (`--basenca=<base program nca> <update program nca> --exefsdir=... --romfsdir=...`).
   - hactool 1.4.0 rejects the 34-hex-digit `mariko_master_kek_source_*` lines of newer `prod.keys`; filter them out.
   - Pass `--disablekeywarns`, otherwise hactool prints console-unique keys.
   - Title keys come from the `.tik` files inside each NSP (encrypted title key at offset `0x180`, rights ID at `0x2A0`).
3. Load `exefs/main` into Ghidra 12.1.2 with [Adubbz/Ghidra-Switch-Loader](https://github.com/Adubbz/Ghidra-Switch-Loader)
   (loader "Nintendo Switch Binary", AArch64). Auto-analysis takes about 90 seconds.
   - On Windows, if Ghidra is launched from a packaged (MSIX) app, `%APPDATA%` is virtualized and Ghidra's OSGi script
     host fails ("The data file must be inside the data dir"); set `application.settingsdir`/`cachedir`/`tempdir` in
     `support/launch.properties` to a normal folder **without spaces**.
4. Helper scripts used for these notes live in `research/tools/ghidra_scripts/` (string cross-references, pointer search,
   vtable walking, decompile/disassemble at address, raw constant dumps).

The executable is **not stripped of RTTI**: C++ type names such as `N4shin9RainLayerE` are present, which makes it
possible to go from a class name to its typeinfo, its vtable and every virtual method.

---

## 2. Engine overview

See [class-inventory.md](class-inventory.md) for every class and [reverse-engineering-guide.md](reverse-engineering-guide.md)
for how to continue this research. How the port itself is put together (crates, the frame, threads) is in
[architecture.md](architecture.md); which document covers which subsystem is in [coverage.md](coverage.md).

### Architecture (from the RTTI class list) **confirmed**

The executable contains 284 classes with RTTI, 282 of them in namespace `shin`:

- **Script commands:** every bytecode command is a class `shin::ADV::<NAME>` (60 of them, e.g. `ADV::LAYERLOAD`,
  `ADV::WIPE`, `ADV::SELECT`), plus `ADV::Command` (base), `ADV::Context`, `ADV::First`, `ADV::HiddenWindow`, `ADV::SceneLoader` and
  `ADV::SystemMenu`, which are not commands.
- **Layers:** `Layer` → `DrawableLayer`/`NewDrawableLayer` → `TileLayer`, `PictureLayer`, `BustupLayer`,
  `AnimationLayer`, `SakuraAnimationLayer`, `EffectLayer`, `MovieLayer`, `FocusLineLayer`, `RainLayer`, `QuizLayer`,
  plus containers (`LayerGroup`, `PageLayer`, `ScreenLayer`), each with a matching `*LayerLoader`.
- **Transitions:** `Wiper` with `DefaultWiper`, `MaskWiper`, `TimedWiper`, `GlassWiper`, `RippleWiper`,
  `ScanlineWiper`, `ScrollWiper`, `TurnWiper`, `WaveWiper`, `WhirlWiper`, `ZoomWiper` (each with a loader).
- **Text:** `MessageLayer` (with `Block`, `Section`, `Voice`, `Sync`, `Wait`), `MessageTextLayouter`,
  `MessageTextParser`, `MessageBrowser` (backlog, with `ChapterSelector`).
- **Menus and modes:** `Title`, `ScenarioSelect`, `SaveMenu`, `SaveGame`/`LoadGame`, `ConfigMenu`, `ManualViewer`,
  `TipsMode`, `CharsMode`, `CGMode`, `BGMMode`, `MovieMode`, `BustupMode`, `TitleDemo`, `FirstBoot`.
- **Minigames/overlays:** `QuizLayer`, `MurdererLayer` (the "who is the culprit" game), `CakeLayer`, `LastLayer`.
- **Infrastructure:** `TaskPool`/`AsyncQueue`, `CachedAssets`, `SourceMedia`, `TXA4`, `Font`, `RenderTexture`,
  `DepthStencil`, `MaskTexture`, `Audio`/`VoicePlayer`/`BGMPlayer`, `Movie`, `Trophy`.

### What the port implements and what it leaves out

The audit of the port against the original is in [audit/](audit/); the prioritised list of differences it found, and
which are fixed, is in [alignment-plan.md](alignment-plan.md), whose Accuracy section gives the port's measured
likeness to the original.

| Area | Original | Port | Missing or stubbed in the port |
|---|---|---|---|
| Script commands | 60 | all 49 that Umineko uses (the other 11 are listed in §10) | SHOWCHARS (1 use, Episode 5) opens the Characters screen and waits for it, as the original; compared with Eden. TROPHY does nothing visible, as on the Switch; started by RecompLauncher it reports the PS4 trophy as an achievement ([achievements.md](achievements.md)). The commands Umineko never uses (TRANSSET, TRANSWAIT, VOICESTOP, BGMWAIT, MSGSYNC, LAYERSWAP, MASKUNLOAD, RESUME, RESUMESET) finish at once. SYSCALL 0 slides the touch buttons out and turns skip and auto off, as the original |
| Layer types (ids 0–9) | 10 | 7, all that Umineko loads: null (0), tile (1), picture (2), bustup (3), movie (6), rain (8), quiz (9) | Animation (4), Effect (5), FocusLine (7), none used by Umineko. Quiz (9) has all four minigames (§13); the culprit game's texts come from the player's executable (§3) |
| Wipers | 11 | 5, all that Umineko uses (Whirl and Glass compared with the original, §7) | Ripple, Scanline, Scroll, Turn, Wave, Zoom (none used by Umineko) |
| Systems | all menus and modes | all: adventure screen, saving and loading (§14), every scene and menu (§15), voices (§16), touch gestures and the touch effect (§17) | – |

- The engine's own C++ namespace is **`shin`** (from RTTI), the same name the open-source reimplementation chose.
- Game logic runs from a compiled bytecode scenario, `main.snr`. Layers (pictures, sprites, movies, effects) are created
  by `LAYERLOAD` and animated through numbered layer properties set by `LAYERCTRL`.
- Every layer type has a matching `*LayerLoader` class (`RainLayerLoader`, `FocusLineLayerLoader`,
  `AnimationLayerLoader`, `QuizLayerLoader`, ...); their typeinfos sit together around `0x71001da3f0`.
- Layer properties are stored as an array of 0x58-byte tweeners starting at offset `0x28` of the property block;
  reading a property evaluates the tweener (`0x7100074930` -> `0x71000bb400`) and returns the raw script value
  (e.g. `1000` for a default of 1.0). **confirmed**

---

## 3. File layout of the dump

| Path | Contents |
|---|---|
| `romfs/data.rom` | All game data (11.1 GB, ROM2 archive). SHA-256 of v1.0.3: `6d90eb0bacacf769a7e4634407622b047acd711c47debb28136d7bab3fd0e591` |
| `romfs/patch.rom` | Update data (26 MB in v1.0.3), layered over `data.rom` |
| `romfs/copyright.bmp` | Legal screen image |
| `exefs/main` | Game executable (NSO, compressed) |
| `exefs/sdk`, `subsdk0`, `rtld`, `main.npdm` | Nintendo SDK, libraries, loader, process metadata |

The fan English translation ("Catbox") ships its own 374 MB `patch.rom` (replacing the update's) plus a patched `main`
and an IPS patch for the same build ID. Text, UI textures and translated images live in the `patch.rom`; the engine
reads files from `patch.rom` first and falls back to `data.rom`. **confirmed**

The translation's `main` is byte-identical to v1.0.3's; all its executable changes are in the IPS32 patch (60
records, offsets = NSO image offset + `0x100`). They are the texts the engine keeps in the executable (the culprit
game's testimonies `0x71001db528` and evidence `0x71001db270`, the system dialogs, "Yes"/"No"/"OK"/"End"/"%dm") and one
code byte: `0x71000b39da` turns `orr w0, wzr, #0x20000` into `#0x100000`, a constructor's buffer of 128 KB raised to
1 MB (room for the longer English text). Nothing adds word wrapping: the layouter breaks between any two characters
unless a kinsoku rule (the Japanese rules against starting or ending a line with certain characters) forbids it, so
these texts, which have `@r` (a line break) only between paragraphs, wrap mid-word in the original too, as seen in Eden
for the culprit game's Check screen (§13). The port reads them from the player's executable and IPS (`--exefs`,
`SHIN_EXEFS`, or an `exefs` folder next to the assets; `shin/src/asset/executable.rs`). **confirmed**

Port-only: the HUD's texts (the system menu's scene title and play time, the scene and song banners) keep Latin
words whole (`LayoutParams::word_wrap`: no soft break between two Latin letters or punctuation marks), so a long
scene title does not break as "Valent / ine". Every other text breaks as the original does.

---

## 4. ROM2 archive format **confirmed**

Little-endian.

| Offset | Size | Field |
|---|---|---|
| `0x00` | 4 | magic `ROM2` |
| `0x04` | 4 | version, `0x00010001` |
| `0x08` | 4 | index length in bytes |
| `0x0C` | 4 | file data offset multiplier (`0x200`) |
| `0x10` | 16 | unknown |
| `0x20` | | index starts here |

The index is a tree of directories. A directory is a `u32` entry count followed by 12-byte entries:

| Size | Field |
|---|---|
| 4 | name offset, relative to the start of this directory; **bit 31 set = subdirectory** |
| 4 | data offset: for a subdirectory, `× 16` from the start of the index; for a file, `× multiplier` from the start of the archive |
| 4 | file size in bytes |

Names are NUL-terminated ASCII. Directories contain `.` and `..` entries.

Port-only: the reader (`shin-core/src/format/rom.rs`) refuses an archive whose index points to a directory it has
already read, or whose directories nest more than 64 deep. The first would make it read forever; the second would
overflow its stack.

---

## 5. PIC4 pictures: differential blocks **confirmed**

shin already documented the PIC4 container and its dictionary-encoded blocks. Blocks without the dictionary flag use
**differential encoding**, which the original Japanese data apparently never uses but the English patch does
(e.g. `picture/text001.pic`):

- After LZ77 decompression, the block is `height` rows of `align16(width × 4)` bytes, RGBA.
- Row 0 stores plain pixel values.
- Every following row stores, per channel, the **difference from the pixel directly above**, wrapping modulo 256.

---

## 6. Rain, snow and petals: `shin::RainLayer` **confirmed**

Layer type 8 is a general particle layer. Its vtable is at `0x71001ddf90` (19 entries, the RainLayer-specific ones are
`0x71000c9xxx`–`0x71000caxxx`); a secondary vtable at `0x71001de038` is followed directly by its texture-name table.

| Function | Address | Role |
|---|---|---|
| constructor | `0x71000c99a0` | `(kind, distance_a, distance_b)` from `LAYERLOAD` params 0–2 |
| update | `0x71000ca640` | pre-warm, then one simulation step if property 27 is non-zero |
| step | `0x71000c9df0` | spawn, move, wrap, remove |
| spawn | `0x71000ca0b0` | creates particles |
| render | `0x71000ca730` | draws every particle as a textured quad |
| sort | `0x71000cad00` | `std::sort` of particles by depth before drawing |

### Load parameters

| Param | Meaning |
|---|---|
| 0 | particle kind: `0` rain, `1` petals (`hanabira`), `2` snow, `3` gold snow (clamped to 0–3) |
| 1, 2 | distance range; swapped if reversed, each clamped to 100–10000 |

Textures come from `/effects.txa` (`rain` 10×380, `hanabira` 60×60, `snow` 60×60, `goldsnow` 60×60; the archive also
holds `breakup` 28×28 and `focusline` 256×48).

### Per-kind constants

| Kind | Quad (before scaling) | Bounding radius | Base fall speed (per frame) |
|---|---|---|---|
| rain | 8 × 300 (±4, ±150) | 150.053 | 400 |
| petals | 60 × 60 | 42.43 | 8 |
| snow, gold snow | 30 × 30 | 21.21 | 5 |

### Properties used

| Property | Use |
|---|---|
| 27 | simulation runs only while non-zero (default 1) |
| 73 `RainIntensity` | spawn rate (default 1000) |
| 74 `RainDirection` | tilt; `1000` = 60° (π/3), clamped to ±60° |
| 75 `RainSpeed` | **particle size**, not speed (default 1000) |

### Simulation (per 60 Hz frame; the original passes `dt` in frames)

1. `accumulator += RainIntensity × 0.001 × (max_distance / 1000) × dt`; spawn `floor(accumulator)` particles, keep
   the fraction.
2. Spawning one particle (RNG is `minstd_rand`, multiplier 48271, modulus 2³¹−1, mapped to `[0,1)` by `(x−1)/2³¹`):
   - `u1` → `distance = min + u1 × (max − min)`; `u2` → `lateral = u2 × max`.
     If `lateral > distance` the draw is rejected and retried (so particles at distance `d` survive with probability
     `d / max`: far particles outnumber near ones).
   - `scale = 1000 / distance` (no cap).
   - `tilt = T + T × (2·u3 − 1) × 0.1`, where `T` is the layer tilt from property 74.
   - `size = RainSpeed / 1000 × scale`; the quad is scaled by `size` and rotated by `tilt`.
   - velocity = `scale × size × base_speed × (−sin tilt, cos tilt)`, proportional to `scale²`, so near drops are
     both bigger and much faster.
   - start: `x = lateral / distance × 1920`, `y = −extent` (extent = `size × bounding radius`), then shifted back
     along the fall direction by `extent × vx / vy`.
   - petals additionally spin by a random angle in ±π (quad only, not the velocity).
   - depth key for draw order = `u1`.
3. Every particle: `y += vy`; if `y < 1080 + extent`, `x += vx` and `x` wraps into `[0, 1920)`; otherwise it is
   removed.
4. **Pre-warm:** the first update runs whole-frame steps until at least one particle has left the screen, so the
   effect is already in full flow when the scene appears.

### Rendering

- Space is 1920×1080 with the origin top-left, translated by (−960, −540) into the layer's centered space.
- Particles are drawn far to near; a particle crossing the left/right edge is drawn a second time on the other side.
- There is **no per-particle alpha**: brightness is the texture times the layer's colour (scripts fade rain layers
  with `MulColorAlpha`, e.g. 700 and 500 in Episode 1).

### Verification

Compared frame by frame against the original (Eden emulator) at the start of Episode 1's "Letter and Umbrella"
chapter: the rainy mansion exterior shown by `WAIT 240` at script address `0x10f2f5`, right after rain layers
100–1000 and 1000–2000 are loaded. Streak count (~25–35 on screen), lengths, tilt and churn match. The
re-implementation's streaks look slightly wider and brighter, most visibly on near drops.

What was ruled out as the cause (all **confirmed** to match the original):

- **Blend:** the renderer picks the blend state from `0x7100226840` → `int[3] {2,3,4}` by layer blend type, which is
  exactly the reimplementation's `ColorBlendType::Layer1..3` (straight alpha, `SrcAlpha / OneMinusSrcAlpha` for
  type 1). The same tables are used by the generic layer pipeline (`0x7100025f8c`) and other renderers.
- **Shader:** the program comes from `0x7100226838` indexed by the layer's fragment shader (default → program 8, the
  layer shader); with the default fragment shader it computes texture × layer colour, the same as a sprite draw.
- **Geometry and texture:** the quad is `(±4, ±150)` with UVs covering the whole 10×380 `rain` texture, whose alpha
  peaks at ~146/255 in the centre and falls off over ~6 columns.
- **Colour space:** both blend in gamma space (the reimplementation uses `Rgba8Unorm` on a non-sRGB surface).

A measurement over 3–4 frames (mean minus median luminance of a 640×540 region) gave 0.55 for the reimplementation
and 0.17 for the original; the sample is too small to tell a real difference from random near-camera drops.
**Open:** repeat with many more frames; if the gap is real, check whether the texture bound in the render function
(`*0x7100226850`, a global rather than the per-kind texture) is really the `rain` texture.

### How Episode 1 uses it

The first rain scene (Kinzo's study) sets up rain in a shared subroutine around script address `0x0a1124`:
three rain layers with distance ranges 100–1000, 500–1500 and 1000–2000, intensities raised to 3000 and 2000,
one layer's `RainSpeed` set to 500, and `MulColorAlpha` 700/500. The rain layers sit behind the room picture and in
front of the night-sky picture, so indoors the rain is only visible through the windows.

---

## 7. Transitions (wipers)

### Which ones the game uses **confirmed**

Counted over the whole English `main.snr` (`sdu scenario disassemble`, 24,710 `WIPE` instructions, all with a literal
type). "Sites" are `WIPE` instructions; some sit in shared helper subroutines that scenes call many times:

| `WIPE` type | Wiper | Sites | Notes |
|---|---|---|---|
| 0 | `DefaultWiper` (crossfade) | 24,500 | |
| 1 | `MaskWiper` | 29 | |
| 8 | `WhirlWiper` | 14 | one is in helper `0x0a0924` (duration as argument, also animates layer properties 56–60), called **127** times with 120 or 180 frames |
| 9 | `GlassWiper` | 167 | 3 of them in shared helpers below `0x0a2000` |
| 2–7 | `ScrollWiper`, `ZoomWiper`, `TurnWiper`, `WaveWiper`, `ScanlineWiper`, `RippleWiper` | 0 | present in the engine, never used by Umineko |

### Common structure **confirmed**

Every wiper class has a 9-entry vtable; class-specific code is in slots 0/1 (destructors), 3 (per-frame update, only
where needed), 4 (clone: copies the parameters), 5 (compare with another wiper of the same type) and 8 (render). The
shared base keeps elapsed and total time at `+0x1c`/`+0x20`; progress is `elapsed / total`
(`0x710011ba80`). Render receives the new and the old screen as textures. Drawing goes through global render state:
`0x71000cf720` sets the shader program id, `0x71000cf700` the blend state, `0x71000cf7c0(slot, data, size)` a uniform
block, `0x71000cf830` the vertex data, `0x71000cf740` a texture binding.

### DefaultWiper **confirmed** (render `0x7100062660`)

Full-screen quad, orthographic projection, both screens bound, progress in uniform 1, program `0x24`, opaque blend.

### ScrollWiper **confirmed** (render `0x71000efcf0`, unused by Umineko)

CPU-only. Two direction parameters (`+0x24` for the new screen, `+0x28` for the old one), each 1–8 =
+x, +x+y, +y, −x+y, −x, −x−y, −y, +x−y (0 = no movement; y points down). The old screen is drawn opaque, offset by
`p × direction` screen sizes; the new screen is drawn on top with straight alpha (program 2, blend 2), offset by
`(1 − p) × direction`, so it slides in.

### WhirlWiper **confirmed** (constructor `0x710011b410`, render `0x710011b770`, shader program `0x28`)

Parameters (from `WhirlWiperLoader` `0x710011c6c0`): `+0x24` direction = the command's integer parameter, `+0x28`
scale = `1 / float parameter`, or `1.0` when its magnitude is below a small epsilon (`0x710015aa98`). Umineko's only
use passes zeros, giving direction −1 and scale 1.

Render: one full-screen quad, old screen in texture slot 0, new screen in slot 1, opaque blend, uniform
`(p, d, 1.0, scale)` with `d = +1` if direction is 1, else −1. The fragment shader, per pixel with UV in [0, 1]:

1. `q = (uv − 0.5) × (1.0, scale)`, `r = |q|`.
2. `s = smoothstep(clamp(p, 0, 1))` (`t²(3 − 2t)`).
3. `ripple = smoothstep(clamp(1 − 2|p − 0.5|, 0, 1)) × sin(10π·r) × 0.3`, strongest mid-transition.
4. Rotate `q` by `(s·d + ripple)` full turns, divide by `(1.0, scale)` and add 0.5 back.
5. Output `mix(old, new, s)` sampled at that rotated UV.

Implemented in shin as `shin/src/wiper/whirl.rs`; compared with the original on screen (Ep2, after line 11555, with
ghosting 900): the same spiral and unwinding ([alignment-plan.md](alignment-plan.md#effects-compared-with-the-original)).

### GlassWiper **confirmed** (constructor `0x710006b930`, update `0x710006c980`, render `0x710006cae0`, shader program `0x29`)

Implemented in shin as `shin/src/wiper/glass.rs` + `wgsl/wiper_glass.wgsl`; compared with the original on screen
(Ep5, after line 32648): the lighting and the culling below match. Summary first,
then the details as they were worked out:

- `GlassWiperLoader` (`0x710011c740`) passes only the duration; Umineko's 167 uses all have zero parameters.
- Construction: seed `minstd_rand` from a system random source (`0x71000fc2c0`, reduced mod 2³¹−1, 0 → 1); time scale
  `+0x28` = 60 / duration; gravity `+0x2c` = 0.35. Lattice of 13 × 8 points, row by row, two random numbers per
  point: x = column × 160 + rand × 128 − 64, y = row × 154.2857 + rand × 123.43 − 61.71; then **all four edges** are
  pinned (left column x = 0, right x = 1920, top row y = 0, bottom y = 1080; pinned points still consume their random
  numbers). Each of the 12 × 7 cells gives two shards in this order: (top-left, top-right, bottom-left) and
  (bottom-right, bottom-left, top-right). Shard order is row-major, 24 per row.
- Per shard (random draws in this order): centre = triangle centroid + (rand × 80 − 40, rand × 77.14 − 38.57), z = −4,
  in centred world coordinates `(x − 960, 540 − y)` with y up; angular velocity per axis (x, y, z) =
  `(rand × 0.10471667 − 0.052358337) × scale`; linear velocity = `(cx × 0.4 / 60, cy × 0.4 / 60, 15) × scale`;
  vertical speed `+0x270` = `2 × (1080 − cy) / 1080`; rotation 0.
- Mesh: **18** vertices of 32 bytes (position xyz relative to the centre, normal xyz, uv), stitched by a 24-entry
  `u16` index list (`0x7100170be0`) into 8 triangles: front face (z = 0, i.e. +4 from the centre), back face (z = −8),
  three side quads. The 6 face vertices are front A, B, C and back A, C, B; the 12 side vertices are copied from them
  through the corner table `0x7100170bcc` (4 per side, each side with its own normal). All normals point **into** the
  shard: front (0, 0, −1), back (0, 0, +1), side AB `normalize((B − A) × (A − A'))`, BC and CA likewise. UV = lattice
  point × (1/1920, 1/1080). The ±0.4-cell jitter can push a lattice point across its cell's diagonal; the triangle
  then folds over its neighbour, and since the vertex order is fixed, that shard is inside-out (culling then shows
  its back faces). shin keeps that behaviour.
- Update `0x710006c980`: rotation += angular velocity × dt, position += velocity × dt, then the vertical speed is
  integrated piecewise over the normalised time `+0x30` (which advances by scale × dt): within a whole step y gains
  `segment × vertical speed`; at each whole-step boundary the vertical speed drops by the gravity. Over a transition
  that is 60 steps, so the shards rise briefly and then fall.
- Render `0x710006cae0`: new screen as a full-screen quad (program 2, blend 1 = opaque). If `p < 1`: cull state 2
  (`0x71000cf6e0`), old screen in texture slot 0, blend 2 (straight alpha), program `0x29`; uniform 2 = `(alpha, flash,
  0, 0)` with `alpha = 1` until `p = 0.75` then `1 − ((p − 0.75)·4)²`, `flash = (1 − 2p)/2` while `p < 0.5`, else 0.
  View-projection = perspective (`0x71000a1c40`: vertical FOV 0.99026656 = `2·atan(0.54)`, aspect 16/9, near 10, far
  10000) after a camera translation of z = −1000, so z = 0 lands 1:1 on the 1920 × 1080 screen. Per shard the model
  matrix is built row-vector style as `Rx · Ry · Rz · T(position)` (rotate about x, then y, then z, then move), uploaded
  as uniform 1, and `model · viewprojection` as uniform 0; one 24-index draw per shard; cull state is reset to 0 at
  the end.
- Shader `0x29`: vertex shader transforms by uniform 0, passes the UV through, rotates the normal by uniform 1 and
  computes `light = −0.1767767 × (n.y + n.z) + flash` (0.25/√2: a quarter-strength light along (0, 1, 1), which with
  inward normals lights faces turned up and towards the camera); fragment shader outputs
  `rgb = texture(old, uv).rgb + light`, `a = alpha`. At rest the visible front face gets +0.177 on top of the flash,
  so the old screen flashes white (+0.677) the moment it breaks and stays slightly brightened.
- Cull state: `0x71000cf6e0` stores an index that the state flush `0x71000cf980` looks up in the table at
  `0x7100233af8` (filled by `0x71000ce600`: 0 → 0, 1 → 2, 2 → 1, i.e. NVN cull none / back / front) and applies
  through an NVN polygon state together with a front-face value of 0. shin's `CullFace` enum has the same order
  (`None`, `Back`, `Front`), so the glass shards use `CullFace::Front`. Combined with the clip-space y flip that both
  engines apply, this hides faces turned away from the camera (confirmed on screen against the original).

Data layout and constant addresses (for anyone re-checking the numbers):

- Wiper object: seed `+0x24`, time scale `+0x28`, gravity `+0x2c`, normalised time `+0x30`, shard vector `+0x38`.
- Shards are 628 bytes (`0x274`): the 18 vertices (`0x240` bytes, uploaded per shard), position `+0x240..0x248`,
  rotation about x/y/z `+0x258..0x260`, linear velocity `+0x24c..0x254`, angular velocity `+0x264..0x26c`, vertical
  speed `+0x270`.
- Constants: 60 `0x710015a778`; lattice step 160 `0x710015a35c` and 154.2857 `0x710015a53c`; jitter scales 128
  `0x710015a798` and 123.43 `0x710015a79c`, offsets −64 `0x710015a37c` and −61.71 `0x710015a754`; centre offset 80
  `0x710015aa48`, −40 `0x710015a340`, 77.14 `0x710015a344`, −38.57 `0x710015a434`; 0.4 `0x710015a8ec`; spin
  0.10471667 `0x710015a4f4` and −0.052358337 `0x710015a5dc`; UV scales 1/1920 `0x710015a4bc` and 1/1080
  `0x710015a380`; projection 0.54 `0x710015a3d8`, FOV `0x710015aa68`, aspect `0x710015a71c`, far `0x710015a658`, camera
  z −1000 `0x710015a820`.
- Math helpers used here: `0x71000a2020` makes a vec3 (a bare `ret`: the arguments are already in `s0..s2`),
  `0x71000a1cf0` subtracts two vec3s, `0x71000a1d80` cross product, `0x71000a1d20` normalize, `0x71000a1b90` identity
  matrix, `0x71000a1bc0` orthographic matrix `(left, right, bottom, top, near, far)`, `0x71000a1c40` perspective
  matrix `(fov, aspect, near, far)`, `0x71000a1e10` / `0x71000a1e90` rotation about x / y (z is `0x71000a1f10`).
- Whirl's "unset" epsilon `0x710015aa98` is `FLT_EPSILON` (1.1920929e−7).

### Shaders **confirmed**

There are no shader files in the romfs: all 53 shader programs are embedded in the executable as NVN (Maxwell)
binaries.

- Static program table `0x71001de1c0`, 48 bytes per program; `+0` points to the vertex blob, `+8` to the fragment
  blob. Program id = index (e.g. 2 sprite, 8 layer, `0x24` default wiper, `0x28` whirl, `0x29` glass).
- Each blob: base offset at `+0x94`; control section at `+0xc0` (size `+0xcc`, kept on the CPU); GPU code at `+0xc4`
  (size `+0xc8`, copied to GPU memory). The setup loop is `0x71000cea50`; runtime program objects live at
  `0x710022d2f0` (stride `0x1f8`) and are bound by the state flush `0x71000cf980`.
- The code section starts with a 0x30-byte NVN header (magic `0x12345678`), then the Maxwell shader program header
  (SPH) and instructions; the compiler's literal pool (constant bank `c1`) follows the code (at `0x300` for these
  small shaders).
- Decompile with `ExtractShaders.java` + Ryujinx's `ShaderTools` (see the reverse-engineering guide).
- Default wiper `0x24` decompiles to a plain `mix(old, new, p)`, matching the reimplementation.

## 8. Movies **inferred**

Movies are H.264 MP4 files (`movie/*.mp4`), opaque or with a transparency mode; 1920×1088 High profile with B-frames
(the effect overlays `no80`–`no84` have 45–86 frames each, all of which decode fine).

Transparent movies (51) carry their alpha below the picture (§15); the port plays them with it, and the looping fire
(`no0011`, Ep8 line 64886) was compared with the original and matches
([alignment-plan.md](alignment-plan.md#effects-compared-with-the-original)).

Port-only, the ffmpeg pipe (**confirmed**): `spawn_ffmpeg.rs` must close ffmpeg's stdin explicitly. On Windows
`async-process` writes that pipe through a buffered background thread, and a pipe that is only dropped is not
flushed: under load (several movies at once, as in the game) a clip comes out truncated or empty and the movie layer
panics ("No frames available"). The ignored test `concurrent_decodes_yield_every_frame` (run it with
`SHIN_TEST_MOVIE=<path to an mp4>`) decodes a clip 40 times, four at once, and checks that every run gets every frame.

Port-only, the decoders (**confirmed**): `shin-video` demuxes the MP4 itself (`mp4.rs`), decodes AAC with
symphonia and picks the H.264 decoder at build time (`shin-video/src/h264_decoder/mod.rs`): on Windows, Media
Foundation's own decoder on one thread per movie, up to 8 frames ahead (`media_foundation.rs`), falling back to the
ffmpeg pipe when Media Foundation cannot be set up (the "N" editions without the Media Feature Pack); on Linux,
GStreamer when it has an H.264 decoder (`gstreamer.rs`, `linux.rs`); on macOS and iOS, VideoToolbox
(`video_toolbox.rs`, pictures put in display order). Each falls back to the ffmpeg pipe (`spawn_ffmpeg.rs`, Annex B
in, y4m out), and without ffmpeg the movies are skipped (`none.rs`). A decoder that starts but gives no picture skips
the movie too (`VideoPlayerHandle::new`): an ffmpeg that cannot run is only noticed then. iOS cannot start programs,
so there a movie VideoToolbox cannot decode is skipped. On Android, MediaCodec through the NDK (`media_codec.rs`, on
the game's thread); there is no ffmpeg there, so a phone without an H.264 decoder skips the movies. Frames
arrive as NV12 and are drawn by the `movie` / `movie_alpha` programs; the alpha of transparent movies is read from
the bottom half of the frame (§15).

---

## 9. Open questions

Things not yet known, collected from the sections below:

- What layer property 27 is for besides gating the particle simulation (§6).
- Whether the port's rain is really brighter than the original's, and which texture the original's particle renderer
  binds (§6, Verification).
- Where the seed of the dissolve effect's random numbers (layer field `+0x58`) comes from (§11).
- Whether a Switch save resumes on the same line in the port as on the Switch (§14).
- `FocusLineLayer` and `AnimationLayer` are unstudied, because Umineko never loads them.

Chapter titles (e.g. "Letter and Umbrella") are the AUTOSAVE scene-title banner ([audit/commands.md](audit/commands.md),
AUTOSAVE). `EVBEGIN`/`EVEND`, `NOTIFYSET`, `CHARS` and `TIPSGET` are described in the same audit.

---

## 10. Script commands: what Umineko uses and how they run

### Execution model **confirmed**

Each script command is a small object (`shin::ADV::<NAME>`) with a 5-slot vtable. Slot 4 is the execute function; the
ADV loop calls it every frame until it returns true (done), so waiting commands simply keep returning false. Slot 2
is the replay used while a save loads (§14). Slot 3, "skippable", tells the chapter jumps whether they may pass the
command (§15): it returns 1 for every command looked at except `EXIT` (0). Fields: `+0x8` the ADV context, `+0x10` the
scene/system context, arguments from `+0x18` in declaration order.

In the port (`adv/command/mod.rs`, one module per command): `StartableCommand::apply_state` first updates the scene
model (`VmState`) as the original's listener does; `StartableCommand::start` then acts on what is drawn and heard and
either finishes at once or returns an `ExecutingCommand`, which is updated every frame until it finishes (the
original's slot 4). `replay_command` stands in for both while a save loads (slot 2).

The VM hands each command to the ADV through a listener interface; the ADV constructs the command object in place at
ADV `+0x25a0`, stores it as the current command at `+0x2590` and destroys the previous one through `+0x2598`. For
MSGSET the listener entry is `0x71000007b0` (primary vtable slot 9), but the game calls it through the thunk
`0x7100000830` (this − 8, ADV's secondary base); both call the constructor `0x7100005140(cmd, vm, adv, args)`. Its
arguments: `+0` auto_wait (byte), `+4` message id (u32), `+0x10` text pointer. **Confirmed in Eden:** the message id
the game passes is the script's id **minus one** (the script's 109, "Nanjo: ......You've...", arrives as 108, and so
on for every line checked). The constructor checks that id against the read-message set (`0x71000d19f0`, at
`PTR_DAT_71002264f0 + 0x20`) to decide whether skip may pass the line, so read flags in save data are indexed by the
script's id − 1; mind this when the port reads or writes them.

### Static inventory of the English `main.snr` **confirmed**

Counted over the whole script (`sdu scenario disassemble`, 49 command types used), so missing features can be listed
up front instead of found one crash at a time:

| Commands | Uses |
|---|---|
| MSGSET 72,998 · WAIT 47,792 · MSGCLOSE 39,295 · WIPE 24,710 · SEPLAY 21,036 · LAYERCTRL 14,300 · MSGWAIT 11,245 · PAGEBACK 9,774 · LAYERUNLOAD 8,361 · MSGSIGNAL 6,374 · LAYERLOAD 5,036 · SEVOL 3,967 | the bulk |
| LAYERWAIT 2,142 · BGMPLAY 1,745 · PLANESELECT 1,311 · LAYERINIT 893 · BGMVOL 839 · MOVIEWAIT 825 · MSGINIT 781 · BGMSTOP 756 · NOTIFYSET 524 · CHARS 511 · PLANECLEAR 483 · SESTOP 283 · SAVEINFO 236 · SESTOPALL 202 · AUTOSAVE 188 · MASKLOAD 169 | common |
| SEONCE 148 · BGMSYNC 113 · VOICEWAIT 102 · VOICEPLAY 84 · EXIT 53 · UNLOCK 38 · EVBEGIN/EVEND 32 · TROPHY 28 · SELECT 25 · TIPSGET 21 · QUIZ 20 · LAYERSELECT 15 · SGET 4 · SSET 3 · WIPEWAIT 2 · SEWAIT 2 · SYSSE 1 · SYSCALL 1 · DEBUGOUT 1 · SHOWCHARS 1 | rare |

Never used: TRANSSET, TRANSWAIT, VOICESTOP, BGMWAIT, MSGSYNC, SEPAN, LAYERSWAP, MASKUNLOAD, RESUME, RESUMESET, NOP.

Other things checked the same way:

- Layer types loaded (`LAYERLOAD`): picture (2) 3,480, movie (6) 835, bustup (3) 578, tile (1) 93, rain (8) 31,
  quiz (9) 19. Animation, effect and focus-line layers are never loaded.
- Layer effects set to a non-zero value (`LAYERCTRL`): dissolve (68) 1,201, blur (66) 56, ripple (82) 43, mosaic
  (67) 7, raster (76) 4; property 70 never. Fragment-shader modes (property 24): mono 64, negative 4.
- `LAYERCTRL` flags: easings 0–4 only, plus `ff_to_current` (328) and `scale_time` (2); `delta` is never combined
  with a fast-forward flag and no unused bits are set.
- `LAYERUNLOAD` delays are always 0; `PAGEBACK` takes no arguments; the only unary VM operation used is negate.
- `SELECT`: 15 in the developer scenario-select menu (`NCSELECT`, around `0x09cc84`), 5 in a hint menu (`0xa9dd7e`–`0xa9e089`),
  5 real story choices titled "Choice" (`0xbf2abd`–`0xc1b32a`, e.g. "Kill" / "Don't").

### Sound status bits **confirmed**

The status that the *WAIT commands test against their mask (`0x71000f2fd0` for sound effects, `0x7100033e00` for
music) is: 2 = a sound is on that channel, +1 when a field at `+0xc` is 0, +4 / +8 / +16 = a volume / pan / speed
tween is still running. The port's `AudioWaitStatus` (`shin-core/src/vm/command/types/flags.rs`) uses the same bits
and calls the 1 bit `LOADING`: the stream has not started yet. Each frame the update `0x71000f3210` starts every sound
whose stream is ready and sets its `+0xc` field to 1, which clears the bit. The port starts every sound at once, so it
never sets `LOADING`. The voice status (`0x710011a980`) is 3 if any voice is in state 0, otherwise 2 if any is in state 1, otherwise 0.

### What the less common commands do **confirmed**

- `SEONCE` (execute `0x7100007320`): `(se, wait mask, volume, pan, 1000)`. In skip mode (`0x7100012430`) it ends at
  once without sound. Otherwise its first run plays the sound once, without loop or fade-in, on the first automatic
  channel (−1, −2, …) that is not playing, then it waits until that channel's status clears the mask (Umineko: 0 or
  1). The fifth argument is not read.
- `BGMSYNC` (`0x7100006e20`): done when no music is playing, or when the track position (microseconds,
  `0x7100033e70`) reaches `sync_time` frames of 1/60 s.
- `VOICEWAIT` (`0x7100007760`): done when the voice status clears the mask (always 2).
- `WIPEWAIT` (`0x7100006b30`): done when the page layer has no running transition (`0x71000e66e0`).
- `SYSSE` (`0x71000077d0`): id 0 plays the built-in sound named "horror" (string at `0x710015d64e`) from `sysse.bin`
  at the given volume (`0x71000272b0`); any other id does nothing; never waits.
- `EXIT` (`0x7100004b10`): first frame: the SYSCALL 0 fade, hide the banners, close the message box, stop the
  voice, fade and stop all sound effects, and start a 30-frame uninterruptible wait (`0x71000138d0`). Then, once the
  wait, the fade and the task pool are done, it leaves for the menus (`0x710000fab0`, `0x71000147e0`). The music is
  not stopped. The port does the same and returns to the title. The banner calls are `0x71000643c0` and
  `0x710009e4a0` ([audit/commands.md](audit/commands.md), EXIT).
- `SYSCALL` (execute `0x7100007c10`): ids other than 0 do nothing. Id 0 (`0x7100012550`), if the touch buttons are
  shown (flag `+0x4f8`), slides them out of view by tweening `+0x500` to 0 at 0.1 per frame, then clears that flag
  and the skip/auto mode (`+0x47c`). Its listener (`0x7100002ce0`) also sets whether the system (skip, auto, menus)
  is enabled from the second argument. It never waits. In the port: `adv/command/syscall.rs`.
- The **ADV wait timer** (context `+0x490` interruptible flag, `+0x494` frames left as a float): `0x71000138d0`
  starts it with `(interruptible, frames)`, `0x71000138f0` cancels it (skip mode), `0x7100013900` reports it active
  while frames > 0. `WAIT` (`0x7100005090`) is just "start it, cancel it while skipping, done when inactive"; `EXIT`
  uses it for its pause. An interruptible wait ends early on a confirm or down (or a tap) that the text did not take:
  the ADV listener then sets the frames left to 0 (`0x7100012194`). The port does the same (`adv/command/wait.rs`).
- `MSGCLOSE` (`0x7100005880`): closes the message box with its animation unless skipping (`0x71000b13a0`); with
  `wait_for_close` it stays until the close animation is over (`0x71000b19c0`).
- `LAYERLOAD` flags used by Umineko: 2 ("keep previous properties", 180 uses) and 2 + 1 ("don't block animations",
  4). The port handles both (`adv/command/layerload.rs`).
- Related: `SESTOPALL` (`0x7100007020`) uses the same skip test and drops its fade-out to 0 in skip mode; its
  stop-all (`0x71000f2d20`) also stops the automatic channels.

---

## 11. Layer effects

Every effect below (blur, ripple, mosaic, dissolve, raster) was compared with the original in Eden and matches; the
scenes used and the measurements are in [alignment-plan.md](alignment-plan.md#effects-compared-with-the-original).

### The effect chain **confirmed** (`0x71000762e0`, shared by every drawable layer)

Each frame, before drawing, a drawable layer (picture, bustup, movie, …) reads eight properties: blur radius (66),
property 70, mosaic size (67), raster amplitudes (76, 79), ripple amplitude (82), dissolve intensity (68) and ghosting
alpha (56). They are tweeners at `properties + 0x28 + id × 0x58`; the float ones are scaled by 0.001. If all are zero
and the layer doesn't otherwise need a separate pass, it is drawn directly. Otherwise:

1. It renders itself into an offscreen texture (virtual slot 16; for `shin::PictureLayer` `0x71000c6040`): bind the
   texture (`0x71000cf250`), clear colour to transparent black and stencil to 0 (`0x71000d0380(1.0, 5, 0, 0)`), and
   draw with **neutral** parameters (`0x7100072360`: both opaque and transparent picture blocks, colour (1, 1, 1, 1),
   blend type 1, default fragment shader) and stencil reference 1 (`0x71000731a0`). The layer's own colour, alpha,
   blend type and fragment shader are applied once, when the finished texture is composited. It returns the pass the
   composite belongs in: opaque only if the picture is fully opaque and its transformed rectangle covers all four
   screen corners (`0x7100072c80`), transparent otherwise.
2. Effects run on that texture in this order, each into a second texture that is then swapped with the first:
   blur (program `0x2b`, drawn twice), property 70 (`0x2c`), mosaic (`0x2a`), raster (`0x2d`), ripple (`0x2e`),
   dissolve (programs 2 and `0x2f`), ghosting (program 8 with blend 5, the previous frame).
3. The result is composited with the layer's colour, blend type and shader.

Render-state helpers used here: `0x71000cf250` set render target, `0x71000d0380` clear `(depth, flags, colour, stencil)`
with flags bit 0 colour, bit 1 depth, bit 2 stencil; `0x71000cf650` stencil state, laid out as
`{function, fail op, depth-fail op, pass op, write mask, read mask, reference}` with GL-ordered enums
(function 7 always, 5 not-equal; op 0 keep, 2 replace), the same order as shin's `StencilFunction` and
`StencilOperation`; `0x71000cf880` index data; `0x71000cffc0` indexed draw; `0x71000d0520` create a render texture.

In the port: `NewDrawableLayer::render_drawable_indirect` (default method) and
`NewDrawableLayerState::{pre_render, try_finish_indirect_render}`.

### Dissolve **confirmed** (property 68 = intensity × 1000, property 69 = mode)

The layer breaks apart into 20-pixel pieces, starting from the corner opposite the one the mode selects
(bit 0: right instead of left, bit 1: top instead of bottom). With `p = 1 − 3 × min(intensity, 1)` (1 intact,
−2 gone):

- **Intact part** (only while −1 ≤ p < 1): a right triangle in the selected corner with legs
  `L = (p + 1) / 2 × 2971.72` (`0x710015a724`), texture coordinates = position / (1920, 1080), drawn with the plain
  sprite program (2), opaque, writing stencil 1 (always / replace). Its three corners come from the index table
  `0x7100170f70` (`{0,3,2}`, `{2,1,3}`, `{0,1,2}`, `{0,1,3}` for modes 0–3 over the quad corners top-left, top-right,
  bottom-left, bottom-right).
- **Pieces**: a 96 × 54 grid of 20-pixel cells. For each cell (row by row), with `c'` = column (or 96 − column when
  bit 0 is clear) and `r'` = row (or 54 − row when bit 1 is set), distance `d = (c' + r') / 148` (`0x710015a9d4`) and
  cell progress `t = p + 2d`. Two `minstd_rand` numbers are drawn for every cell (seeded from the layer's field `+0x58`;
  its source is **open**): an angle and a radius. Cells with `t ≤ 0` or `t > 1.1` (`0x710015a43c`) are skipped; for
  `t ≥ 1` the piece sits still; below 1 it moves by `radius × (1 − cos((1 − t) × π/2))` in direction
  `(base + rand₁ × 0.48 − 0.24)` turns, `radius = rand₂ × 800 + 200` (`0x710015a6b4`, `0x710015a8b0`), with base 0.875,
  0.625, 0.125, 0.375 turns for modes 0–3 (away from the intact corner; y points down). Each piece is a square of side
  `32 t` (`0x710015a674`) around the cell centre, showing the picture patch at its starting position, masked by the
  "breakup" texture of `effects.txa` (looked up by name, string `0x710015e9f7`). They are drawn with program `0x2f`,
  blend 5 (premultiplied alpha) and stencil not-equal 1, so they never cover the intact triangle.
- Shader `0x2f`: vertices of 24 bytes (position xy, picture uv, mask uv); fragment = `texture(picture, uv) ×
  texture(breakup, mask_uv).a`.
- The diagonal distance slightly exceeds 1 in the corner cells, so at full intensity a few sub-pixel specks remain,
  in the original as in the port.
- The result always composites in the transparent pass.

In the port: `layer/new_drawable_layer/effect_passes.rs` (`apply_dissolve`) and `wgsl/dissolve.wgsl`.

### Blur **confirmed** (property 66 = radius × 1000)

Separable, at half resolution, four draws that each render into the second texture and swap it with the first:

1. Shrink (`0x7100078360`): the sprite program (2), opaque, draws the whole canvas into a half-size viewport
   (`0x71000cf3c0(target, no depth, width / 2, height / 2)`), i.e. the top-left quarter of the texture.
2. Horizontal pass, program `0x2b`, opaque, half-size viewport, reading uv 0–0.5: eight taps at `uv ± offsetᵢ` with
   offsets `(0.5, 1.5, 2.5, 3.5) × radius / 1920` and the result `Σ ½ wᵢ (tap₋ + tap₊)`, weights
   `(0.4041, 0.3147, 0.1909, 0.0902)` (bit patterns `0x3eceed6b`, `0x3ea127be`, `0x3e437dbe`, `0x3db8afdf`, summing to
   1; there is no centre tap).
3. Vertical pass, the same with offsets `/ 1080` along y.
4. Grow back (`0x7100078580`): the sprite program, opaque, full viewport, reading uv 0–0.5.

The target is not cleared, so taps that reach past the quarter read stale texels at the picture's right and bottom
edges, in the original as in the port. In the port a projection that maps the canvas onto the top-left quarter stands
in for the half-size viewport (`effect_passes::apply_blur`, `wgsl/blur.wgsl`).

### Ripple **confirmed** (properties 82 amplitude, 83 wavelength, 84 period)

One opaque full-canvas pass of program `0x2e`. Uniforms: centre (0.5, 0.5), scale (1, 1) (both constant),
`k = 1 / (int(property 83) × 0.001)` (0 when that is 0), amplitude `property 82 / 1920` and the running phase. Per
pixel: `d = (uv − centre) × scale`, `r = |d|`, `r' = r + amplitude × sin(2π k (2r − phase))`, sample at
`d / r × r' / scale + centre`: rings that travel outward as the phase grows.

The phase lives in the layer at `+0x54` and is advanced every frame by `0x7100078780`: `phase += dt / property 84`
(dt in 1/60 s ticks, skipped when property 84 is 0). The same function advances two raster phases, `+0x4c` by
`dt / property 78` and `+0x50` by `dt / property 81`. In the port: `NewDrawableLayerState::update`,
`effect_passes::apply_ripple`, `wgsl/ripple.wgsl`.

### Mosaic **confirmed** (property 67 = block size − 1)

Runs when `int(property 67) > 0`: one opaque full-canvas pass of program `0x2a`. With `n = int(property 67)` the
uniform block is `((n+1)/1920, (n+1)/1080, 1920/(n+1), 1080/(n+1))` and a centre `(0.5, 0.5)`. Per pixel:
`block = floor((uv − centre) × (1920, 1080)/(n+1)) + 0.5`, sample at `block × (n+1)/(1920, 1080) + centre`, so
blocks of `n + 1` pixels aligned on the picture centre, each showing its centre pixel. In the port:
`effect_passes::apply_mosaic`, `wgsl/mosaic.wgsl`.

### Raster **confirmed** (properties 76–78 horizontal, 79–81 vertical: amplitude, wavelength, period)

Runs when either amplitude is at least `DAT_710015aa98`: one opaque full-canvas pass of program `0x2d`, uniforms
`(p76/1920, p79/1080, 1080/p77, 1920/p80)` (a zero wavelength gives 0) and the phases `+0x4c`, `+0x50` (advanced as
described under Ripple). Per pixel:
`x' = uv.x + p76/1920 × sin(2π (uv.y × 1080/p77 + phase₄c))` and
`y' = uv.y + p79/1080 × sin(2π (uv.x × 1920/p80 + phase₅₀))`: the first wave shifts rows sideways and runs down the
picture, the second shifts columns and runs across. This confirms the port's horizontal/vertical property names.
In the port: `effect_passes::apply_raster`, `wgsl/raster.wgsl`.

## 12. Story choices **confirmed** (compared with the original on screen)

### The command

`shin::ADV::SELECT` is built by the ADV's listener slot 14 (`0x7100000d90`) and executed by `0x7100005ba0`. On its
first run it collects the option strings, builds a mask of options picked before (bit `i` set when bit
`choice_set_base + i` of the global seen-choices set at `PTR_DAT_71002264f0 + 0x38` is set) and creates a
`SelectLayer` (`0x71000f0070` → `0x71000f00f0`) with `choice_visibility_mask` and that mask. Every frame after, once
the layer has reported a pick, it sets that seen bit, stores `pick + 1` at `choice_index` of the choice table
(`+0x50`), writes the pick to `dest` and finishes. The 5 story choices (§10) use `choice_visibility_mask` 4095 or the
register `$v38`.

### The layer (`shin::SelectLayer`, vtable `0x7100222e58`)

- **Options:** one per set bit of the visibility mask, at most 12; bit 12 shuffles them (minstd_rand from
  `shin::randomSeed`). Each is a text object (below) laid out 1000 px wide at size 48 with a 3 px outline, and
  tinted (0.75, 0.75, 1, 1) when picked before, white otherwise.
- **Layout:** bar height = text block height + 16 (the block includes the outline on both sides); bars stacked
  32 px apart; the stack starts at `(1080 − total) × 0.35`. Text: anchored at its top centre at x = 960, 8 px below
  the bar's top.
- **Bar** (`0x71000f1280`): the `select` texture of `msgtex.txa` (1200 × 80) from x 360 to 1560, in three slices: an
  8 px cap from v 0–0.1 above the bar, the body (v 0.1–0.9) and an 8 px cap (v 0.9–1) below, drawn with blend 2 in
  white at the option's alpha. The highlight and the pick flash draw the same shape with `select_cur`, at
  alpha × hover × 0.5 and at the flash value.
- **Animation** (update `0x71000f0eb0`, states through a jump table at `0x710017504a`): the whole menu fades in by
  0.1 per frame, then (state 0) each option, 4 frames after the previous one, slides from x −300 to 0 (sine-out)
  and fades in over 20 frames, with the system sound `select`; state 1 waits for that; state 2 takes input. After
  a pick (state 3, once the flash is over) the other options slide to +300 (sine-in) and fade over 20 frames,
  4 frames apart, and the picked one fades over 30 frames after them; state 4 waits, then the pick is reported.
- **Input** (`0x71000f1740`, only in state 2 with the menu fully shown): up/down move the cursor with
  wrap-around and the sound `move`; the old highlight fades out at 0.1 per frame (10 frames), the new one in at 0.25 (4 frames). Confirm plays
  `seldecide` and flashes the option to 0.7 and back at 0.2 per frame (3.5 frames each way); with no cursor it plays `error`. Touch/mouse:
  a bar is hit between x 460 and 1460 (`0x71000f1940`); pressing on it moves the cursor and raises the flash,
  releasing over it picks, releasing elsewhere drops the flash (`0x71000f19e0`, `0x71000f1aa0`). The menu starts without a cursor unless a flag (`+0x79` bit 7) is set;
  played with a controller in Eden it starts without one.
- Tween flags, the same everywhere (`LayerCtrlFlags` in `shin-core/src/vm/command/types/flags.rs`): the low 6 bits
  pick the easing (0 linear, 1 sine-in, 2 sine-out); `0x40` makes the duration argument a rate per frame, so the step
  lasts |target − start| / rate frames (`0x71000bb620`); `0x80` makes the target relative to the current value, so a
  relative target of 0 holds the value for the duration (a delay); `0x100` restarts from the
  current value; `0x1000` marks a point where skipping stops fast-forwarding.

### The text object (constructor `0x7100100ea0`, layout `0x71001011d0` → `0x7100101360`, draw `0x7100101a90`)

Position, anchor (fraction of its size; the menu uses (0.5, 0)), scale, two text colours and an outline colour.
Layout parameters `(width, size, ?, outline mode)`: outline mode 1 draws a 3 px outline and pads the block by
3 px on every side (mode 2: 1.5 px, as in the message box); horizontal font scale 1.0. Unlike the message box,
the first line is not a speaker's name. In the port: `layer/text_block.rs` (`TextBlock`), `layer/select_layer.rs`,
`adv/command/select.rs`.

## 13. The quiz and the other minigames **confirmed** (behaviour from the code; the quiz compared with the original on screen)

### Layer type 9 is a family of minigames

The quiz layer loader (`shin::QuizLayerLoader`, build `0x7100084900`) switches on the first load parameter:

| Kind | Class | Constructor | Uses in main8 |
|---|---|---|---|
| 0 | `QuizLayer` | `0x71000c7640` → `0x71000c76a0` | 16 questions (`0xa49444`–`0xa6f189`), mask from `$v29` |
| 1 | `CakeLayer` | `0x7100043ef0` → `0x7100043f40` | once, `0xa44d3b` (the answer is ignored) |
| 2 | `MurdererLayer` | `0x710009a890` → `0x710009a8f0` | at `0xa96b4d`, parameter `$v36`; the answer indexes a jump table of scenes and the script loads it again, counting attempts in `$v37` and leaving after 100 (`0xaaa67e`) |
| 3 | `LastLayer` | `0x710006d280` → `0x710006d2d0` | once, `0xb59125`; the script branches on answer 0 |

Each comes with an `*OverlayLayer` that takes the input while a `QUIZ` command waits on it. The script always
loads them at layer 17, runs `QUIZ $v1, 17`, then `PAGEBACK` and `LAYERUNLOAD 17`.

Port-only: a minigame whose files won't load (a missing or broken `.txa`, or for the culprit game a bust, the fonts
or `systex`) is built as an empty layer and the error logged (`shin/src/layer/user/mod.rs`, `empty_for`), instead of
stopping the game. `QUIZ` then finds no minigame and answers 0 at once, as the original does with no minigame there
(`adv/command/quiz.rs`).

`LAYERLOAD` (`0x7100008770`) treats a quiz-type layer loaded over another quiz-type layer as "already the same"
whatever the parameters, and clears the layerbank's completed flag (`+0x3f84`); the script unloads the layer
between questions anyway.

### The command (`shin::ADV::QUIZ`, constructor `0x710000dcc0`, vtable `0x71001d3700`)

- The argument is a layer id on the current plane (resolved to a layerbank by `0x71000201f0`).
- Execute (`0x710000e020`): on the first run it finds the layer, `dynamic_cast`s it to the quiz layer base and
  installs the layer's overlay (vfunc `0x78`) as the input handler, takes a save snapshot (`0x710000f720`) and
  clears an ADV flag (`+0x480`). Every run after, it asks the layer for its result (vfunc `0x80`: a done flag and
  a value). Once done it writes the value to `dest`, records it in the save's command history (`+0x2da0`, 6-bit
  entries), stores it with a completed flag in the layerbank (`+0x3f84`/`+0x3f88`) and sets the ADV flag again.
- Replay: when a save made before the quiz is loaded, the command reads the recorded answer from the history
  instead of asking (`0x710000df50`, until the command counter `+0x2db0` catches up with the save's), and stores it
  in the layerbank as execute does.
- With no minigame at the layer, the answer is 0, recorded like any other.
- **After loading:** the scene rebuild (`0x7100019ea0`) calls slot 17 (`0x88`) of a restored quiz-type layer whose
  bank has the completed flag, with the answer. Each minigame then shows it at once, without animating, and marks
  itself done:
  - the quiz (`0x71000c8600`) moves the cursor's glow to the answer's button; the button it leaves keeps 0.5;
  - the cake (`0x7100045290`) lights the answer's slice, darkens the others and hides the finger and banner;
  - the last choice (`0x710006f890`) pans to the door picked (+960 for the left, −960 for the right,
    `0x7100165dd0`) with every view and flash faded out;
  - the culprit game (`0x710009b700`) opens the screen the answer came from: 0–5 the episode zoomed in
    (`0x710008eb80`), 6–26 the hint lit and scrolled to `max(0, min(index × 90 − 315, height − 720))` rounded down
    to a whole row (`0x7100092310`), 27–48 the family tree with the cursor on Confirm and, for 27, the culprits
    marked and Battler pointing, otherwise nobody marked and Battler troubled (`0x7100099790`).

  Save thumbnails (`ThumbMaker`, `0x7100103a70`) build their layers from records of their own and never call it,
  so a thumbnail shows the minigame unanswered. The port: `LayerbankState::quiz_answer`, `Minigame::restore`,
  `adv/restore.rs` (`for_scene`).

### The quiz (`shin::QuizLayer`, kind 0)

- **Textures:** `/quiz.txa` with `button` (256 × 384, answers A–F as 64 px rows) and `consult` (768 × 176, the
  "Ask Auntie Eva!" button in two 368 px frames side by side). The English patch replaces the archive.
- **Buttons:** a static table (`0x710022d108`, filled by `0x71000c9710`) of 7 entries `(texture, u, v, w, h)`:
  rows 0–5 of `button`, then `consult`. Load parameter 2 is a mask; bit `i` shows entry `i`, and the quiz answers
  with that bit index (0–5 = A–F, 6 = Ask).
- **Layout** (constructor): a running top starting at y 288 (`0x710015aa58`); each visible button is centred at
  x 240 (`0x710015a640`) with its top 4 px below the running top, which then moves down by its height + 8.
  Coordinates are 1920 × 1080 top-left, drawn through the layer's transform after a (−960, −540) translation.
- **Draw** (`0x71000c8130`): blend 2, one quad per button with program 5 (below), vertex colour white, first tint
  white at alpha hover × 0.5, second tint white at alpha flash. While the blink phase is ≥ 0.5, the consult
  button shows its second frame (u + w).
- **Update** (`0x71000c8070`): advances each button's two tweeners; the blink phase advances by
  frames / 60 (`0x710015a778`), so the frames swap every half second. Once picked and the flash tween has ended,
  the state becomes done.
- **Input** (`QuizOverlayLayer`, keys `0x71000c8910`, only while waiting): the cursor starts on the first button
  with its hover at 1. Up/down move it with wrap-around and the system sound `move`; the old hover fades to 0 in
  0.05 per frame (`0x710015a704`, 20 frames), the new one to 1 at 0.25 (4 frames). Confirm plays `decide`, flashes the button to 0.7 and back
  at 0.2 per frame (`0x710015a584`, `0x710015a954`; 3.5 frames each way) and marks it picked. Touch/mouse (`0x71000c8ad0`–`0x71000c8e00`):
  a press on a button moves the cursor there and flashes it up, releasing on it picks it, leaving cancels the
  flash.
- **Result** (`0x71000c85d0`): the picked entry's bit index, done when the state is done.

### Program 5

Fragment: `mix(mix(texture.rgb, tint1.rgb, tint1.a), tint2.rgb, tint2.a) × vertex.rgb`, alpha
`texture.a × vertex.a`. shin had declared it as `Button` without a shader; the port's is
`shin-render-shaders/wgsl/button.wgsl`.

In the port: `layer/user/quiz_layer.rs`, `adv/command/quiz.rs`, with what the minigames share in
`layer/user/minigame.rs`. Mouse input follows the original's touch listener (below, Mouse and touch). Compared with
the original in Eden at Episode 8's question 2: same layout, no offset
([alignment-plan.md](alignment-plan.md#effects-compared-with-the-original)).

### What the minigames share

- Each has an `*OverlayLayer` input handler that reads the controller state (`0x71000c4900`) once per frame: held
  directions in byte 0 (bits 0–3 up, down, left, right), confirm in byte 7 bit 4, repeating direction presses in
  byte 11 (bits 0–3), the left stick at `+0x10`/`+0x14`.
- They draw with blend 2 and `setLayerDepthStencil(ref, 1, 0)`: the second argument lets equal stencil values pass,
  so their overlapping sprites all draw (with the strict test only the first sprite of each spot survives).
- The pick flash is shared: to 0.7 and back at 0.2 per frame, through program 5's tint.

### The cake game (`shin::CakeLayer`, kind 1) **confirmed** (seen in the port; played in Eden but not captured for a comparison)

- **Textures:** `/cake.txa` (not replaced by the English patch, so its banner stays Japanese): `base` (the whole
  cake, drawn at (360, 0)–(1560, 1080)), slices `00`–`14`, `msg` (the "choose a cake" banner, (616, 920)–(1304, 1016))
  and `finger` (96 × 96, drawn at the pointer − 16).
- **Slices:** a static table (`0x710022cbd8`, filled by `0x7100046c40`) of 15 entries `(name, x, y, w, h)`; each
  slice's sprite is drawn at (360 + x, y), w × h, only while its hover alpha is above 0, with alpha = hover and the
  pick flash as tint. Slice 11's table width (432) is smaller than its texture (480): the sprite is squeezed.
- **Pointer:** starts at (1440, 900); 8 px per frame per held direction plus the stick × 12; clamped to x 28–1863,
  y 38–1015. The finger and banner share one alpha tweener (starts at 1).
- **Hit test** (`0x7100044fe0`): a 4-bit map of 240 × 240 cells of 4 px (`0x71001675e9`) over x 480–1440, y 0–960;
  each cell holds slice + 1 (0 = none). The map is hand-made (wedges on the top, the sides below), not the sprites'
  alpha: the port rebuilds it from the sprites' opaque pixels with later slices on top, which matches 98.5 % of the
  cells (the rest are edges).
- **Input** (`0x7100045da0`): moving changes the hovered slice (old hover → 0 at 0.05 per frame, new → 1 at 0.25).
  Confirm on a slice plays `decide`, flashes it and fades the finger and banner at 0.1 per frame; confirm on nothing plays
  `error`. The answer is the slice's index (`0x7100045250`), once the flash is over.

### The last choice (`shin::LastLayer`, kind 3) **confirmed** (seen in the port; not compared with the original)

- **Textures:** `/last.txa` (English patch): `bg`, `front`, `select`, `back`, `shadow`, `plate`, `flash_door`, `obi`.
  Everything is drawn in centred coordinates, shifted horizontally by a pan tweener.
- **Front view:** `front` (full screen) with the two `select` halves at (−688, 276)–(−64, 452) and (64, 276)–(688, 452)
  and `obi` beyond the screen edges, all at the front view's alpha; each `select` half has its own flash.
- **Door views:** `bg` covers −1920…1920 (uvs 0–2, repeating, in the opaque pass). With the pan above 0 (left door):
  `back` right half at (−504, 276)–(−24, 452) with the back flash, `shadow` and the left half of `plate` at
  (−1248, 340)–(−624, 516) with the plate flash, and `flash_door` at (−1424, −492)–(−506, 352) twice: at alpha
  (sin(2π·phase) × 0.2 + 0.2) × door alpha (phase advances 0.01 per frame, `0x710015a928`), then at the plate flash.
  The right door mirrors all of it (x negated, uvs swapped).
- **Input** (`0x710006ff60`, only while the pan and the front fade are idle): on the front view, left/right plays
  `move`, flashes that plate and starts the pan to ±960 (20 frames, sine-out), the front view's fade to 0 and the
  door view's to 1 (20 frames, linear). On a door view, confirm plays `decide`, fades the door view in 5 frames and
  flashes the plate; the opposite direction flashes `back` and returns to the front view. The pan and fades wait
  while a select or back flash runs.
- **Answer** (`0x710006f870`): 0 for the left door, 1 for the right, once the plate flash is over.

In the port: `layer/user/cake_layer.rs`, `layer/user/last_layer.rs`.

### The culprit game (`shin::MurdererLayer`, kind 2) **confirmed** (seen in the port; played in Eden, only the Check text compared)

A small application of six screens (`shin::MurdererLayer::{TopMenu, ReplayMenu, Rule, HintMenu, Check, Select}`),
all drawn from `/murderer.txa` in 1920 × 1080 top-left space. The load parameter (`$v36`) is the number of wrong
answers so far; the script loads the game again after each scene it answers with.

- **Layer** (constructor `0x710009a8f0`, update `0x710009b090`): the current screen draws into a render texture in
  two passes (background, then foreground; `0x710009b240`), cleared to opaque black, with the layer's transform
  applied inside. A screen hands over through `beginTransition` (`0x710008cac0`): it renders itself into a second
  texture as the snapshot, installs a wiper and names the next screen, which replaces it at the start of the next
  update. The wipers are the engine's own: `DefaultWiper` (a linear `mix(old, new, p)` crossfade, program `0x24`)
  for 30 frames between screens, 10 frames for the face changes, and the 60-frame `GlassWiper` (§7) into the
  culprit choice. Keys reach no screen while a wiper runs.
- **Answer** (`0x710009b6e0`): a replayed episode 0–5, a hint 6–26, or the culprit choice: 27 when right,
  28 + min(attempts, 20) when wrong. The layer's restore (`0x710009b700`, for save data) maps the same ranges back to
  the ReplayMenu, HintMenu and Select screens.
- **TopMenu** (`0x710008be00`, argument = cursor): Beatrice in four pieces on the left (her face changes before the
  culprit choice) and six plates at (1000, 441 + 96i), 704 × 94, coloured from (0.2157, 0.1059, 0.1059) to
  (1, 0.1608, 0.1608) by the hover, labels from `topmenu` rows; the pick flash whitens the plate untextured (program
  1). Up/down wrap. Items: re-read the story, the rules, purple statements by person, by chapter, hints, and the
  culprit choice (which plays `execute` and shatters into Select).
- **ReplayMenu** (`0x710008dad0`): six `thumb_*_s` in a 3 × 2 grid from (124, 193), 564 × 326 apart, wrapping in both
  directions; a pick holds 30 frames, then zooms the thumbnail to full screen over 60 frames (sine-out) while
  crossfading to the large `thumb_*` (program 6), and answers its index.
- **Rule** (`0x710008f8c0`): `rule_text` in a nine-slice `right` frame; only cancel (back) responds.
- **HintMenu** (`0x71000906b0`): hints 0…attempts in rows 90 px apart, clipped to (280, 180)–(1640, 900); the newest
  shows "??????????" (`hint_text` row 0), the cursor starts on it; up/down without wrap, scrolling the row into view
  over 4 frames; a pick answers index + 6 after 60 frames. The scroll bar is the engine's (`0x71000ef580`, the
  `scroll` texture of `systex.txa`).
- **Check** (`0x7100093420`, argument = mode): a viewer, never answers. Mode 0 is the family tree (the table at
  `0x710017224b`: line tiles and people with culprit and victim bits); victims are tinted 0xffff0f0f and skipped by
  the cursor; picking a person shows `/chars/m_<name>.txa` at 25 % and their testimony. Mode 1 lists 23 pieces of
  evidence under six chapter headers that stick to the top. The cursor moves in 2D by the lowest |D| / cos⁴ to the
  candidates (no wrap). The testimony and evidence texts are strings in the executable (`0x71001db528`, 17 pointers by
  person; `0x71001db270`, 29 entries of index, flags, title, body), which the English patch's IPS translates (§3).
  The text object (`0x7100094480`, laid out by `TextObject::layout` `0x7100101360` with the message layouter) is
  1030 px wide with a 3 px outline at (723, 180), size 32, no line padding, and room for rubi above every line (rubi
  size 0 means 0.4 × the size), so lines are 48 px apart; it breaks between any two letters, mid-word in English
  (compared in Eden); clipped to (146, 180)–(1774, 900); the right stick scrolls it 32 px per frame and, in mode 0, the hint "Scroll" shows when it
  is taller than 720 px. The port reads the strings from the player's own `main` and `.ips`.
- **Select** (`0x7100097930`): the tree with every person (28 × 30 cells), Battler on the right in three poses.
  Confirm toggles a person as a culprit (the `murderer` mark), and "Confirm" (`tokutei`) submits with `attack`: a
  white flash fading over 30 frames, 60 frames, and when wrong `ahaha`, a 10-frame crossfade to Battler's troubled
  face and 60 more frames. The answer is right only when exactly Rudolf, Kyrie and Battler are marked.

In the port: `layer/user/murderer/` (one file per screen, `tree.rs` for the table and the 2D cursor). Debug
fast-forwarding (`--fast-forward-to` and `--capture-messages`, §21), which cannot wait for a player, goes straight to Select
and marks the right answer.

### Text colours

`@cRGB` in a message sets the colour from three decimal digits in the order red, green, blue, each mapped to
0, 0x1c, 0x39, 0x55, 0x71, 0x8e, 0xaa, 0xc6, 0xe3, 0xff: `@c649`, the purple of the testimonies and of purple truths,
is (170, 113, 255) in the original (measured in Eden). The port decodes it in `UnormColor::from_decimal_rgb`
(`shin-primitives/src/color.rs`); reading the digits in the reverse order (blue, green, red), as the upstream shin code
did, turns this purple pink. **confirmed**

### Mouse and touch

The minigames and the choice menu take the touch screen through the ADV screen's gesture listener (section 17.2):
on the down the listener hit-tests the choice menu, else the overlay layer's slot 18 (a point in 1920 x 1080, top
left; the layer remembers what is under it). Only a touch the target accepted goes on to it: slot 20 the press
(0.15 s still), 21 the tap (activate), 22 the long press, 23 a drag and 25 a cancel, the last three undoing the
press. In the port: `PointerTracker` in `layer/user/minigame.rs`; the window maps the mouse into the canvas
(`shin-window`).

---

## 14. Saving and loading **confirmed** (code; Switch saves load in the port)

A save does not hold the scene. It holds how to get there: the scenario (`scenario_id`, the VM's initial `$v0`), the
VM's first random seed, a **save-point counter** value (`save_position`) and the **route**: every SGET, SELECT and
QUIZ result in execution order. Loading replays the script to that counter without drawing anything, then builds the
scene from the scene model the commands keep. Addresses below are in `shin::ADV::Context` (`+0x2530..`).

**The counter** (`+0x2db0`) counts save-point commands as they start (their constructor, not their execute):
MSGSET unless an EVBEGIN..EVEND event plays; AUTOSAVE; EVBEGIN; EVEND; RESUMESET (unused); SELECT and QUIZ when no
line is still shown (`+0x90f0`, set by MSGSET, cleared by a MSGCLOSE after a waited line: MSGSET's wait flag or
`MSGWAIT -1`). An answered SELECT or QUIZ counts once more. Before counting, the pending SSETs reach the persistent
data (`0x710000f800`); SSET only queues (`+0x9158`), and SGET reads the queue first.

**The snapshot** (`0x710000f720`) makes the current counter the save point and copies the slot info into the
in-memory auto slot: when a MSGSET's text is handed to the message box, when a SELECT or QUIZ opens and when it is
answered, and at AUTOSAVE. AUTOSAVE writes no file; the auto slot reaches the disk with the next write.

**The route** is a bit stream, most significant bit first, grown in 1024-byte steps on read and write: SGET writes
`1, v` for 0 or 1, else `0` and 16 bits; SELECT 4 bits; QUIZ 6 bits. Random results are not in it: the VM's
generator steps once per instruction from the saved seed (`state = state * 0x343fd + 0x269ec3`), and `rnd a, b`
gives `min + ((n * (state >> 8)) >> 24)` with `n = |a - b| + 1` (`0x71000ed3c0`), so a replay draws the same numbers.

**Replay** (`0x710001b340`) runs the VM calling each command's slot 2 instead of its execute: almost every command is
skipped (its constructor already updated the scene model); SGET, SELECT and QUIZ take the route's value; SSETs before
the save point are skipped (they happened); the save-point commands stop once the counter reaches the save point, and
that command then runs live (normally the MSGSET whose line was on screen). A save made inside an event, or a replay
that reaches EXIT, falls back to the last save point before it (`+0x2dc8`, `0x710000f210`).

**The file** is one file, `savedata:/SAVEDATA` (format in `shin-core/src/format/save`): version byte 1, play
seconds, the persistent data, the seen-message / seen-choice / last-choice / CG / BGM / movie sets, the settings, the
auto slot and 100 manual slots. It is written only at EXIT, when returning to the title, when closing the config with
changed settings, and on a manual save or delete (`0x71000d52f0`). A version-0 file is a fresh save. Defaults:
`0x71000d2110`.

In the port: `adv/vm_state/save.rs` (counter, route, pending SSETs, snapshot), `adv/command/mod.rs`
(`replay_command`), `Adv::new` (the replay and its fallback), `adv/restore.rs` (the scene rebuild: layers, masks,
group properties, BGM, looping sounds) and `savedata.rs` (the file, by default `SAVEDATA` in `shin` in the user's data folder: `%APPDATA%` on Windows,
`~/.local/share` on Linux, `~/Library/Application Support` on macOS; on Android and iOS `saves/` in the app's folder).
The save and load screens (section 15) save and load, and `--load auto` or `--load <1-100>` loads at start.
When the save does not decode, or comes from a newer version, the game moves it aside and starts a fresh one. It
does the same with a `settings.json` it cannot parse. The moved file is named `SAVEDATA.unreadable` (or
`settings.unreadable`); if that name is taken, `.unreadable2`, then `.unreadable3`, and so on. A second bad file
therefore never replaces the first (`aside_path` in `savedata.rs`).

When a save loads, the new screen crossfades from the old one over 30 frames (load mode 0); a rollback cuts instead (load mode 1).
The port differs from the original in two ways: the crossfade starts at once instead of once the scene has loaded,
and the rebuild does not restore the message box style (it does restore a minigame's answer, §13). A Switch save
(Tsubasa Story03, save points 316 and 182) replays in 40–80 ms and resumes on a line; whether it is the same line as
on the Switch is **open**.

Port-only, quick save and quick load (`Adv::quick_save`, `Adv::quick_load` in `adv/mod.rs`): the Save action (keys F5 and P,
pad ZR) writes the last save point to the slot the save menu would open at (`save_menu_position`, the slot it last
used) under the game's "Writing save data" notice (`SaveNotice`); the Quick load action (keys F9 and L, pad ZL) asks the save
menu's "Continue reading from this bookmark?" and loads that slot, or plays the error sound when it is empty. Both
work only where the system menu could open (the ADV's own buttons, with no task up: not inside an event, a choice
or a minigame, nor with auto or skip on). With `--dev`, F9 is also the dev tools' "double the speed" key (§21), so
one press does both.

## 15. Scenes, menus and the story's controls **confirmed** (compared with the original on screen)

**Scenes.** The game runs one scene at a time and switches with a crossfade from a snapshot of the old screen:
FirstBoot (black while the system assets and the save load; its logo and caution screens are dead code in v1.0.3) ->
TitleDemo (the opening movie, movie table entry 0, `sakucs_op`; confirm, + or a tap skips with a 90-frame fade of
the picture and the sound) -> Title (`CreateTitle(-1)`: 90-frame fade and the background's blur clearing; `(0)` when
coming back from the scenario select: 60 frames, everything shown at once) -> ScenarioSelect -> the bridge -> ADV.
The system menu's "Title" writes the save and goes to `CreateTitle(-1)`.

**Tasks.** A scene owns a task pool (`ADV+0x158`, add `0x7100100930`): every task updates each frame, the top one
has the input, and the ADV's own buttons only work while the pool is empty. A menu that opens another reports back
through a callback with 0 when its close starts and 1 when it has ended; the shared dialog does the same with
`(event, button)`, button -1 for cancel.

**The dialog** (`0x71000223d0`): message (system.fnt, size 54, width 1440, line spacing 3, no room for rubi) over a
0.5 black dim, buttons of size 44 in a row (or a column when a row would not fit in 0.75 of the width), at least 600
wide, grown from 1.4 to 1 (sine-out) and faded in over 12 frames; the cursor starts on No. Colours, 9-slice tables
and the button layout are in the code (`adv/menu/dialog.rs`).

**The system menu** (Y, `0x710001c100`): pauses the script, voices and sounds, hides the message window and banners,
and shows a blurred capture of the scene (two passes of the blur program at full size, taps 0.75/2.25/3.75/5.25 px)
drawn at **half brightness**, colour (0.5a, 0.5a, 0.5a, a), premultiplied while it fades in over 10 frames and
opaque once up (`0x71000126b4`; measured 0.49 in Eden). Characters shows only once CHARS has run (its state starts
below 0); Tips only with tips. Panels: scene title and play time, size 38 without rubi room. B (cancel) hides the
window until any button (`0x7100013720`), pausing nothing.

**Config** (`0x71000586b0`, `/config.txa`): 3 tabs, 14 items (table in `adv/menu/config_menu.rs`); settings apply
live, Y resets to the defaults after a dialog, closing writes the save when anything changed.

**Save and load** (`0x71000d5b40`, `/saveload.txa`): 100 bookmarks 186 px apart in a 730 px view; each visible
bookmark replays in the background to show its SAVEINFO levels 0 and 1 and a 288x162 thumbnail of its scene (the
layers loaded into a screen layer of their own, rendered and halved twice). Saving and removing ask first and write
the file; loading starts a new ADV.

**Title** (`0x710010b130`, `/title.txa`): background, BGM and volume follow persist[0] (table `0x7100187796`); the
items depend on persist data and the auto slot; Continue fades everything and the music over 90 frames and starts
the auto slot. **Scenario select** (`0x71000dc8f0`, `/snrsel.txa`): tabs show once one of their pieces is open; a
piece's state is its persist slot (scenario + 1; Episode 1 always at least 2); read pieces ask "Start the game?";
+ unlocks the main episodes. **The bridge** (`0x71000e3a20`): the last screen as two doors hinged on the outer
edges, perspective camera (fovy 2 atan 0.54, 1000 px away, moving 500 px in), opening over 180 frames onto white;
the new game starts at frame 360 with a fresh seed.

**The story's controls** (`0x7100011f08`, system enabled, auto and skip off): Y system menu, B hide window (inside
an event: skip the event), + "Skip this chapter?", - "Return to the last chapter?", Up roll back one line. The
jumps and event skip **look ahead**: replay to the current line, then keep running the commands a jump passes (slot
3) until one stops it: for +, the next AUTOSAVE (chapter), choice or minigame, or with setting v11 an unread line;
for event skip, the event's EVEND; EXIT means nothing to jump to ("error"). The screen is then rebuilt at that save
point as a load. "Return to the last chapter" goes to the current chapter's AUTOSAVE once more than one of its lines
has played, else the one before (`+0x2dbc[(+0x2dd0 > 1)]`); rollback goes to the previous line's save point
(`+0x2db4`) once two lines have played. With v11 on, the + dialog shows a Japanese text the English patch does not
translate (`0x710015eedb`).

In the port: `app.rs` (scenes), `title_demo.rs`, `title.rs` (its background table is shin-core's
`format/save/title.rs`, which the launcher also uses to show the save's title picture), `scenario_select.rs`,
`picture_box.rs`, `music_box.rs`, `movie_box.rs`, `character_box.rs`, `adv/menu/` (dialog, system menu, hidden window, config, save menu, thumbnails, jump dialog, backlog
and its chapter list, characters, tips, manual) and `ui/` (drawing and input helpers).

**The backlog** (X, `0x71000a20b0`, `/logview.txa`): the LogBuilder replays the current chapter from its start through
the current line and on through read text (stopping at an unread line with v11, a choice or minigame not played,
or EXIT), collecting lines (colour 999), choices `@r《prompt》@r option` (977), chapter titles from SAVEINFO 0 and 1
at each AUTOSAVE (799) and minigames (977). Lines are newrodin at size 40, 97 % width, 1480 wide, at least 76 tall
when voiced, plus 20, 14 px apart, the current one at 0. The current line is the one **before** the message on
screen: the builder marks a line while the save counter after its MSGSET is still below the target, and the target
is the counter of the message on screen (`0x71000ab210`); the backlog opens on it and scrolls so it ends at the
bottom of the view, clamped to the chapter's top. Text sits at (130, 5) in its row (measured in Eden). A replays a voiced line: its voice commands one after
another, each 10 frames after the one before has ended, at the `@o` volume in force where it stands and without the
per-character voice switches (`MessageVoicePlayer`, update `0x71000b8820`). With voice focus on, the backlog's update
(`0x71000a3d40`) sets the music, not the looping sounds, to half while its voice plays and back to full when not; the
story's update (`0x7100010fb0`) sets both from the story's voice only while no menu is open. Closing the backlog cuts
its voice off (`VoicePlayer`'s destructor `0x7100119de0`). L/R move between markers, Y asks
"Start reading from the selected line?" and rebuilds there. X opens the **chapter list**
(`0x71000a83d0`): start, markers, the cursor and the game's line ("Current position" when they are one) and end,
sorted by (line, kind), right-aligned system.fnt labels of size 48 at x 1800, 60 px apart; moving through it moves
the backlog's cursor. Its fixed labels are engine strings (English in the patch's IPS).

**The galleries** are scenes of their own, entered over a 60-frame crossfade while the title's music fades over 60:
the **Picture Box** (`CGMode`, `/cgmode.txa`) lists PictureBoxInfo four to a row (logo card when locked, a `u/n`
counter when partly unlocked) and plays BGM 6 (unlocking it); its viewer shows an entry's unlocked pictures with
30-frame crossfades from a snapshot, page marks (Y), fit (X) and d-pad panning. The **Music Box** (`BGMMode`) plays
MusicBoxInfo tracks in two columns; the **Movie Box** (`MovieMode`) the ten openings after a fade to black. Leaving
returns to the title with the cursor on the gallery while the music fades over 30 frames.

**The Character Box** (`BustupMode`, `/bupmode.txa`) groups the CharacterBoxInfo into character -> variant -> pose ->
face (an 0x02 end closes a pose, 0x12 also a variant, 0x22 also a character; backgrounds apart), 65 characters and
219 backgrounds in English, nothing locked. Its scene is a screen of three layers (secondary and primary backgrounds
at depth 2000 and 200 %, the bustup at depth 1000) shifted 200 px left of a five-row panel; a change swaps the layer
with a 10-frame wiper; A hides the UI and lets the d-pad pan the plane's camera (±420 x ±130), the backgrounds at half
the parallax. Entering plays BGM 7.

**Characters, Tips and the manual** are tasks over the title (through its episode list, `Title::SubMenu`, for
Characters and Tips) or the system menu, opening over 10 frames between translucent `obi` bands. **Characters**
(`CharsMode`, `/chars.txa`): a grid of portraits (CharsGridInfo; grids 0-7 are the title's episodes, others the
script's CHARS) on up to four pages, connectors in red/blue/yellow, the chosen state's full picture
(`/chars/<name>.txa`), name and profile. From the title Y switches the life state, X the outfit, A a cell's
sub-characters; the d-pad picks the nearest cell scored as `|d| / cos⁴`. Portraits are drawn over the `non` card by
programs 48-51, measured in Eden: alive as is, dead `rgb × (1, 0.1, 0.1)`, missing BT.601 grey, half dead red below
the top-right-to-bottom-left diagonal. **Tips** (`TipsMode`, `/tips.txa`): an episode's tips from the title, the
collected ones (TIPSGET) from the system menu; title 48 and text 32 in system.fnt, 1222 wide. **The manual**
(`ManualViewer`, `/manual.txa`, only in data.rom, so Japanese in the English release too): pages `001`..`024`
1500 px apart, turned in 15 frames. The key-help rows differ per screen: Tips put the glyphs right at the label and
10 px apart, the manual and Characters 2 px in and 16 apart.

The scenario select opens with a soft wipe through `/curtain.msk` (softness 0.5, 60 frames). The bridge's glow is
black doors on white (the light through the opening) at 1/4 to 1/32 size, blurred and added in greys 1/15, 2/15,
4/15 and 8/15; its last quad is (timer, timer, timer, white), so the white-out ends in black. Transparent movies
(51 of them) carry their alpha in the bottom half of each frame. **One BGM player serves every scene** (its update
`0x7100033eb0` is in the main loop): music runs from the story into the title, which crossfades it.

Every one of these screens takes the original's touch gestures with the mouse (§17.1). On the keyboard, the Y and X
keys stand for the Y and X buttons, and = and - for + and -. The port differs from the original in two details: the
dialog fades each of its pieces instead of fading one render texture, and the bridge glow's blur reads black past the
edges of its shrunk picture.

## 16. Voices: panning and lip-sync **confirmed** (code; the pans and level tables checked in the port's log, not by ear)

Every frame each bustup with property 27 set and mouth frames asks the voice player about its character
(`0x7100119ef0`): it pans every voice whose speakers include the character to the bustup's own screen x over the
half-width, clamped to -1..1 (`0x7100036900`, the layer's own transform only), or to 0 when setting v5 is off, and
gets the mouth level of the first playing such voice. The mixer (`0x710002bc40`) pans by a linear balance: full
level on the near side, `1 - |pan|` on the far one. The level comes from a table each stream fills while decoding
(`0x71000f55d0`): per 50 ms window the peak of every sample of every channel, through hysteresis (closed -> half
open above 0.12, half open -> closed below 0.10, -> open above 0.55, open -> half open below 0.45; half open closes
after 4 windows without a change), read at the playing position (`0x71000f54e0`). The mouth frame is
`level × count / 3` of the bustup's frames as loaded (`0x7100035350`): an animated bustup leaves the expression's
first mouth and first eyes out, so the levels pick from the rest and it rests on the second of each (Ronove's four
mouths are closed, closed, half open, open: he speaks with the last three); with animations disabled only the first
is kept. In the port: `audio/voice_player.rs` (the table is made off the main thread when a voice
starts), `layer/user/bustup_layer.rs`, `shin-audio/src/sound.rs`.

## 17. Touch gestures and scrolling lists **confirmed** (code; every screen of the port tested with the mouse)

`shin::GestureRecognizer` (ctors `0x710006ae80`/`0x710006af20`, update `0x710006b070`, poll `0x710006b860`,
cancel `0x710006b000`, long press on/off `0x710006aff0`) turns the touch panel into gestures for a screen's
`GestureRecognizer::Listener` (RTTI `0x71001d3e60`; slots `down`, `end`, `press`, `tap`, `longPress`, `drag`,
`flick`, `cancel` at `+0x10`..`+0x48`). Touches come from `nn::hid::GetTouchScreenStates<10>` in 1280x720 panel
pixels (`0x71000f97c0`) and reach listeners scaled by 1.5, so in 1920x1080 canvas pixels; several fingers are
averaged into one point. The Switch build has no mouse.

| Rule | Value |
|---|---|
| Press becomes a drag | moved more than 8/960 of 1280 = 16 canvas px from the down point; the first drag runs from the down point |
| Further drags | any move over one panel pixel (1.5 canvas px) |
| Tap | released without dragging or a long press; reported at the down point |
| Press / long press | held still 0.15 s / 1.15 s (long press only where enabled: the ADV screen and the save list) |
| Flick | released after a drag faster than 10/960 of 1280 = 20 canvas px per 1/59.94 s; the speed is the last frame's move |
| While a touch is down | the poll returns true and screens skip their button input |

Each screen scrolls by itself with the same idiom (save list `0x71000da150`/`0x71000d6640`, backlog `0x71000a7450`/
`0x71000a3d40`, tips `0x7100108070`, chapter list, picture box `0x7100047ff0`, the other galleries and the config):
a drag moves the offset 1:1 (`offset -= curY - prevY`) with a hard clamp at the ends, no rubber band; a flick stores
its speed and each frame `offset -= v*dt` (clamped) then `v *= 0.95^dt`, stopping below 0.1 or when the clamp
holds the offset; no snapping, the cursor only moves along to stay in the 730 px view; a touch while coasting stops
it and does not tap. The dialog decays by 0.9 instead.

- **Save list:** a down outside x 136..1784, y 188..918 is not tracked; a press brightens the bookmark; a tap
  scrolls it into view (4 frames) and asks to save or load (`0x71000d97f0`); a long press in the save screen
  removes the bookmark (`0x71000d8fe0`). Clamp [0, 17856].
- **Backlog:** only drags 30..150 degrees from the horizontal scroll; a tap left of x 272 replays the line's voice,
  elsewhere asks to jump; a flick of 20+ within 30 degrees of leftward opens the chapter list (`0x71000a7d30`). The
  chapter list closes on one within 30 degrees of rightward, with the cancel sound.
- **Manual:** a down at 162 <= y < 980 drags the pages horizontally, clamped; a flick over 20 within 30 degrees of
  the horizontal turns to the next (leftward) or previous page from the page before the drag; a release without a
  flick snaps to `round(offset / 1500)`; both slide at 100 px a frame (a speed tween, flag `0x40`), sine-out.
- **Close button** on every screen: (1764..1848, 32..116), with the decide sound.

The port (`shin/src/ui/gesture.rs`) takes the mouse's left button, or the first finger down, as one finger. A mouse
does not report every frame, so its flick speed is the last frame the pointer moved, if under two frames before the
release. A second finger cancels the touch, as in the original (which also averages the fingers into one point; the port
follows the first). The two make a pinch
(`Pointer::pinch`: their middle and distance, in canvas units), which only the Picture Box and Character Box viewers
read.

### 17.1 The other screens' listeners

Long presses do nothing on these screens. Shared: a press tweens the item's highlight to 0.7 at 0.2 per frame (flag
`0x40`, so 3.5 frames; a drag, cancel or end tweens it back to 0 at the same rate; a tap flashes 0.7 then 0); a down
that returns false is not tracked;
the close button (1764..1848, 32..116) plays `decide` on a tap; a down while a list coasts stops it and that touch
selects nothing; list flicks store only `vy` and coast with the shared idiom.

- **Tips** (down `0x7100109b80`, hit `0x7100109800`): list x 86..552, y 188..918, rows from the item rects (88 px
  pitch from y 193); the item already under the cursor counts as empty. A down on the text (x 602..1834, y
  188..918) grabs it. Press: highlight 0.7 and the cursor moves to the item (the text rebuilds). Tap on an item:
  decide, flash, cursor; close: decide and close. Drag scrolls the text, clamp [0, height - 730]; over an item it
  only drops the highlight. Flick only when the text was grabbed (coasting `0x7100108070`).
- **Characters** (down `0x71000543e0`): grid x 86..494, y 188..918, ignored while the page slides; the cell under
  the cursor gives "selected". Buttons only when shown, at the render's rects from x 90, y 724; profile text x
  544..1516, y 188..918 grabs. A press on a new cell selects it at once. Tap: the selected cell steps through its
  sub-characters (2+) as A does; another cell decides, flashes, selects, resets the scroll and loads the picture;
  buttons 0/1 turn the page (move sound), 2/3 the life state +1/-1, 4 the outfit. Drag scrolls the profile, clamp
  [0, h - 730]; pages are never flicked; the flick is the profile's.
- **Picture Box** (down `0x7100049ba0`, hit `0x7100049a60`): x 136..1784, y 190..916, content y = y - 190 +
  scroll; a miss is not tracked. Press: highlight and cursor. Tap: cursor, then open the viewer or error
  (`0x7100049540`). Drag clamp [0, rows height - 726], the cursor following on every drag and coasting frame.
  **Viewer:** down stops the pan; tap: decide, next picture or exit; drag (only with a picture, not fit to the
  screen): pan.x += dx, pan.y += dy * -0.5625, then the layout clamps; flick (vx, vy * 0.5625); coasting adds the
  speed each frame without dt, decaying by 0.95^dt, until fit mode, no picture or a scale tween. Port-only: a pinch
  zooms about the fingers' middle, from fit up to twice 1:1, and pans as they move (`PictureBox::pinch`); released
  within 5% of fit it snaps to fit. X goes back to fit or 1:1.
- **Music Box** (down `0x7100031d40`, hit `0x7100031bb0`): x 136..1784, y 188..918; two columns 800 wide, 20 apart,
  from the list's x; row = (y - 188 + scroll) / 92, its bottom 3 px a gap; index row * 2 + column. Press:
  highlight, cursor. Tap: cursor; a track not playing plays as A does; **the playing track stops** (30-frame fade).
  Drag clamp [0, h - 730], the cursor following; flick coasts (`0x71000306d0`).
- **Movie Box** (down `0x7100089300`): x 136..1784, y 190..916, the 216 px thumbnail centred in its cell; a miss is
  not tracked. Press: highlight, cursor. Tap: cursor, then play. Drag only drops the highlight: no scroll, no flick.
  Its viewer: a tap anywhere plays decide and skips.
- **Character Box** (down `0x710003bd60`): close, the hide button (1668..1752, 32..116) and the panel band 162 <= y
  < 980; rows at y 248 (144 tall), 392, 504, 616 (112), 728; arrows 80 tall at y 280, 408, 520, 632, 760, hit only
  when the value can move that way. Press: the row cursor, an arrow's highlight. Tap: an arrow steps the value (and
  flashes if it changed); hide: decide and hide; close: decide and close. No flick. **Viewer:** tap: decide, back
  to the panel; drag: cam.x -= dx, cam.y -= 0.5625 * dy, clamped to x +-420, y +-130; flick (vx, 0.5625 vy),
  coasting cam -= v without dt, v *= 0.95^dt, the same clamp. Port-only: a pinch zooms the whole scene about the
  fingers' middle, from 1x up to 2x, and moves it with them, never showing past the scene's edges
  (`CharacterBox::pinch`); released within 5% of 1x it springs back over 10 frames, and closing the viewer tweens the
  zoom back with the camera.
- **Scenario select** (down `0x71000e0210`): tracked for 160 <= y < 980; tabs (2+, never the current one) at the
  tab rects; the list x 86..526, y 246..916, content y = y - 246 + scroll. Press: highlight, cursor. Tap on an item:
  cursor, then decide (state 0: error); on a tab: flash, decide, switch tab (each tab keeps its cursor and scroll;
  the details picture fades 1 to 0 over 10 frames). Drag clamp [0, tab height - 670], the cursor moving to the
  first row fully in view; coasting `0x71000ddb70` the same.
- **Config** (down `0x710005d4b0`): list x 136..1784, y 252..918, content x' = x - 136, y' = y - 252 + scroll, view
  666, clamp [0, h - 666]. A slider grabs only on its knob (|x' - (value * 6 + 1000)| < 48 within the row); options
  are 240 wide, 12 apart, right-aligned to x' 1624. Press: cursor, the option's highlight. Tap on an option: select
  it, flash, write the setting, decide; tab: flash, decide, switch; close: **decide**. A drag on a grabbed knob, or
  starting on the knob within 40 degrees of the horizontal, sets value = start + trunc(sum dx / 6), 0..100;
  otherwise the list scrolls with the cursor following; the flick coasts the list (`0x710005b270`).
- **System menu:** besides tap-to-select and a tap outside closing with cancel, a flick over 20 within 30 degrees
  of leftward closes it with cancel (`0x710001eaa0`).
- **Title submenu:** down hit `0x7100110a30`; press: highlight and cursor (`0x71001106d0`); tap on an item: cursor
  and decide; elsewhere: cancel and close (`0x71001103b0`).

### 17.2 The touch effect and the story's listener

**Touch effect** (`shin::TouchEffect`, one global instance `*0x710022b8c8`, ctor `0x7100115ae0`, update
`0x7100115d70`, draw `0x7100116070`). Updated every frame after the scene's update (dt in 60 fps frames) and drawn
over everything right after the scene, in every scene. It owns a `GestureRecognizer` without long presses on the
same touches and never consumes them. Setting v17 (`v17_showtoucheffect`, "visual touch feedback") gates new
effects; live ones finish.

| Effect | Behaviour |
|---|---|
| Tap (`0x7100116490`) | A ripple at the down point; `t += dt / 30`, removed past 1. Drawn as a quad of half-size `80 (1 - (1 - t)^3)` px centred on the point, sampling the finished frame: with `d` the distance from the centre over the half-size and `s = sin(2 pi (d - t))`, the colour is the frame at `uv + s (0.004, 0.004 * 16/9)` plus `0.2 s`, times `(1 - min(d, 1)^2) (1 - t^2)`, blend 5 (premultiplied) |
| Drag (`0x7100116600`) | On each drag event (previous to current point): when the segment is at least 10 px long or more than 9 frames passed since the last spawn, 4 stars at the previous point. Each: atlas quadrant 0..3, velocity uniform in +-16 px per frame on each axis, rotation uniform +-1 (times pi), spin uniform +-0.05 per frame, scale uniform 0.5..0.75 |
| Star update | Each update (not scaled by dt): position += velocity, rotation += spin; velocity *= 0.8^dt; `t += dt / 60`, removed past 1 |
| Star draw | `drag` in `/systex.txa`, a 2 x 2 atlas (quadrant `(i & 1, i >> 1) * 0.5`); an 80 x 80 quad (+-40 px) scaled by `scale (1 - t)^1.6`, rotated, white with alpha `(1 - t)^1.6`, additive (SrcAlpha, One) |

A still hold emits nothing. The port draws the ripple with its own program (`tap_effect.wgsl`, the unused
`TapEffect` slot of the program list) and, while a ripple plays, renders the finished frame once more into a
texture for it to sample (`shin/src/ui/touch_effect.rs`).

**The ADV listener** (`0x71000154f0`..`0x7100015dd0`, a recognizer with long presses):

- **Down** (`0x71000154f0`): hit-tests the touch buttons (`0x7100015130`, `ADV+0x8f0`: the button + 1, 0 for a
  disabled one, or -1; only while they are all the way in); with no hit and
  no menu, overlay, pause or hide in the way, forwards the point to the overlay layer's slot 18 and remembers
  whether it accepted (`ADV+0x8f4`).
- **Press** (`0x7100015670`): over an enabled touch button, while they are all the way in, raises its highlight to
  0.7 at 0.2 per frame; else to the overlay's slot 20 if it accepted.
- **Tap** (`0x71000157d0`): inside an event with the system enabled, shows the event-skip hint with row 2 of its
  strip (`ADV+0x49c = 1`, v 0.5..0.75; the buttons' hint uses row 0, or row 1 by a system flag `0x71000fc1f0`), once
  per showing; otherwise advances the text (or goes to the overlay's slot 21). On an enabled touch button it
  flashes the highlight (0.7, then 0, at 0.2 per frame) and acts: auto or skip toggles (`son` on, `cancel` off),
  the backlog opens (`decide`, then the backlog's own `page`, from a queued task), or the previous or next chapter
  is asked as - and + do (`0x7100012f80`, `0x7100012c80`).
- **Long press** (`0x7100015c00`, 1.15 s still): inside an event with the system enabled, the event skip of B
  (`0x710000f600`), with `decide` when a target is found (silent otherwise); else the overlay's slot 22 if it
  accepted. Over a touch button it drops the highlight to 0 at 0.2 per frame and does nothing. No tap follows.
- **Drag / cancel**: drop a touch button's highlight the same way (the touch stays the buttons', `+0x8f0 = 0`), or
  go to the overlay's slots 23 and 25.
- **Flick** (`0x7100015f40`, not on the touch buttons): faster than 20 px a frame, by the angle of its velocity: within 30
  degrees of rightward it hides the touch buttons with `page` when they are out (`+0x4f8`, the tween `+0x500` to 0
  at 0.1), else opens the system menu as Y (`0x7100013320`); within 30 degrees of leftward it plays `page` and
  slides the touch buttons in (`+0x500` to 1 at 0.1: 192 x 120 buttons from x `588 (1 - t)` past their places,
  hidden again after 60 s); between 60 and 120 degrees (downward) it hides the window as B (`0x7100013720`). Each
  needs the message window up, no event and nothing else busy (the leftward one only the system enabled).

**The touch buttons** (`navi` in `/adv.txa`, 128 x 400, one 80 px row each, drawn 192 x 120): auto (1332, 160),
skip (1524, 160), backlog (1716, 160), previous chapter (1428, 292), next chapter (1620, 292) (set up at
`0x7100019580`), entries at `ADV+0x558` (0xb8 apart: the action, enabled, an enabled fade, a highlight). The ADV's
update (`0x7100010fb0`) enables auto and skip while the system is enabled, the backlog also with no event and
nothing busy, the chapter buttons with nothing busy (`0x7100011de0`: the fade to 1 at 0.25, or to 0 at 0.1 with the
highlight to 0 at 0.2). They are drawn before the event hint (`0x71000125a0`), grey at `0.5 + 0.5 fade` with the
highlight added in white. They slide out (without a sound) when the system menu, the backlog or the hidden window
opens, on SYSCALL 0, and after 60 s of auto or skip without a touch (the clock restarts every frame neither runs,
and on every touch). In the port: `shin/src/adv/touch_buttons.rs`; the backlog opens at once rather than from a
queued task.

The choice menu's press moves the cursor without a sound (old bar's highlight to 0 at 0.1 per frame, new to 1 at
0.25); its tap plays `seldecide` and picks with the flash 0.7 then 0. The quiz overlay's press raises the flash to
0.7 at 0.2 per frame and moves the glow (old to 0 at 0.05, new to 1 at 0.25) without a sound; its tap plays
`decide` and picks. The port adds a hover (the Switch has none): moving the mouse with no button held over another
option moves the cursor as a press does, without the flash.

---

## 18. Port-only: the port's settings and frame-rate independence (**not in the original**)

Nothing in this section exists in the Switch release; it records what the port adds on top.

**The settings file.** The port keeps its own settings in a JSON file, so that `SAVEDATA` keeps the original's format
untouched. The file is `settings.json` next to the save file (`%APPDATA%\shin\settings.json` on Windows, or beside
the file given by `--savedata`), or the file given by `--settings` (the launcher passes one shared by all its saves).
The game reads it at startup and rewrites it whenever a value changes. Fields: `window_mode` (`windowed`, `borderless`, `exclusive`; `exclusive` is Windows-only
and treated as `borderless` elsewhere), `window_size` (logical
pixels while windowed: 1280x720, 1600x900, 1920x1080, 2560x1440 or 3840x2160 from the menu), `vsync`, `frame_cap`
(0 = none, 30/60/120/144/240; on Android and iOS 30/60/90/120; a value the system does not offer, such as a file from the
other system's list, becomes the default when the settings load), `supersampling` (1, 1.5, 2), `button_prompts` (`auto`, `xbox`, `playstation`,
`switch`, `keyboard`), `bottom_confirms` (the "Confirm button" row, below), `bindings` (the remapped controls,
below), `discord` (Discord status, below), on Android and iOS `keep_screen_on`, `resolution`, `black_bars`,
`quick_buttons` and `background_sound`, on Android also `status_bar`, and on iOS `haptics` (below). Missing fields take their defaults. `--fullscreen` forces borderless fullscreen for the run without
writing it; F11 toggles windowed/borderless and is saved. The touch effects stay the save's own setting (v17, the
Miscellaneous tab). Code: `shin/src/port_settings.rs`, applied by `shin-window` (`DisplaySettings`).

**Exit.** The title menu ends with the port's Exit (`shin/src/title.rs`, item type 11): the menu art has no row for
it, so "Exit" is drawn in Gelasio bold with the art's drop shadow, right-aligned with the art's labels, over the
plate's last row; its description panel is Config's with the text left out (its edges and its plain lower half
stretched) and the heading and text in Gelasio. Choosing it writes the save and closes the game, as closing the window
does. With every item unlocked the list has 12 rows, which still fit: the original's layout moves the list up and the
logo left.

On macOS, Cmd+Q and Quit in the Dock can bypass winit's `CloseRequested`. The game therefore writes the current
scene's `SaveData` and waits for any screenshot writer in `ShinApp::exiting`, called by `shin-window` on
`LoopExiting` before the surface is dropped. Quitting preserves the existing slots without creating a new quick
save or autosave. On iOS, Exit returns to the launcher in the same app (`shin_window::end_game`), so the host
calls the same hook when it drops the game.

**Screenshots.** The Screenshot action (`screenshot`, F12 by default, in the story and the menus; in the story with
touch, also a touch bar button, below) draws the scene and any fade into a canvas-sized texture at the end of the update,
through the same readback as `--capture-messages` (`shin/src/capture.rs`); on the next update `App::save_screenshot`
plays the decide sound and writes it on a thread of its own as `<date> <time>.png`, with a 480 px wide JPEG of it in
`thumbs/` for the launcher's list. The folder is `--screenshot-dir` (the launcher passes its own), else `screenshots`
next to the save file. The touch bar and the touch effect are not in the picture.

**The Advanced tab** is a fourth Config tab that holds the port's settings (`shin/src/adv/menu/config_menu.rs`,
`ADVANCED_PAGE`).

- Tab art: the original's art has only three tabs, so the four tabs are recentred (left edges at
  `960 - 150 * 4 + 300 * page`). The Advanced tab is built from the first tab's art: its two pointed ends, with
  mirrored strips of the parchment beside that tab's lettering filling the middle. Its label is drawn in Cinzel and
  condensed to fit between the pointed ends when it is wider than the art's "MISCELLANEOUS" (226 px,
  `TAB_LABEL_MAX`), as the art condenses its own longer labels.
- Rows: the labels and option words are in Gelasio, bold and narrowed to match the art's lettering, with its soft
  shadow, their capitals centred 46 px down the 88 px row as the art's are (`shin/src/ui/serif.rs`: rasterised with
  ab_glyph at twice the virtual size; fonts in `shin/fonts`, SIL OFL). The texts are English, or Japanese when the
  executable's texts are Japanese (`config_menu::japanese`); Japanese uses the system font, as these faces lack it.
- Controls: window mode and supersampling are rows of the art's buttons with text; V-Sync and Discord status use
  the art's Off/On; window size, frame cap and button prompts are one wide button stepped by left/right or by
  tapping its halves; "Controls…" (A or a tap) opens the Controls screen (below).
- The tab is taller than the 666 px view, so its list is clipped and scrolls to the cursor. Sounds, keys, pad and
  touch behave as on the other tabs. Reset also resets these settings, except `bindings`.

**On Android** the rows are per system (`PC_ONLY`, `PHONE_ONLY`): window mode, window size, V-Sync, supersampling
and Discord status are hidden; the frame-rate cap offers 30, 60, 90 and 120 (60 by default); and six rows are added.
**Resolution** (Full, 1080p, 720p) caps the canvas's height (`DisplaySettings::max_height`), drawn at that size and
scaled up to the screen by the supersampling pass. **Keep screen on** (on by default) sets the window flag
`KEEP_SCREEN_ON`. **Status bar** (off by default) shows the clock and battery. Both go through
`GameActivity.applySettings` (Java; android-activity's own `set_window_flags` deadlocks inside winit's event handling),
with the window ending below the bar. **Sound in the background** (off by default; on iOS too) keeps the sound
playing when another app is in front or the phone is locked (`App::suspended`; the log says whether the sound was
turned off or kept playing; iOS pauses its output instead of muting it, see [ios-port.md](ios-port.md)). **Borders**
(Art by default, or Black: `black_bars`) and **Quick buttons** (Show by default, or Hide: `quick_buttons`) are
described with the canvas and the touch buttons below; both apply at once. Code: `shin/src/android.rs`
(`apply_settings`).

**On iOS** the same phone rows apply (`PHONE_ONLY`: Resolution, Keep screen on, Sound in the background, Borders,
Quick buttons, and the phone frame caps; Low Power Mode caps the frame rate at 30 fps in `App::display`), but not Status bar (`ANDROID_ONLY`): iOS hides the status bar. Keep screen
on sets `UIApplication.idleTimerDisabled` (`shin/src/ios.rs`, `apply_settings`). **Vibration** (`IOS_ONLY`,
`haptics`, on by default) adds a tap to the game's menu sounds while playing by touch (`shin/src/ios/haptics.rs`,
called from `audio/sys_se.rs`'s `play_sys_se`): a selection tick for moving and turning pages, a light tap for
choosing, a soft one for going back, and the error buzz; with a controller in hand the controller rumbles instead,
for choosing and errors only. The rest of the iOS app is in [ios-port.md](ios-port.md).

**The canvas on Android** is laid out in Android's content rect, not the whole window (`android_content_area` in
`shin-window/src/lib.rs`): the game's activity draws to the whole window with the bars over it, so a desktop
window's title bar (BlueStacks Desktop, Chromebooks) and the status bar when shown would cover the game's top. winit
does not pass the content rect on, so `shin-window` keeps the `AndroidApp` and asks it; the surface stays the
window's size and the canvas is offset into the rect. Touch and the mouse are mapped through the same layout, and the
canvas size is re-sent every frame, since a content rect change (the status bar turned on) comes without a resize.
The bars around the canvas (on Android and iOS) show the Music Box's background (`/bgmmode.txa`, `bg`), its matching
edge darkened to 55 %, instead of black (`App::render_margins`, `touch_bar::draw_backdrop`); elsewhere, and on a phone
with the Advanced tab's Borders set to Black (`black_bars`), they stay black. On iOS the canvas is laid out in the
whole screen, not in winit's safe area (`WindowState::size`, [ios-port.md](ios-port.md), step 1).

**The game's process on Android** (`:game`, the launcher's second activity) ends with the game:
`shin::android::main` exits once `shin::run` returns, as Android would keep the process cached and a second start
in it cannot set up the log or winit's event loop again. When Android destroys the activity (the launcher opened
from its icon while the game runs), the patched winit ends the event loop on `MainEvent::Destroy`
(`third_party/winit/PATCHED.md`), so the game ends the same way as with Exit.

**Discord status.** With Discord open on the same computer, the player's profile shows the piece and chapter being
played, the two lines the save slots show (`SAVEINFO`, as committed by AUTOSAVE: "Episode1 Legend of the golden
witch", "Arrival at Rokkenjima"), "In the menus" elsewhere (with the gallery's name in one), the time since the
game started, and a "Github" button to the repository, which Discord shows to others only
(`shin/src/discord.rs`). The game checks once a second and sends only changes, from a thread of its own
over Discord's local IPC socket (`\\.\pipe\discord-ipc-N`; `discord-ipc-N` in `$XDG_RUNTIME_DIR` or the temporary
folder, also Flatpak's and Snap's, elsewhere), and tries again every 15 seconds when Discord is not running. Off
(`discord: false`) clears the status. Shown as the Discord application in `CLIENT_ID`, with its art asset `logo`.

**RecompLauncher achievements.** Started by RecompLauncher (`RL_SESSION` set), the game reports the PS4 version's
trophies as achievement events, loaded saves, and the options that make unlocks Casual (mods, debugging options, the
scenario select's "Unlock all"), and sends the Discord status's text as "now playing" whatever the Discord setting
(`shin/src/achievements.rs`; the protocol, the call sites and the proposed list are in
[achievements.md](achievements.md)). Without RecompLauncher nothing is sent.

**Bindings.** Every `AppAction` reads a list of inputs (`shin/src/bindings.rs`; `AppAction::lower` goes through
it): keys by winit's names (`KeyS`, `F5`, `Space`), `MouseRight`/`MouseMiddle`/`WheelUp`/`WheelDown` (the left
button is the pointer), pad buttons by position (`PadSouth` = Switch B, `PadEast` = A, `PadWest` = Y, `PadNorth` =
X, `PadL1`/`PadR1` = L/R, `PadL2`/`PadR2` = ZL/ZR, `PadStart`/`PadSelect` = +/−, `PadL3`, `PadR3`, `PadUp`...)
and stick directions (`LStickUp`, `RStickDown`...). The default table is in `bindings.rs`; among its entries are
Save on F5, the P key and pad ZR, Quick load on the F9 and L keys and pad ZL (§14), and Roll back, a separate action
from the menus' up although it defaults to the same input. `bindings` in `settings.json` maps an action (`confirm`, `cancel`, `system_menu`,
`backlog`, `auto`, `skip`, `hold_skip`, `next_chapter`, `previous_chapter`, `save`, `quick_load`, `screenshot`, `roll_back`, `page_up`, `page_down`, `fullscreen`) to its whole input
list; unknown names are skipped with a warning, and an action left with no valid input, or sharing an input with
another action read in the same place (story or menus), keeps its defaults. Menu navigation (arrows, d-pad, left
stick) and the `--dev` keys are fixed. The galleries' Save is the Save action; − still saves there too. Android's Back
button (`KeyCode::BrowserBack`) always cancels, and on macOS `Cmd+Q` quits and `Cmd+Ctrl+F` toggles fullscreen: none
of these are in the table, so they cannot be unbound.

**The Controls screen** (`config_menu/controls.rs`) replaces the Config window's list and tabs: column headers in
Gelasio where the tabs are, one 88 px row per remappable action with its keyboard/mouse inputs (short names)
and its controller buttons (glyphs in the pad style) in two stretched `button_on`/`button_off` cells. Up/down pick
the row, left/right the cell, A or a tap waits for the new input (the game sees no input meanwhile and until it is
released): a quick Escape or B binds it, held half a second it gives up, as do a click and 5 s without input. The
new input replaces the action's inputs of that kind; one that another action reads in the same place is refused with
"Already used by: …" under the list. Y or the Default button asks and resets every binding; B or the close button
goes back. Every change is written to `settings.json` at once.

**Button prompts** (`shin/src/ui/prompts.rs`). Every key-help glyph the screens draw from their `key` atlas goes
through `prompts::draw`: the Switch glyph stands for an action (A confirm, B cancel, X backlog, Y system menu, L/R
auto/skip, + −, ZR the galleries' Save), and the button or key bound to it now is drawn in the active style. The
style is the Advanced tab's choice, or with Auto the device a button was last pressed on (keyboard and mouse, or the pad
family from SDL's gamepad type (`shin-input/src/sdl.rs`), or where SDL doesn't know it and on Android from the
pad's ids (Android's `InputDevice`, `shin-input/src/android.rs`): vendor 0x057E Nintendo, 0x054C Sony, 0x045E
Microsoft, else the name; unknown pads count as Xbox unless `RECOMPLAUNCHER_PAD` sets `playstation` or `xbox`; on iOS from
GameController's `vendorName` and `productCategory`, `shin-input/src/ios.rs`, which reads every pad once a frame). Switch pads use the game's own glyphs;
Xbox and PlayStation glyphs (coloured A/B/X/Y circles; ✕ ○ □ △ on
grey; LB/RB/LT/RT or L1/R1/L2/R2; menu/view or options/create; d-pads; LS/RS, L3/R3) are painted at startup into a
96 px-per-cell atlas from distance fields, in the game's grey with a dark outline; the keyboard shows a key cap
with the key's short name in the game's system font (`system.fnt`), or arrow caps for the d-pad glyphs. The buttons keep mapping by
position, so a pad plays the same whatever the prompts say (Xbox B and PlayStation ○ confirm, as the Switch's A).

**Touch buttons** (`shin/src/ui/touch_bar.rs`). A finger is an input device of its own (`InputDevice::Touch`, set by
the first finger down; the device at start-up on Android and iOS). While it is the last input, `prompts::draw` draws
nothing, whatever the Button prompts row says, and the screens' key help entries go through
`touch_bar::help_entry` instead: an entry with a glyph that stands for an action (`prompts::action_of`) is offered as
a button with the entry's own label (its slice of the help art, or the port's text label for the galleries' Save),
and entries that only name a button (move, switch pages) are dropped, as gestures do that by touch. The culprit
game's Scroll hint is hidden too. In the story, wherever the system menu could open, `Adv::offer_quick_buttons`
adds Quick save, Quick load and Screenshot buttons (text labels, §14), unless the Advanced tab's Quick buttons row
(Android and iOS, `quick_buttons`) hides them; hidden, they are not drawn and take no taps. The screens' own buttons stay. The buttons are drawn in the empty bars around the canvas by
`App::render_margins` (the `ShinApp::render_margins` hook of `shin-window`), a pass over the whole drawable area whose coordinates extend the canvas's
(`Margins`, in canvas units); `Pointer::extended` gives presses there. Wider than 16:9: a column up from the right
bar's bottom, Back (Cancel) at the top of the left bar, when both side bars are at least 120 units wide; otherwise a
row leftwards from the right edge, in the bar below when it is at least 56 units tall, else over the canvas's bottom
edge (exactly 16:9). `TouchBar::filter` runs before the screens see the input: a press that begins on a button is
the bar's (the screen sees no pointer), and lifting it on the same button presses the action for one frame. A key
or a controller brings the prompts back. The code is not Android-only, but a PC touch screen is not yet tested.

**Confirm button.** The Advanced tab's "Confirm button" row is Right (the default, as on the Switch: the right face button
confirms) or Bottom (`bottom_confirms`: Xbox A and PlayStation ✕ confirm, as Western releases do). With Bottom the
south and east face buttons trade places where controller input enters the game (`shin-input/src/inputs.rs`,
`GamepadButton::from_position`), before the bindings see them, and `prompts.rs` swaps the same two glyphs back, so every
prompt style shows the button to press. The swap happens before the bindings, whose pad names keep meaning the
Switch role (`PadSouth` is B), so with Bottom an input stored as `PadSouth` is pressed with the right button. Connected
controllers are logged with their vendor and product ids and the prompt style chosen for them.

**Rendering.** The canvas is the largest 16:9 area of the window at its native resolution. With supersampling the
canvas (and every render texture, which follow its size) is rendered at the factor times that size, capped by the
device's largest texture, then filtered into its area of the window by four bilinear taps a quarter of a window
pixel from each pixel's centre (an exact 2x2 box at 2x). The frame cap sleeps until the next frame is due (the last
millisecond spun), independent of V-Sync.

**Frame-rate independence.** Every update takes the frame time as 60 Hz frames (`delta_ticks`). Places that stepped
once per update were changed so 144 or 240 Hz look like 60 Hz:

| Where | Was | Now |
|---|---|---|
| Held Page Up/Down / right-stick scrolling (backlog, chapter list, save menu, Tips, Characters, culprit game) | 32 (16) px per update | 32 (16) px per 60 Hz frame |
| Touch-effect stars (`ui/touch_effect.rs`) | move by the velocity and spin once per update | the 60 Hz sum `v (1 - 0.8^dt) / 0.2`, spin times dt |
| Star spawning | a drag segment of 10 px per update | 10 px per 60 Hz frame, at most once a frame on average |
| Ghosting trails (`layer/new_drawable_layer`) | fed back every update | fed back once a 60 Hz frame |
| Skip mode (`adv/mod.rs`, `take_skip_steps`) | a fast-forward per update | one step per 60 Hz frame at any frame rate: above 60 fps a step's surplus carries over as a negative remainder; below it several steps run in one update (two at 30 fps, at most four, so a long hitch doesn't skip a scene at once), each running the script with its share of the frame's time (debug seeking still every update) |
| Held right-stick scrolling in the Picture and Music Box | 32 px per update | 32 px per 60 Hz frame |
| Flick coasting of the Picture Box viewer and the Character Box camera | the speed per update | the 60 Hz sum `v (1 - 0.95^dt) / 0.05` |

Measured: the title's 90-frame fade took 1489 ms over 359 updates with V-Sync off and a 240 cap, 1501 ms over 91
updates with a 60 cap (debug log `A 90-frame scene fade took ...`). A scene fade does not count its first update,
whose time is mostly the new scene's loading (about 750 ms on a phone): counted, it ended the title's 60-frame
curtain wipe into the scenario select in one step.

---

## 19. Port-only: saving from the galleries (**not in the original**)

The Switch galleries only show their items; the port can also write them to disk (`shin/src/export.rs`, used by
`picture_box.rs`, `music_box.rs`, `movie_box.rs` and `character_box.rs`). Each of those screens gets a "Save" entry at
the end of its key help (the ZR glyph). The Save action (keys F5 and P, pad ZR by default, §18), − (the keyboard's `-`) or a
click on the entry saves the current item on a compute thread, and a two-second notice (the last half second fading)
with the decide sound tells where the file went, or why it failed. Nothing else on those screens changes.

| Screen | What is saved | Where (under the user's folder) |
|---|---|---|
| Picture Box viewer | the shown picture, decoded whole from its `.pic`, as a PNG | `Pictures\Umineko\Pictures\<name>.png` |
| Music Box | the track under the cursor, decoded from its `.nxa` and played through once (no loop), as 16-bit WAV with the title in a `LIST` chunk | `Music\Umineko\<NN> <title>.wav` (NN = its place in the list) |
| Movie Box | the movie's `.mp4` as stored | `Videos\Umineko\<name>.mp4` |
| Character Box | the bustup composed for the chosen emotion as a transparent PNG, and the background picture | `Pictures\Umineko\Characters\<name>_<emotion>.png`, `Pictures\Umineko\Backgrounds\<name>.png` |

The folders come from `dirs_next` (`picture_dir`, `audio_dir`, `video_dir`); without one, `<data dir>\shin\Umineko`.
File names drop the characters Windows forbids. The notice names the folder by its English name
(`Pictures\Umineko\Pictures`), since the font has no glyphs for a localised one. Files are read with
`AssetServer::open`, so they come from the same layers as the game's (a translation's `patch.rom` first, §20).

On Android there are no such folders: a file is written to `exports/` in the app's files folder, then moved through
Android's MediaStore into the shared Pictures, Music or Movies folder (MP4s go to Movies), with the same path under
it (`Pictures/Umineko/Pictures`, `Music/Umineko`, `Movies/Umineko`), where the Gallery and Files apps show it
(`shin::android::publish`). It is created pending and marked finished once written, so Android records its real
size; where MediaStore refuses, the file stays in `exports/` and the notice names that folder.

On iOS the files go to `Umineko` in the app's Documents, which the Files app shows, with the same paths under it.

## 20. Port-only: finding the assets, languages and the executable's texts (**not in the original**)

**Where the assets are** (`shin/src/asset/system/locate.rs`). The first of these folders that holds a `data` folder or
a `data.rom` is used: `--assets-dir`, `SHIN_ASSETS`, an `assets` folder next to the executable, an `assets` folder in
the working directory, then `<data dir>/shin/assets` (`%APPDATA%\shin\assets` on Windows; see `locate_assets`'s doc
comment for the other systems).

**Layers.** Files are read through a `LayeredAssetIo`: the first layer that has a path wins, in this order: any `--mod`
folders (first given on top, §21; see [modkit.md](modkit.md)), a `patch` folder, `patch.rom`, a `data` folder, `data.rom`. `patch` and `patch.rom` are looked for in `--patch-dir` when it is
given, else in the assets folder; a `--patch-dir` without them (the original Japanese) leaves `data.rom` alone. This
is the console's own rule (§3). Paths are resolved first. Each `\` becomes `/` (on every system), so a path with
`..\` cannot reach outside a mod's folder on Windows. Then each `dir/..` pair is dropped, as the original's file
system does (the title's sea sound is BGM `../se/umilse_002`). Loaded assets are cached by path and arguments as weak
references (`AssetServer`), so an asset stays loaded only while something holds it.

**Languages.** The launcher keeps each language in its own folder and starts the game with `--assets-dir <data>
--patch-dir <data>\languages\<lang> --exefs <data>\languages\<lang>\exefs` ([launcher.md](launcher.md)): English and
Catbox X (a revised English translation, see [launcher.md](launcher.md)) bring their own `patch.rom`, `main` and
`.ips`; Japanese is the 1.0.3 update's `patch.rom` and `main` with
no `.ips`. The port has no language setting of its own: the language is whatever those files are. On Android the
launcher writes the same command line to `launch.txt` in the app's folder, which `shin::android::main` reads
([android-port.md](android-port.md), step 5). On iOS the launcher runs in the game's own app and hands it the same
command line there ([ios-port.md](ios-port.md), step 2).

**The executable's texts** (`shin/src/asset/executable.rs`, `shin-core/src/format/executable.rs`). The folder holding
`main` is the first of `--exefs`, `SHIN_EXEFS` and an `exefs` folder next to the assets; its `.ips` patches are
applied over it (§3). Without one, those texts (the culprit game's testimonies and evidence, the system dialogs) stay
empty. A `main` that is there but fails to load is treated the same way, with a warning in the log. It fails, for
example, when its header asks for a segment or a whole image over 256 MiB (the game's is about 30 MiB), or when a
compressed segment unpacks to more bytes than its header states. The
port's own texts (the Advanced tab and Controls, §18) follow the executable's reset question. ASCII selects English.
Han characters without kana select Simplified Chinese (`zh::chinese`). Other non-ASCII texts select Japanese
(`config_menu::japanese`).

## 21. Port-only: the developer tools (**not in the original**)

All behind command-line flags (`shin --help`, `shin/src/cli.rs`); without them a player sees none of this.

| Flag | What it does | Code |
|---|---|---|
| `--dev` | F3 toggles the debug overlays, drawn with egui over the finished frame: FPS; the ADV state (script address, current command, message id, save counter, event, auto/skip); the current plane's layers with every changed property's tween. F6 pauses the game's time (the game gets no input while paused), F7 steps one 1/60 s frame, F8/F9 halve/double the speed (1/8x to 8x; F9 is also the story's default Quick load, so both happen), F10 resets it | `app.rs` (`DevTools`), `render/overlay.rs`, `fps_counter.rs` |
| `--capture-messages <ids>` | fast-forwards to each message id in turn, waits `--capture-settle` seconds (default 4) once the line has typed out, saves the canvas as `<capture-dir>/<id>.png` (`--capture-dir`, default `captures/port`) and quits after the last; for comparisons with `research/tools/compare/eden_capture.py` | `capture.rs` |
| `--episode N` | a story started without a save begins with episode N through its own set-up | `app.rs` |
| `--new-game`, `--load auto` / `--load 1`..`100` | skip the title: start the story (Episode 1, or `--episode`), or load the auto slot or a bookmark | `app.rs`, `cli.rs` |
| `--fast-forward-to <addr>` | runs the script to an address, choices picked automatically | `adv/mod.rs` |
| `--unsafe-entry-point <addr>` | starts the VM at an address (the start-up block is skipped, so sprites and the box come out wrong) | `adv/mod.rs` |
| `--savedata <file>` | another save file; `settings.json` then sits beside it | `savedata.rs`, `port_settings.rs` |
| `--settings <file>` | another settings file (the launcher passes one shared by all its saves) | `cli.rs`, `app.rs` (`initial_display`) |
| `--screenshot-dir <folder>` | where screenshots go (the launcher passes its own; else `screenshots` next to the save file, §18) | `cli.rs`, `app.rs` |
| `--mod <folder>` | a mod: a folder laid out like the game's data, layered above the language; repeatable, the first above the rest | `cli.rs`, `asset/system/locate.rs` |
| `--fullscreen` | borderless fullscreen for this run, not saved (§18) | `app.rs` |

`RUST_LOG` (for example `warn,shin=debug,shin_video=debug`) sets the log level. A background thread checks every
10 s for `parking_lot` deadlocks and logs their backtraces (`shin::run`, `lib.rs`).

## 22. Data formats at a glance

Where each format is described. All are little-endian; the readers are in `shin-core/src/format/` (each with a module
doc), and `sdu` converts each of them (`sdu --help`).

| Format | Magic | In short | Described in |
|---|---|---|---|
| ROM archive (`data.rom`, `patch.rom`) | `ROM2` | a directory tree index, then the files | §4, `rom.rs` |
| Picture (`.pic`) | `PIC4` | blocks, each dictionary or differential encoded and optionally LZ77-compressed, with opaque and transparent regions for two-pass drawing | §5, `picture/mod.rs` |
| Bustup (`.bup`) | `BUP4` | picture blocks for a base, expressions (a shared and an own face), mouths and eyes | `bustup/mod.rs` |
| Mask (`.msk`) | `MSK4` | an 8-bit grey picture (rows padded to 16 bytes; LZ77 with 12-bit offsets when compressed) plus region vertices | `mask/mod.rs` |
| Texture archive (`.txa`) | `TXA4` | an index of named textures (name, size, virtual index), each stored like a picture block, optionally dictionary encoded | `texture_archive/mod.rs` |
| Font (`.fnt`) | `FNT4` | size, ascent and descent, a 0x10000-entry character table of glyph offsets (glyphs shared between characters stored once); each glyph a header (bearings, sizes, advance) and four mip levels of 8-bit coverage, LZ77-compressed with 10-bit offsets | `font.rs`, [audit/text.md](audit/text.md) |
| Audio (`.nxa`) | `NXA1` | Opus frames as they are, with loop points | `audio/mod.rs` |
| System sounds (`sysse.bin`) | `SYSE`, `ADP1` | named entries, each an ADPCM stream derived from the PlayStation's, 30 samples per block | `sysse/` |
| Scenario (`main.snr`) | `SNR ` | a header locating the asset and gallery tables and the bytecode | `scenario/` (tables in `info.rs`), §10, `shin-core/src/vm` |
| Save (`SAVEDATA`) | | XOR-obfuscated; version, play time, persistent data, read and unlock sets, settings, the auto slot and 100 slots, each slot with its route bit stream | §14, `save/` |
| Executable (`main`) | NSO | the texts the engine keeps in code, with a translation's IPS32 patch applied | §3, `executable.rs` |
| Script text | | the engine's Shift-JIS variant | `text/mod.rs` |
