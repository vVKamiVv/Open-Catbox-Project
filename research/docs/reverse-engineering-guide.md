# Reverse-engineering guide

How to research the original game's executable to find out how the original engine does something, and how to bring
that into the port. The game is the Nintendo Switch release of *Umineko no Naku Koro ni Saku*, executable v1.0.3; the
executable is the file `main` in the dump's `exefs`.

Companion documents:

- [engine-internals.md](engine-internals.md): what has been worked out so far (formats, systems, open questions), with
  the original's addresses.
- [class-inventory.md](class-inventory.md): every C++ class in the executable, with its typeinfo and vtable addresses.
- [`../README.md`](../README.md): what the `research/` folder holds, and what it deliberately leaves out.

## Ground rules

1. **Re-implement, don't copy.** Read the decompiled code to understand the behaviour, then write your own code in
   the port. Never paste decompiler output into the port or the docs.
2. **Use your own dump.** The repository holds nothing from the game (no code, assets or keys). Every step below
   starts from a copy of the game you own and dumped yourself; [engine-internals.md](engine-internals.md) §1 describes
   unpacking it.
3. **Record what you learn.** Write every finding into `engine-internals.md` with the original addresses, and add
   every function or constant you identify to `re/manual_symbols.csv`, so the next person starts where you stopped.
4. **Check against the original.** Before calling something done, compare the same moment in the original (running
   in the Eden emulator, see [below](#finding-the-same-moment-in-the-port-and-the-original)) and in the port.

## Setup

Paths starting with `re/`, `tools/` and `docs/` are relative to `research/`.

The project's own scripts are in the repository: `tools/ghidra_scripts/` (Ghidra scripts) and `tools/re/` (Python
helpers). The third-party tools are not; download them yourself. The second column is where this guide assumes they
are.

| Tool | Assumed location | Notes |
|---|---|---|
| hactool 1.4.0 | `tools/hactool` | Unpacks the dump; [engine-internals.md](engine-internals.md) §1 lists its key-file quirks |
| Ghidra 12.1.2 | `tools/ghidra_12.1.2_PUBLIC` | Needs JDK 21 or newer, found through `JAVA_HOME`. `analyzeHeadless.bat` is in its `support/` folder |
| Ghidra-Switch-Loader 1.6.1 | `Ghidra/Extensions/SwitchLoader` inside the Ghidra folder | Loads Switch executables; its version must match Ghidra's exactly |

**Ghidra's settings folders (Windows).** In Ghidra's `support/launch.properties`, point `application.settingsdir`,
`cachedir` and `tempdir` to a folder outside `%APPDATA%` whose path has no spaces. Two reasons:

- When Ghidra is started from a packaged (MSIX) app, Windows redirects that app's writes to
  `%APPDATA%`, and Ghidra's script host then fails with "The data file must be inside the data dir".
- Ghidra's launcher splits paths that contain spaces.

### Creating the Ghidra project

Run from `research/`, with `<project dir>` a folder for the Ghidra project and `<dump>` your unpacked game:

```bash
analyzeHeadless.bat "<project dir>" umineko -import "<dump>/exefs/main" -overwrite
analyzeHeadless.bat "<project dir>" umineko -process main -scriptPath tools/ghidra_scripts -postScript ApplySymbols.java re/symbols.csv
```

The first command imports the executable and runs Ghidra's automatic analysis (about 90 seconds). The second applies
every known name, so the decompiler shows `shin::RainLayer::step` instead of `FUN_71000c9df0`.

When running scripts again on a project that is already analyzed, add `-noanalysis`. For queries that must not save
anything to the project, add `-readOnly`.

**Windows: no special characters in arguments.** `analyzeHeadless.bat` runs through `cmd.exe`, which treats `|`, `(`,
`)` and `,` in arguments specially. The project's scripts therefore take plain space-separated arguments, never
regular expressions.

## Scripts

Run a Ghidra script by passing `-postScript <script> <arguments>` to `analyzeHeadless.bat`, as in the second command
above. Most write their result to
the file named by their last argument; `DecompileAt.java` and `DecompileAll.java` take the output first.

| Script | Arguments | What it does |
|---|---|---|
| `DumpXrefs.java` | `<keyword>... <out>` | Finds strings containing any keyword (case-insensitive), lists where they are referenced, and decompiles the functions that reference them |
| `DecompileAt.java` | `<out> <addr>...` | Decompiles the functions at the addresses, first creating a function where analysis left only a label |
| `CreateMissingFunctions.java` | (none) | Creates the functions automatic analysis missed: every pointer into code found in the data (vtables, callbacks), every call target, and every gap in the code that disassembles. Run it on a copy of the project |
| `DecompileAll.java` | `<out folder>` | Decompiles every function into `<out>/index.tsv` and one `.c` file per 0x10000-byte block of addresses, so the whole engine can be searched with grep. Run it after `CreateMissingFunctions.java`, on a copy of the project so it does not lock your working one. Its output is derived from the executable: keep it local and never commit it |
| `Disasm.java` | `<count> <addr>... <out>` | Raw disassembly of `<count>` instructions at each address; needed when the decompiler hides helpers that work only on registers |
| `Refs.java` | `<addr>... <out>` | References to an address, plus the 8-byte pointers around it (for walking typeinfo and vtables) |
| `FindPtr.java` | `<hex value>... <out>` | Every place in memory that stores the given pointer value (for example, every vtable pointing at a typeinfo) |
| `FindBytes.java` | `<hex bytes>... <out>` | Every occurrence of the byte patterns in loaded memory (for example, the magic numbers of embedded data) |
| `FindPage.java` | `<hex page>... <out>` | Every instruction whose operands point into the given 4 KiB page. AArch64 builds addresses in two instructions (`adrp`, then `add` or `ldr`), which automatic analysis does not always turn into references |
| `DumpData.java` | `<addr>... <out>` | The 16 bytes at each address as hex, floats, integers and a string (constants, tables) |
| `DumpBytes.java` | `<addr> <length> <out>` | The raw bytes of a range, written to a binary file, for tables too big for `DumpData.java`. The output is game data: keep it out of the repository. |
| `ExtractShaders.java` | `<hex table addr> <program id>... <out dir>` | Extracts the embedded NVN vertex and fragment shader blobs (`.code` and `.ctrl`); see [Shaders](#shaders) |
| `RttiInventory.java` | `<out>` | Every class with RTTI (C++ run-time type information): its typeinfo, base class, vtables and virtual methods, as TSV |
| `ApplySymbols.java` | `<symbols.csv>` | Names functions and data from the symbol file, inside C++ namespaces |
| `tools/re/make_symbols.py` | `<re dir>` | Python, run with `python -I`. Builds `re/symbols.csv` from the RTTI inventory and `re/manual_symbols.csv` |
| `tools/re/make_class_inventory.py` | `<re dir> <docs dir>` | Python, run with `python -I`. Writes the RTTI inventory as `docs/class-inventory.md` |

### Symbol files

- `re/rtti_inventory.tsv`: generated by `RttiInventory.java`; one row per class.
- `re/manual_symbols.csv`: **edited by hand**; one `address,name,comment` row for everything identified by reading
  code. Add a row whenever you identify a function, constant or table. Its names win over generated ones.
- `re/symbols.csv`: generated from the two above by `make_symbols.py`; the input of `ApplySymbols.java`. A virtual
  method that appears in exactly one class's primary vtable gets the name `Class::vfunc_N`. Methods shared between
  classes stay unnamed until someone identifies them by hand.

## Method: from a feature to its code

This is how the rain effect was traced, and it works for any feature:

1. **Find a starting point.** A file name, a texture name, a class name or a script command. Run `DumpXrefs.java`
   with it as the keyword. Asset paths often have no resolved reference (AArch64 builds addresses in two
   instructions), but class names from RTTI always lead somewhere.
2. **Go from the class to its methods.** Use `class-inventory.md`, or `Refs.java` and `FindPtr.java`: the class's
   vtables refer to its typeinfo, and a vtable lists every virtual method. The constructor is the function that
   stores the vtable's address; `Refs.java` on the vtable shows it.
3. **Read the methods that matter.** Search the whole-program export (`DecompileAll.java`) or decompile them one at a
   time (`DecompileAt.java`), and dump the constants they load (`DumpData.java`). A typical class has `update`,
   `render`, helpers such as `step` or `spawn`, and a constructor whose parameters match the script command that
   creates the object.
4. **Read around the decompiler's gaps.** Small helpers that use only registers decompile to an empty body. Read them
   with `Disasm.java`, and read the caller's disassembly to see which registers hold what.
5. **Name what you found** in `re/manual_symbols.csv`, regenerate `re/symbols.csv` with `make_symbols.py`, and apply it
   again with `ApplySymbols.java`.
6. **Write it up** in `engine-internals.md`: behaviour, constants, formulas, addresses.
7. **Re-implement it in the port** from the write-up, with tests for the parts that are pure logic.
8. **Check** the same moment in the original and the port ([below](#finding-the-same-moment-in-the-port-and-the-original)).
   When the effect is random, measure instead of judging by eye (for example, mean minus median brightness over many
   frames).

## Shaders

The 53 GPU programs are embedded in the executable ([engine-internals.md](engine-internals.md) §7, "Shaders"). To
read one:

1. Extract it: `-postScript ExtractShaders.java 71001de1c0 <program id>... <out dir>` (`71001de1c0` is the engine's
   program table) writes `program_<id>_vs.code`, `program_<id>_fs.code` (GPU code) and the matching `.ctrl` files
   (control sections), and logs each blob's header.
2. Strip the first 0x30 bytes (the NVN header) from the `.code` file; the Maxwell shader program header starts at
   offset 0x30.
3. Decompile it to GLSL: `tools/shadertools/Ryujinx.ShaderTools.exe <file> <out.glsl>`. ShaderTools comes with the
   source of Ryubing, a fork of the Ryujinx emulator (git.ryujinx.app/ryubing/ryujinx; the copy used was 1.3.2). Build
   it with the .NET SDK version that the source's `global.json` names, unpacked in `tools/dotnet` with `DOTNET_ROOT`
   set to that folder. With the source in `tools/ryubing`, run there:
   `dotnet build src/Ryujinx.ShaderTools -c Release -o ../shadertools`. The Ryubing source, the
   SDK and ShaderTools are not in the repository.
4. Constants that appear as `c1.data[N]` are in the literal pool right after the last instruction of the code
   section: look for the first float-looking words after the code.

Uniform blocks: the engine's `setUniform(slot, …)` slot N appears as `c(N + 3)` in the decompiled GLSL. Textures bound
to slots 0 and 1 appear as `tcb_8` and `tcb_A`.

### Adding a shader to the port

`shin-render-shaders/build.rs` turns every `wgsl/*.wgsl` file into a shader program: `wiper_whirl.wgsl` becomes
`WiperWhirl` and `WiperWhirlBindings`. Textures and samplers are paired by name (`<name>_texture` with
`<name>_sampler`). The build script rewrites `types.wgsl` only when its contents change, and Cargo reruns it when a
shader changes or a `.wgsl` file is added to or removed from `wgsl/`. A new shader therefore gets its bindings on the
next build, and a build with no shader change does not rerun the script.

## Finding the same moment in the port and the original

- **Port (`shin`):** run with `--fast-forward-to <script address>`. Write the address with a `0x` prefix
  (`--fast-forward-to 0xa97c8`); without it the number is read as decimal. The game fast-forwards to that address,
  stops there, and then runs normally. The address must be the start of an instruction, for example the
  address of a `WAIT` that holds the shot you want. Two ways to find one:
  - `sdu scenario export-script <main.snr> <file>` lists every instruction with its address
    ([modkit.md](modkit.md#the-listing));
  - running with `RUST_LOG=shin_core::vm=trace` logs every instruction with its `pc` (its address).
- **Original (Eden):** on the title screen choose *Start*, then the episode. Never choose *Continue*, which opens the
  latest save. Then use the in-game chapter jump (*Plus*: next chapter; *Minus*: start of the previous or current
  chapter; confirm with *Yes*) and *R* to turn text skip on and off. Chapter starts are reliable points to line the
  two up.

### Capturing the same line of text in both

A line of text is an exact point to line the two up. Give both tools the script's message ids, as
`sdu scenario disassemble` prints them (`MSGSET { msg_id: 301, ... }`). Each saves one PNG per line once the line has
typed out and stayed still for 4 seconds.

- **Port:** `shin --capture-messages 297,301,420 --capture-dir captures/port` fast-forwards from the start, stops at
  each line, saves `<id>.png` at the window's canvas size (1920x1080 on a display at 100% scaling) and quits after
  the last line.
- **Original (Eden):**
  1. In Eden, turn on Settings > Debug > *Enable GDB Stub* (port 6543).
  2. From the repository root, run
     `python -I research/tools/compare/eden_capture.py --messages 297,301,420 --out captures/original`.
  3. In Eden, start Episode 1 (title > *Start*; the title cursor starts on *Continue*, so move it) and turn on text
     skip (*R*). The script's own description lists the keyboard keys it sends to Eden.
  4. The script stops at Eden's breakpoint on the MSGSET constructor for each line, turns skip off a few lines before
     each target, steps line by line, and saves Eden's own screenshot (1920x1080 at 1x render scale, 5760x3240 at
     3x).
  5. Restart Eden before each run: its GDB server accepts no new connection once a previous one has resumed the game
     and left. The script's description explains how it works around Eden's debugger.

  `--shot <file.png>` instead saves one screenshot of what Eden shows now (for menus; no debugger needed) and exits.

The game internally passes the script's message id minus one ([engine-internals.md](engine-internals.md) §10); both
tools take and print the script's ids. Expect differences from animation timing (blinking, the pulsing wait arrow)
as well as real ones.

For a later episode, add `--episode N` to the port's command, so it reaches the line through that episode's own
set-up. To score a pair for the port's accuracy figure, capture Eden at 1x (1920x1080, no resizing) and count the
share of pixels within 32/255 of the port's; [alignment-plan.md](alignment-plan.md#accuracy) lists every scored
comparison and the formula.
