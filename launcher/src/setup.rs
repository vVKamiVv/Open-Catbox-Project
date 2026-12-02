//! First-run setup: turns the player's own Switch dump into the files the port reads, with the
//! native reader in [`crate::nx`] (no external tools).
//!
//! 1. The game file, told apart by its contents: an NSP or XCI (encrypted, so prod.keys is needed) or a .nup
//!    (files already unpacked, no keys). In an NSP or XCI, the base game's program NCA has the game's title
//!    ID and a plain RomFS; its title key comes from the NSP's common ticket, or from `title.keys` for
//!    personalised tickets (a cartridge's NCAs have no ticket: their key is in the NCA). `data.rom` is
//!    streamed out of its RomFS.
//! 2. The 1.0.3 update (optional), from its own NSP or from inside the game file: `main` from the program
//!    NCA's ExeFS, and `patch.rom` (the 1.0.3 Japanese script fixes) from its RomFS, a BKTR patch read on top
//!    of the base RomFS. In a .nup, both are plain files of its update package.
//! 3. Every file is hashed while it is written and checked against the known dumps (a mismatch is a warning;
//!    against a .nup's own checksums, an error), then moved into the data folder. Outputs go to
//!    `<data>/.setup` first, deleted on failure.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::nx::{self, nup, FileRegion, Format, Keys, Nca, PfsFile, Storage, FS_PFS0, FS_ROMFS};

pub const BASE_TITLE: &str = "01006a300ba2c000";
const BASE_ID: u64 = 0x01006a300ba2c000;
pub const DATA_ROM_SHA256: &str =
    "6d90eb0bacacf769a7e4634407622b047acd711c47debb28136d7bab3fd0e591";
/// `main` of the 1.0.3 update (the version the port's research is based on).
const UPDATE_MAIN_SHA256: &str = "4670d3404cca2ed30d8bd1dfac243f8d50082c7ebea1e0ef4c6fe7ae01a646f3";
/// `patch.rom` of the 1.0.3 update's RomFS.
const UPDATE_PATCH_SHA256: &str =
    "4c82e74e13fe13e974545211b332c93f73d10a7f63ddcd461db73f47e341fcd8";

const NOT_A_DUMP: &str = "This file is not a Switch game dump (.nsp, .xci or .nup).";
const NO_DATA_ROM: &str =
    "The base game has no data.rom. Is this really Umineko no Naku Koro ni Saku?";

pub struct Input {
    pub base: PathBuf,
    pub update: Option<PathBuf>,
    /// Needed for an NSP or XCI, not for a .nup
    pub prod_keys: Option<PathBuf>,
    pub title_keys: Option<PathBuf>,
}

/// `(step label, fraction 0..1)`
pub type Progress<'a> = &'a dyn Fn(&str, f64);

type TitleKeys = HashMap<[u8; 16], [u8; 16]>;

/// A file to unpack: its bytes, its size, and the SHA-256 a .nup records for it
struct Source {
    read: Box<dyn Read>,
    size: u64,
    sha256: Option<String>,
}

/// data.rom, and the update's main and patch.rom when there is an update
type Sources = (Source, Option<(Source, Source)>);

/// Runs the whole setup. Returns warnings (non-fatal problems) on success.
pub fn run(data: &Path, input: &Input, progress: Progress) -> Result<Vec<String>, String> {
    let tmp = data.join(".setup");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).map_err(|e| format!("Cannot create {}: {e}", tmp.display()))?;
    let result = run_in(data, &tmp, input, progress);
    let _ = fs::remove_dir_all(&tmp);
    // nothing should carry key material into a message, but keep long hex runs out of the UI regardless
    result.map_err(|e| redact_hex(&e))
}

fn run_in(
    data: &Path,
    tmp: &Path,
    input: &Input,
    progress: Progress,
) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    for (what, path) in [
        ("game file", Some(&input.base)),
        ("prod.keys", input.prod_keys.as_ref()),
        ("update file", input.update.as_ref()),
        ("title.keys", input.title_keys.as_ref()),
    ] {
        if let Some(path) = path {
            if !path.is_file() {
                return Err(format!("The {what} was not found: {}", path.display()));
            }
        }
    }

    progress("Reading the base game", 0.0);
    let (game, format) = open(&input.base)?;
    let (data_rom, ja) = match format {
        Some(Format::Nup) => open_nup(game, input, progress)?,
        Some(_) => open_nca(input, progress)?,
        None => return Err(NOT_A_DUMP.into()),
    };

    let needed = data_rom.size.saturating_add(1 << 30);
    if let Ok(free) = fs4::available_space(data) {
        if free < needed {
            return Err(format!(
                "Not enough free space in {}: setup needs about {} GB, {} GB are free.",
                data.display(),
                gb(needed),
                gb(free)
            ));
        }
    }

    let path = tmp.join("data.rom");
    let hash = extract(data_rom, &path, "Extracting data.rom", progress)?;
    if hash != DATA_ROM_SHA256 {
        warnings.push(format!("data.rom does not match the known 1.0.0 dump (SHA-256 {hash}). The game may still run, but this dump is untested."));
    }

    // --- 1.0.3 update (Japanese) ---
    let mut ja_files = None;
    if let Some((main_src, patch_src)) = ja {
        let main = tmp.join("main");
        if extract(main_src, &main, "Extracting the update's main", progress)? != UPDATE_MAIN_SHA256
        {
            warnings.push(
                "The update's main is not the known 1.0.3 build. Japanese may not work.".into(),
            );
        }
        let patch = tmp.join("patch.rom");
        if extract(patch_src, &patch, "Extracting the 1.0.3 script", progress)?
            != UPDATE_PATCH_SHA256
        {
            warnings.push(
                "The update's patch.rom is not the known 1.0.3 one. Japanese may not work.".into(),
            );
        }
        ja_files = Some((main, patch));
    }

    progress("Installing", 1.0);
    move_file(&path, &data.join("data.rom"))?;
    if let Some((main, patch)) = ja_files {
        let ja_dir = data.join("languages").join("ja");
        let _ = fs::remove_dir_all(&ja_dir);
        fs::create_dir_all(ja_dir.join("exefs")).map_err(|e| e.to_string())?;
        move_file(&main, &ja_dir.join("exefs").join("main"))?;
        move_file(&patch, &ja_dir.join("patch.rom"))?;
        let _ = fs::write(ja_dir.join("version.txt"), "1.0.3");
    }
    Ok(warnings)
}

/// Opens a dump and tells its format by its contents (`None`: not a dump).
fn open(path: &Path) -> Result<(FileRegion, Option<Format>), String> {
    let mut file =
        FileRegion::whole(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
    let len = file.len();
    let format = nx::detect(&mut file, len).map_err(|e| e.to_string())?;
    Ok((file, format))
}

/// "nsp", "xci" or "nup" for the setup screen, which asks only for the files that one needs; `None` for anything else
pub fn game_kind(path: &Path) -> Option<&'static str> {
    match open(path).ok()?.1? {
        Format::Nsp => Some("nsp"),
        Format::Xci => Some("xci"),
        Format::Nup => Some("nup"),
    }
}

/// Whether the game file holds the update too (Japanese can be unpacked from it alone); false when it can't be read.
pub fn holds_update(game: &Path, prod_keys: Option<&Path>) -> bool {
    match open(game) {
        Ok((file, Some(Format::Nup))) => nup::Nup::open(file).is_ok_and(|n| {
            n.packages
                .iter()
                .any(|p| is_update_package(&n, p).is_some())
        }),
        Ok((_, Some(_))) => prod_keys
            .and_then(|p| read_text(p, "prod.keys").ok())
            .and_then(|text| programs(game, &Keys::parse(&text)).ok())
            .is_some_and(|c| c.update.is_some()),
        _ => false,
    }
}

fn read_text(path: &Path, what: &str) -> Result<String, String> {
    crate::open_picked(path)
        .and_then(std::io::read_to_string)
        .map_err(|e| format!("Cannot read {what}: {e}"))
}

// --- .nup ---

/// An update package of this game (an update's own title ID, or the base's at a higher version, as packers
/// write it), with the SHA-256 of its `main` if it has one
fn is_update_package<'a>(n: &'a nup::Nup, p: &nup::Package) -> Option<Option<&'a [u8; 32]>> {
    (p.kind == nup::UPDATE && p.title_id & !0x800 == BASE_ID)
        .then(|| n.find(p, "exefs/main").map(|f| &f.sha256))
}

fn open_nup(file: FileRegion, input: &Input, progress: Progress) -> Result<Sources, String> {
    let n = nup::Nup::open(file).map_err(|e| format!("This .nup can't be read: {e}."))?;
    if input.update.is_some() {
        progress("Reading the update", 0.0);
        // the update NSP's RomFS is a patch over the base game's RomFS image, which a .nup doesn't have
        return Err(
            "An update .nsp can't be added to a .nup. Choose a .nup that holds the update.".into(),
        );
    }
    let base = match n.packages.iter().find(|p| p.kind == nup::BASE) {
        Some(p) if p.title_id == BASE_ID => p,
        Some(p) => return Err(different_title(p.title_id)),
        None => {
            return Err("This .nup has no base game. Choose one that holds the base game.".into())
        }
    };
    let source = |p: &nup::Package, path: &str, missing: &str| -> Result<Source, String> {
        let f = n.find(p, path).ok_or(missing)?;
        Ok(Source {
            read: n.open_file(f).map_err(|e| e.to_string())?,
            size: f.size,
            sha256: Some(nx::hex(&f.sha256)),
        })
    };
    let data_rom = source(base, "romfs/data.rom", NO_DATA_ROM)?;

    // the 1.0.3 one if there are several, else the newest
    let updates: Vec<_> = n
        .packages
        .iter()
        .filter_map(|p| Some((p, is_update_package(&n, p)?)))
        .collect();
    let update = updates
        .iter()
        .find(|(_, main)| main.is_some_and(|h| nx::hex(h) == UPDATE_MAIN_SHA256))
        .or_else(|| updates.iter().max_by_key(|(p, _)| p.version));
    let ja = match update {
        Some((p, _)) => Some((
            source(p, "exefs/main", "The update has no main in its ExeFS.")?,
            source(p, "romfs/patch.rom", "The update's RomFS has no patch.rom.")?,
        )),
        None => None,
    };
    Ok((data_rom, ja))
}

// --- NSP and XCI ---

fn open_nca(input: &Input, progress: Progress) -> Result<Sources, String> {
    let prod_keys = input
        .prod_keys
        .as_ref()
        .ok_or("prod.keys is needed for an .nsp or .xci file.")?;
    let keys = Keys::parse(&read_text(prod_keys, "prod.keys")?);
    if keys.get::<32>("header_key").is_err() {
        return Err("This prod.keys has no header_key. Please choose the prod.keys dumped from your Switch (e.g. with Lockpick_RCM).".into());
    }
    let title_keys = match &input.title_keys {
        Some(p) => nx::parse_title_keys(&read_text(p, "title.keys")?),
        None => HashMap::new(),
    };

    let mut game = programs(&input.base, &keys)?;
    let base = game.base.take().ok_or(match game.update {
        Some(_) => "This is the 1.0.3 update. Please choose the base game here.",
        None => "This file contains no game program.",
    })?;
    let base_key = game.key(&base, &keys, &title_keys)?;
    let romfs = base
        .find_section(FS_ROMFS)
        .ok_or("The base game's program has no RomFS.")?;
    let base_romfs = || base.section(romfs, base_key).map_err(|e| e.to_string());
    let mut section = base_romfs()?;
    let (offset, size) = nx::find_root_file(&mut section, base.fs_header(romfs), "data.rom")
        .map_err(|e| e.to_string())?
        .ok_or(NO_DATA_ROM)?;
    let data_rom = Source {
        read: Box::new(nx::Reader::new(Box::new(section), offset, size)),
        size,
        sha256: None,
    };

    // an update picked on its own wins over one inside the game file
    let (mut container, update) = match &input.update {
        Some(path) => {
            progress("Reading the update", 0.0);
            let mut c = programs(path, &keys)?;
            let update = c.update.take().ok_or(match c.base {
                Some(_) => "This is the base game. Please choose the 1.0.3 update here.",
                None => "This file contains no game program.",
            })?;
            (c, Some(update))
        }
        None => {
            let update = game.update.take();
            (game, update)
        }
    };
    let Some(nca) = update else {
        return Ok((data_rom, None));
    };
    let key = container.key(&nca, &keys, &title_keys)?;

    let exefs = nca
        .find_section(FS_PFS0)
        .ok_or("The update has no ExeFS.")?;
    let mut section = nca.section(exefs, key).map_err(|e| e.to_string())?;
    let pfs0 = nx::le_u64(nca.fs_header(exefs), 0x40);
    let files = nx::pfs0_files(&mut section, pfs0).map_err(|e| e.to_string())?;
    let main = files
        .iter()
        .find(|f| f.name == "main")
        .ok_or("The update's ExeFS has no main.")?;
    let main = Source {
        read: Box::new(nx::Reader::new(Box::new(section), main.offset, main.size)),
        size: main.size,
        sha256: None,
    };

    let romfs = nca
        .find_section(FS_ROMFS)
        .ok_or("The update has no RomFS.")?;
    let mut patched =
        nx::open_patch(&nca, romfs, key, Box::new(base_romfs()?)).map_err(|e| e.to_string())?;
    let (offset, size) = nx::find_root_file(&mut patched, nca.fs_header(romfs), "patch.rom")
        .map_err(|e| e.to_string())?
        .ok_or("The update's RomFS has no patch.rom.")?;
    let patch = Source {
        read: Box::new(nx::Reader::new(Box::new(patched), offset, size)),
        size,
        sha256: None,
    };
    Ok((data_rom, Some((main, patch))))
}

/// The program NCAs of an NSP, or of an XCI's secure partition: the base game's, and an update's (its RomFS
/// a BKTR patch). A merged dump can hold both.
struct Programs {
    file: FileRegion,
    files: Vec<PfsFile>,
    base: Option<Nca>,
    update: Option<Nca>,
}

fn different_title(id: u64) -> String {
    format!(
        "This is a different game ({id:016x}), not Umineko no Naku Koro ni Saku ({BASE_TITLE})."
    )
}

fn programs(path: &Path, keys: &Keys) -> Result<Programs, String> {
    let (mut file, format) = open(path)?;
    let files = match format {
        Some(Format::Nsp) => nx::pfs0_files(&mut file, 0),
        Some(Format::Xci) => nx::xci_secure(&mut file),
        _ => return Err(NOT_A_DUMP.into()),
    }
    .map_err(|_| NOT_A_DUMP)?;
    if files.iter().any(|f| f.name.ends_with(".ncz")) {
        return Err("Compressed dumps (.nsz, .xcz) aren't supported. Decompress it first.".into());
    }
    let (mut base, mut update) = (None, None);
    for f in files.iter().filter(|f| f.name.ends_with(".nca")) {
        let nca = Nca::open(file.sub(f.offset, f.size).map_err(|_| NOT_A_DUMP)?, keys)
            .map_err(|e| e.to_string())?;
        if nca.content_type() != 0 {
            continue;
        }
        // an update's program NCA has the base game's program ID (its meta NCA has the update's)
        if nca.title_id() & !0x800 != BASE_ID {
            return Err(different_title(nca.title_id()));
        }
        if nca.is_patch() {
            update = Some(nca);
        } else {
            base = Some(nca);
        }
    }
    Ok(Programs {
        file,
        files,
        base,
        update,
    })
}

impl Programs {
    /// The section key of one of these NCAs: from a ticket of the dump with the NCA's rights ID, or title.keys.
    fn key(&mut self, nca: &Nca, keys: &Keys, title_keys: &TitleKeys) -> Result<[u8; 16], String> {
        let title_key = match nca.rights_id() {
            None => None,
            Some(rights) => {
                let mut ticket = None;
                for f in self.files.iter().filter(|f| f.name.ends_with(".tik")) {
                    let mut b = vec![0u8; f.size.min(0x1000) as usize];
                    self.file
                        .read_at(f.offset, &mut b)
                        .map_err(|e| e.to_string())?;
                    let t = nx::parse_ticket(&b).ok_or("The dump's ticket could not be read.")?;
                    // (a merged dump has one per title)
                    if ticket.is_none() || t.rights_id == rights {
                        ticket = Some(t);
                    }
                }
                Some(match ticket {
                    Some(t) if !t.personalised && t.rights_id == rights => t.title_key,
                    // personalised: the title key is encrypted for one console, so title.keys must provide it
                    _ => *title_keys.get(&rights).ok_or(match ticket {
                        Some(t) if t.personalised => "This dump has a personalised ticket. Please also choose the title.keys dumped from your console.",
                        _ => "This dump has no usable ticket. Please also choose the title.keys dumped from your console.",
                    })?,
                })
            }
        };
        nca.content_key(keys, title_key).map_err(|e| e.to_string())
    }
}

/// Streams a file out of a dump, reporting bytes done / total; returns its SHA-256.
fn extract(
    mut src: Source,
    dest: &Path,
    label: &str,
    progress: Progress,
) -> Result<String, String> {
    progress(label, 0.0);
    let size = src.size;
    let hash = nx::copy_out(&mut src.read, size, dest, &mut |done| {
        progress(
            &format!("{label} ({} of {})", human(done), human(size)),
            done as f64 / size.max(1) as f64,
        )
    })
    .map_err(|e| format!("{label} failed: {e}"))?;
    if src.sha256.is_some_and(|h| h != hash) {
        let name = dest.file_name().unwrap_or_default().to_string_lossy();
        return Err(format!(
            "The game file is damaged: its {name} doesn't match its checksum. Copy it again."
        ));
    }
    Ok(hash)
}

fn human(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
    } else {
        format!("{:.0} MB", bytes as f64 / (1u64 << 20) as f64)
    }
}

/// Rename, or copy + delete across volumes.
fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    let _ = fs::remove_file(to);
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    fs::copy(from, to).map_err(|e| format!("Cannot write {}: {e}", to.display()))?;
    let _ = fs::remove_file(from);
    Ok(())
}

/// Replaces runs of 32+ hex digits (the length of a 16-byte key) with `<redacted>`.
fn redact_hex(text: &str) -> String {
    let mut out = String::new();
    let mut run = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_hexdigit() {
            run.push(c);
            continue;
        }
        out.push_str(if run.len() >= 32 { "<redacted>" } else { &run });
        run.clear();
        out.push(c);
    }
    out.pop();
    out
}

pub fn no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

fn gb(bytes: u64) -> u64 {
    bytes.div_ceil(1 << 30)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_key_length_hex_only() {
        assert_eq!(
            redact_hex("key 00112233445566778899aabbccddeeff ok 01006a300ba2c000"),
            "key <redacted> ok 01006a300ba2c000"
        );
    }

    use crate::nx::nup::tests::{build, write};
    use crate::nx::nup::{BASE, UPDATE};

    fn run_nup(
        name: &str,
        bytes: &[u8],
        update: Option<PathBuf>,
    ) -> (Result<Vec<String>, String>, PathBuf) {
        let base = write(name, bytes);
        let data =
            std::env::temp_dir().join(format!("catbox-test-{}-{name}-data", std::process::id()));
        fs::create_dir_all(&data).unwrap();
        let input = Input {
            base: base.clone(),
            update,
            prod_keys: None,
            title_keys: None,
        };
        let result = run(&data, &input, &|_, _| {});
        let _ = fs::remove_file(base);
        if result.is_err() {
            assert!(!data.join("data.rom").exists());
            let _ = fs::remove_dir_all(&data);
        }
        (result, data)
    }

    fn holds(name: &str, bytes: &[u8]) -> bool {
        let path = write(name, bytes);
        let holds = holds_update(&path, None);
        let _ = fs::remove_file(path);
        holds
    }

    #[test]
    fn nup_with_its_update() {
        let bytes = build(&[
            (
                BASE_ID,
                BASE,
                0,
                &[
                    (true, "data.rom", b"rom", true),
                    (false, "main", b"old", false),
                ],
            ),
            (
                BASE_ID,
                UPDATE,
                0x30000,
                &[
                    (true, "patch.rom", b"patch", true),
                    (false, "main", b"new", false),
                ],
            ),
        ]);
        let (result, data) = run_nup("game.nup", &bytes, None);
        // none of them the known files
        assert_eq!(result.unwrap().len(), 3);
        assert_eq!(fs::read(data.join("data.rom")).unwrap(), b"rom");
        assert_eq!(
            fs::read(data.join("languages/ja/exefs/main")).unwrap(),
            b"new"
        );
        assert_eq!(
            fs::read(data.join("languages/ja/patch.rom")).unwrap(),
            b"patch"
        );
        assert!(!data.join(".setup").exists());
        assert!(holds("held.nup", &bytes));
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn nup_refusals() {
        let base_only = build(&[(BASE_ID, BASE, 0, &[(true, "data.rom", b"rom", false)])]);
        assert!(!holds("base.nup", &base_only));
        let update = write("u.nsp", b"PFS0");
        let (result, _) = run_nup("plus.nup", &base_only, Some(update.clone()));
        let _ = fs::remove_file(update);
        assert!(result.unwrap_err().contains("can't be added to a .nup"));

        // a changed byte of data.rom's (raw) extent, at the end of the file
        let mut damaged = base_only.clone();
        let at = damaged.len() - 16;
        damaged[at] ^= 1;
        let (result, _) = run_nup("damaged.nup", &damaged, None);
        assert!(result.unwrap_err().starts_with("The game file is damaged"));

        let other = build(&[(
            0x0100000000010000,
            BASE,
            0,
            &[(true, "data.rom", b"rom", false)],
        )]);
        assert!(run_nup("other.nup", &other, None)
            .0
            .unwrap_err()
            .contains("different game"));

        let (result, _) = run_nup("text.nup", b"not a dump at all", None);
        assert_eq!(result.unwrap_err(), NOT_A_DUMP);
        let (result, _) = run_nup("game.nsp", b"PFS0", None);
        assert!(result.unwrap_err().contains("prod.keys is needed"));
    }

    /// End-to-end run on a real dump (never committed): set NX_BASE (an NSP; or NX_XCI, or NX_NUP for a .nup,
    /// without NX_UPDATE), NX_UPDATE, NX_KEYS, NX_TITLEKEYS and NX_OUT, then
    /// `cargo test --release -p open-catbox-launcher -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_dump() {
        let var = |k| std::env::var_os(k).map(PathBuf::from);
        let input = Input {
            base: var("NX_NUP").or(var("NX_XCI")).or(var("NX_BASE")).unwrap(),
            update: var("NX_UPDATE"),
            prod_keys: var("NX_KEYS"),
            title_keys: var("NX_TITLEKEYS"),
        };
        let out = var("NX_OUT").unwrap();
        let warnings = run(&out, &input, &|label, f| {
            eprintln!("{label} {:.0}%", f * 100.0)
        })
        .unwrap();
        eprintln!("warnings: {warnings:?}");
    }
}
