An unfinished assembler for `.snr` scenario files, inherited from upstream `shin` and exposed in `sdu` as `sdu assembler`
(`sdu asm`).

Built on a `rowan` and `salsa` parser/compiler pipeline so it can be reused for IDE tooling or generating test `.snr`
files from `.sal` sources (with `--headers-from` supplying a donor `.snr`'s headers).

As of 2026-12-08, it supports four script commands: `EXIT`, `WAIT`, `MSGINIT`, and `MSGSET`.

Open Catbox story mods do not use `shin-asm`; they use `script.patch` via `sdu scenario export-script` and
`sdu scenario apply-patch` (`shin-core/src/format/scenario/script_text.rs`).

