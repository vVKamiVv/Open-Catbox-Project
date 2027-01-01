# How the port is put together

The Open Catbox Project runs the Nintendo Switch release of Umineko natively on PC, Android and iOS. It is a Cargo
workspace built on [DCNick3/shin](https://github.com/DCNick3/shin), a Rust re-creation of the game's engine. This
page is the map of the code: what each crate does, how the game starts, what happens in one frame, how assets are
loaded and saved, and which threads run.

Related documents:

- [engine-internals.md](engine-internals.md): how the original engine behaves. Its §18-§21 describe what the port
  adds.
- [coverage.md](coverage.md): which document describes which subsystem.
- [alignment-plan.md](alignment-plan.md): how closely the port matches the original, and what is left to do.

Everything here was checked against the code. File paths are relative to the repository root unless a section says
otherwise.

## Glossary

| Term | Meaning |
|---|---|
| ADV | The story screen, named after the original's `shin::ADV` class ("adventure"). In the code: `shin/src/adv/` |
| Eden | A Nintendo Switch emulator. The project runs the original game in it to compare screens with the port |
| Layer bank | A numbered slot in a plane that holds one layer the script loaded (`LayerbankId`) |
| The original | The Switch release of the game; its executable version 1.0.3 is the reference for every comparison |
| Plane | One of the four layer groups that make up a page of the story screen |
| SNR | The compiled script, `main.snr`, which the VM runs |
| Task | A window (menu, dialog) open over a scene; the top one takes the input (engine-internals §15) |
| Tick | One 60th of a second, the unit of all game timing (`shin-core/src/time/`, engine-internals §18) |
| VM | The script interpreter in `shin-core/src/vm/` (`Scripter`) |

## Crates

| Crate | Role |
|---|---|
| `shin` | The game itself: a library (`shin/src/lib.rs`, entry point `shin::run`) plus the PC program `shin` (`main.rs`). The modules are listed in the next table |
| `shin-core` | Everything that needs no GPU or audio device: the data formats (`format/`: ROM, PIC, BUP, MSK, TXA, FNT, NXA, SNR, SYSSE, the save file, the executable, text encoding), the script VM (`vm/`), the message text parser and layouter (`layout/`), time and tweens (`time/`), and fixed-point rationals |
| `shin-render` | A thin layer over wgpu, shaped like the original's render layer over NVN (the Switch's graphics API): `RenderPass`, render programs with their arguments (`RenderProgramWithArguments`), the pipeline cache, a per-frame dynamic buffer, render textures that follow the canvas size, and GPU textures |
| `shin-render-shaders` | The WGSL shader programs (`wgsl/`). Its build script writes `wgsl/types.wgsl` from the Rust types in `shin-render-shader-types` (only when the content changed), validates every shader with naga, compiles it to SPIR-V and generates typed Rust bindings (`shaders.rs`). Where the GPU backend cannot take SPIR-V directly (OpenGL ES, Metal, DX12), the game falls back to WGSL written from the same module; `flip_position_y` gives that WGSL the same vertical flip that naga adds to the SPIR-V, so both draw the same picture |
| `shin-render-shader-types` | Uniform, vertex, buffer and texture types shared by Rust and the shaders, and `RenderClone`: deep copies that duplicate GPU buffers and textures, used to copy layers |
| `shin-audio` | Audio over the kira library, with cpal as the output (on iOS its own output that can be paused, `ios_output.rs`; on Android its own output that opens again when the system's output changes and is silent without one, `android_output.rs`): NXA streams with loop points, volume, pan and stop tweens, the original's linear pan balance, the wait status bits, and each stream's peak level for lip-sync |
| `shin-video` | Movies: MP4 demuxing, AAC audio through symphonia, and H.264 video through the system's own decoder (Media Foundation on Windows, GStreamer on Linux, VideoToolbox on macOS and iOS, MediaCodec on Android). When that decoder cannot start, it pipes the movie through an `ffmpeg` program found on the PATH (not on Android or iOS); without either, movies are skipped. Frames are uploaded as NV12 textures |
| `shin-input` | Raw input and per-action state. Sources: winit for keyboard, mouse and touch; SDL3 for gamepads on Windows, Linux and macOS (`sdl.rs`, ignored while the window is out of focus); the patched winit for Android controllers, with their names from Android's `InputDevice`; GameController on iOS (`ios.rs`). It tracks each action's state (held, clicked, repeats), maps the pointer onto the 1920x1080 canvas, recognises a two-finger pinch, and applies the "Confirm button" swap |
| `shin-window` | The winit event loop and wgpu setup, the `ShinApp` trait that the game implements, and the frame loop (frame cap, update, render, supersampling, present), display settings and tracing. On Android and iOS it tells the game when it goes to the background and back (`suspended`, `resumed`). On Android it places the canvas in the window's content area. On iOS it runs the launcher in the same event loop before and after the game (`Prelude`, `run_window_after`, `end_game`) |
| `shin-tasks` | The thread pools: a rayon compute pool and an async I/O executor (`compute::spawn`, `async_io::spawn`, `block_on`) |
| `shin-primitives` | Small shared pieces: bit readers and writers, colours, `Exclusive`, a positional (stateless) file reader, frame ids |
| `shin-derive` | Procedural macros: the VM command types (`Command`), typed texture archives (`TextureArchive`), vertex types, `RenderClone`, `rat!` rationals, and the syntax-tree helpers of `shin-asm` |
| `shin-android` | The Android native library `libshin_android.so`. Its `android_main` starts the game through `shin::android::main` |
| `shin-asm` | A work-in-progress assembler for a text form of SNR bytecode (lexer, parser, HIR, SNR writer) |
| `sdu` | Command-line tool that extracts and converts the game's formats (subcommands `rom`, `scenario`, `picture`, `mask`, `font`, `bustup`, `texture-archive`, `audio`, `savedata`, `sysse`, `assembler`) |
| `launcher` | The Open Catbox launcher, separate from the engine (Tauri 2 on Windows, Linux, macOS and Android; on iOS the same page and commands without Tauri). It sets the game up from the player's own Switch dump, downloads translations, manages saves and mods, starts the game, installs itself (Windows) and updates itself. See [launcher.md](launcher.md) |

### Inside the `shin` crate (`shin/src/`)

| Path | What it holds |
|---|---|
| `app.rs` | Start-up, the current scene, scene switching, and what wraps every frame |
| `adv/` | The story screen: the VM loop, the script's commands (`adv/command/`, one module per command), the scene model (`adv/vm_state/`), the menus (`adv/menu/`), the HUD (`adv/hud.rs`), save restore (`adv/restore.rs`) |
| `layer/` | The layers the story draws (see [The story's layer tree](#the-storys-layer-tree)) |
| `wiper/` | Transitions |
| `audio/` | The game's sound players (BGM, sound effects, voices, system sounds) over `shin-audio` |
| `asset/` | Loading assets (see [Assets](#assets)) and the texts kept in the game's executable (`asset/executable.rs`) |
| `savedata.rs` | Reading and writing the save file |
| `title_demo.rs`, `title.rs`, `scenario_select.rs` | The opening movie, the title screen, the scenario select |
| `picture_box.rs`, `music_box.rs`, `movie_box.rs`, `character_box.rs` | The four galleries |
| `ui/` | Pieces shared by the screens: touch gestures, button prompts, the touch effect, touch buttons (`ui/touch_bar.rs`) |
| `port_settings.rs`, `bindings.rs` | Port-only: the port's own settings (`settings.json`) and the remappable controls |
| `export.rs`, `capture.rs` | Port-only: saving from the galleries; `--capture-messages` and screenshots |
| `discord.rs`, `achievements.rs` | Port-only: Discord status; achievements reported to RecompLauncher |
| `render/` | Render helpers and the `--dev` overlays (`render/overlay.rs`) |
| `cli.rs` | The command-line options |
| `android.rs`, `ios.rs`, `ios/`, `phone.rs` | Android; iOS (the launcher's page, document picker, share sheet, haptics, lock-screen player); what the two phones share |

### How the crates depend on each other

`shin` depends directly on `shin-core`, `shin-render`, `shin-derive`, `shin-tasks`, `shin-audio`, `shin-input`,
`shin-video` and `shin-window`. Only `shin-android` depends on `shin`.

The launcher uses `shin-core` to read the game's data formats (saves, music, title pictures), but not the game. On
Windows, Linux and macOS it starts the separate `shin` program (`shin.exe` on Windows). On Android it starts the
game's activity in the same app, which loads `libshin_android.so` ([android-port.md](android-port.md)). On iOS the
direction is reversed: the game's app links the launcher crate and shows the launcher's page in a web view
([ios-port.md](ios-port.md)).

winit is a patched copy in `third_party/winit` (changes listed in its `PATCHED.md`). The patches add Android
controller support and the Android activity lifecycle, and on iOS, files opened from other apps.

## Start-up

1. `shin/src/main.rs` sets up tracing, parses the command line (options defined in `cli.rs`) and calls `shin::run`
   (`lib.rs`).
2. `shin::run` starts a deadlock watchdog thread and the task pools, then calls `shin_window::run_window::<App>`.
   - On Android, `shin::android::main` does the same, with the log in the app's folder and the command line that the
     launcher wrote to `launch.txt`.
   - On iOS, `shin::ios::main` opens the launcher's page first and starts the game with the command line the
     launcher gives it (`shin_window::run_window_after`).
3. Before the window is created, `App::initial_display` loads the port's settings (`settings.json`).
4. `App::init` (`app.rs`) creates the audio manager, starts the RecompLauncher achievements channel, finds the game
   data, loads the executable's texts and any mod's `/text.tsv` and `/script.patch` (engine-internals §20), loads the
   fonts and shared textures, then the save file.
5. It opens the first scene: the opening movie, or the title if the movie cannot play. With `--new-game`, `--load`,
   `--fast-forward-to`, `--unsafe-entry-point` or `--capture-messages` it goes straight to the story.

## Scenes

The app holds one scene at a time (`enum Scene` in `app.rs`):

- `TitleDemo`: the opening movie
- `Title`
- `ScenarioSelect`
- `Bridge`: the door animation that leads into a new game
- `Adv`: the story
- the galleries: `PictureBox`, `MusicBox`, `MovieBox`, `CharacterBox`

Each scene reports where to go next (`take_exit`, `is_done`, or a load request). `App::switch_scene` then builds the
next scene and crossfades from a snapshot of the old screen, or wipes through a mask. One BGM player is passed from
scene to scene.

Port-only: if a gallery or the scenario select fails to build (a missing or broken file, or an empty list), the game
returns to the title with the cursor on that item and plays the error sound (`App::open_failed`). It cannot stay on
the previous scene, because that scene has already shut down.

The Characters and Tips screens, the manual, Config, the save/load screens, the backlog and the dialogs are not
scenes. They are tasks: windows in a scene's task pool, where the top one takes the input (engine-internals §15).

## One frame

`shin-window` drives every frame on the main thread, on each `RedrawRequested` event (`shin-window/src/lib.rs`):

1. **Pace.** With a frame cap set, wait until the next frame is due. The time since the last frame is the frame's
   `elapsed`.
2. **Input.** The winit events gathered since the last frame and the gamepad events (from SDL on desktop, the
   patched winit on Android, GameController on iOS) become a `RawInputState`. `App::filter_input` records held keys
   for the Controls screen, notes which device was used last (for the button prompts) and lets the `--dev` overlay
   take the clicks it wants. The bindings (`bindings.rs`) turn the raw state into `AppAction`s, whose held and
   clicked states are tracked over time (`shin-input`). The mouse becomes a `Pointer` in 1920x1080 canvas pixels.
3. **Update** (`App::update`, recorded into one "Update" command encoder).
   - `--dev` time control may scale or stop `elapsed`. It is then converted to `delta_ticks` (engine-internals §18).
   - The current scene updates. For the story (`Adv::update`), the order is: the task pool first (an open menu takes
     the input), then the touch gestures and the story's buttons, then the **VM loop**. In the VM loop, the running
     command updates; when it finishes, `Scripter::run` executes bytecode up to the next command, which is applied
     to the scene model (`apply_state`) and started. A command that needs time waits for the next frame
     (`adv/command/mod.rs`, engine-internals §10). While skipping at under 60 fps, the loop runs several times in one
     update, once per skip step (engine-internals §18).
   - The layer tree updates its tweens and animations, then **pre-renders**: layers with effects and transitions draw
     into their own render textures now, into the update encoder (`PreRenderContext`).
   - The HUD, the voice focus (BGM ducking while a voice plays) and the sound players update last.
4. **After the update.** The save file is written if something asked for it, and a pending scene change is made. The
   touch effect updates; while a ripple plays, it renders the finished frame once more to refract it. A screenshot or
   `--capture-messages` queues a GPU readback, which is saved to disk on the next update.
5. **Render.** New display settings (window mode, size, V-Sync, supersampling) are applied. `App::render` draws the
   scene, the scene fade and the touch effect into the canvas. The canvas is the window's largest 16:9 area, or, when
   the rendering resolution differs from it, a texture of that resolution scaled into it. For the story the drawing
   order is: the layer tree (the screen layer with the page and its four planes, then the message layer), the choice
   menu, the system menu's blurred backdrop, the HUD (banners, icons, notifications), then the open tasks on top.
   `App::render_margins` draws in the bars around the canvas: the gallery art on phones (unless the player chose
   black bars) and the touch buttons. The `--dev` overlays are drawn last, with egui.
6. **Submit and present.** The dynamic buffer's uploads, the update encoder and the render encoder are submitted
   together; the frame is presented and the next redraw requested.

## The story's layer tree

`AdvState::root_layer_group` (`layer/root_layer_group.rs`; paths in this section are under `shin/src/`) holds two
layers:

- The **message layer**: the text window (`layer/message_layer/`).
- The **screen layer** (`layer/screen_layer.rs`). It shows a **page layer** (`layer/page_layer.rs`) through a
  transition: PAGEBACK takes a snapshot of the page, and WIPE plays a wiper (`wiper/`) from that snapshot to the new
  page.

The page has four **planes**. Each plane is a `LayerGroup` (`layer/layer_group.rs`) of layer banks that hold the
script's **user layers** (`layer/user/`): picture, bustup, tile, movie, rain, the quiz and the other minigames, and
an empty layer. The three container types share their drawing code in `layer/stack.rs`.

Each drawable layer has:

- the original's numbered properties, each with a tweener (`layer/properties.rs`, set by the LAYERCTRL command);
- wobblers, which move a property back and forth (`layer/wobbler/`);
- the effect chain (`layer/new_drawable_layer/`): blur, mosaic, raster, ripple, dissolve, ghosting.

The original's rules for all of this are in engine-internals §6, §7 and §11-§13 and in
[audit/layers.md](audit/layers.md).

## Assets

`AssetServer` (`shin/src/asset/system/server/`) reads files through a layered file system (mods first, then the
translation patch, then the game data; engine-internals §20) and turns them into typed assets through `Asset::load`,
an async function. Asset types: pictures, bustups, masks, texture archives, fonts, audio, movies, the scenario.

A load first looks for a copy already in memory: assets are cached as weak references, keyed by path and arguments.
Otherwise it reads the bytes and decodes them; heavy decoding runs on the compute pool.

Callers use one of two patterns:

- Spawn the load on the async I/O executor and poll it each frame. LAYERLOAD, MASKLOAD, WIPE and save restore do this.
- Block on it (`load_sync`). Used for small system assets at start-up.

The scenario's info tables map the script's numeric ids to file names (`shin-core/src/format/scenario/info.rs`).

## Saving

The save file (`shin/src/savedata.rs`) uses the Switch's own `SAVEDATA` format (`shin-core/src/format/save/`), so a
save copied from a Switch loads as is. It is read at start-up and written whole at the moments the original writes
it (engine-internals §14).

A save point is a position in the script, not a snapshot of the scene. Loading replays the script from the start
without drawing, then rebuilds the scene (`shin/src/adv/restore.rs`). The same replay serves the save list's
thumbnails, the backlog, rollback and the chapter jumps.

The port's own settings are stored separately, in `settings.json` (`shin/src/port_settings.rs`).

## Threads

| Thread | What runs there |
|---|---|
| Main | The winit event loop, every update and render, the VM, all game state |
| Compute pool (rayon, one thread per CPU core) | Picture, bustup, mask, texture-archive and glyph decoding; voice lip-sync tables; the replays behind save-list thumbnails; gallery export; creating movie layers and restarting looping movies |
| Async I/O (one thread, `async-io`) | Asset loads started by commands and by save restore; the readers and writers of the ffmpeg pipes; wgpu set-up on Linux and Android |
| Audio | Mixing, on kira's cpal stream. On iOS and Android, a `sound-output` thread of shin-audio's own (`ios_output.rs`, `android_output.rs`). With no sound device, a `silent-audio` thread that runs the mixer and discards the samples; on Android the `sound-output` thread does so itself until a stream opens. Game code only sends commands to it, through `AudioManager` |
| Video | H.264 decoding, up to 8 frames ahead: one `media-foundation-h264` thread per movie on Windows, one `video-toolbox-h264` thread per movie on macOS and iOS, GStreamer's own threads on Linux. On Android there is none: MediaCodec is fed from the main thread. With the ffmpeg fallback, one `ffmpeg` child process per movie |
| Watchdog | Every 10 s, logs `parking_lot` deadlocks with backtraces |
| `discord` (`discord.rs`) | Connects to Discord's local IPC socket and sends Rich Presence changes |
| `achievements` (`achievements.rs`, only when the `RL_SESSION` environment variable is set) | Connects to RecompLauncher (a named pipe on Windows, a Unix socket on Linux and macOS, TCP on localhost on Android) and sends achievement and presence messages as JSON lines |
| Screenshot writer (`app.rs`, one per screenshot) | Encodes the screenshot as PNG plus a 480 px wide JPEG thumbnail |
| iOS launcher (`ios.rs`) | The first-run setup from the dump, and each command the launcher's page sends, run off the main thread |

Game state is only touched on the main thread. The other threads hand results back through tasks
(`ComputeTask`/`AsyncTask`, polled each frame) or channels.

## What the port adds

These features are not in the original. The code and engine-internals mark each one as port-only.

- §18: the Advanced settings tab, window modes, supersampling and frame cap, frame-rate independence, rebindable
  controls, controller button prompts and the choice of confirm button, touch buttons, the Android and iOS settings
  and canvas, screenshots, Discord status, RecompLauncher achievements.
- §17.1: pinch zoom in the Picture Box and the Character Box.
- §17.2: mouse hover over choices; the hold-to-skip key (`AppAction::HoldSkip`).
- §14: quick save and quick load in the story.
- §19: saving pictures, music and movies from the galleries.
- §20: how the game data is located, and the `--patch-dir`, `--mod` and `--exefs` options.
- §21: the developer tools.
