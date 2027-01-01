//! Translation patches, downloaded from their authors' GitHub releases (never bundled with the launcher), or
//! installed from a copy the player already has.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;

/// `(id, GitHub repo)`; the release asset is the Atmosphère layout `patch_atmos.zip`.
pub const PATCHES: &[(&str, &str)] = &[
    ("en", "andOlga/umineko-catbox-english"),
    ("enx", "Foxdear/umineko-catbox-X-english"),
];

/// Translations with no release the launcher could download, installed from the player's own copy of the patch
/// ([`install_from`]): `zh` is the Simplified Chinese fan translation, distributed as an Atmosphère or Yuzu `.zip`.
pub const LOCAL: &[&str] = &["zh"];
const ASSET: &str = "patch_atmos.zip";
const USER_AGENT: &str = "OpenCatbox-Launcher";

#[derive(Serialize, Clone)]
pub struct Release {
    pub id: String,
    pub tag: String,
    pub url: String,
    pub size: u64,
}

pub fn repo(id: &str) -> Result<&'static str, String> {
    PATCHES
        .iter()
        .find(|(i, _)| *i == id)
        .map(|(_, r)| *r)
        .ok_or_else(|| format!("Unknown translation '{id}'"))
}

/// Requests that give up when the connection stalls: 15 s to connect, then 30 s without data at any point (a whole
/// download may take as long as it needs)
fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(15))
        .timeout_read(std::time::Duration::from_secs(30))
        .build()
}

pub fn latest(id: &str) -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", repo(id)?);
    let json: serde_json::Value = agent()
        .get(&url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Cannot reach GitHub: {e}"))?
        .into_json()
        .map_err(|e| e.to_string())?;
    let asset = json["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|a| a["name"] == ASSET))
        .ok_or_else(|| {
            format!(
                "The latest release of {} has no {ASSET}.",
                repo(id).unwrap_or(id)
            )
        })?;
    Ok(Release {
        id: id.into(),
        tag: json["tag_name"].as_str().unwrap_or("?").into(),
        url: asset["browser_download_url"]
            .as_str()
            .unwrap_or_default()
            .into(),
        size: asset["size"].as_u64().unwrap_or(0),
    })
}

/// Installed version of a language (its `version.txt`), if its files are complete.
pub fn installed(data: &Path, id: &str) -> Option<String> {
    let dir = data.join("languages").join(id);
    let complete =
        dir.join("exefs").join("main").is_file() && (id == "ja" || dir.join("patch.rom").is_file());
    complete.then(|| {
        fs::read_to_string(dir.join("version.txt"))
            .unwrap_or_else(|_| "installed".into())
            .trim()
            .to_string()
    })
}

/// Downloads the latest release and installs it as `<data>/languages/<id>`. Returns the installed tag.
pub fn install(data: &Path, id: &str, progress: &dyn Fn(f64)) -> Result<String, String> {
    let release = latest(id)?;
    let langs = data.join("languages");
    fs::create_dir_all(&langs).map_err(|e| e.to_string())?;
    let zip = langs.join(format!("{id}.zip.part"));
    let staging = langs.join(format!("{id}.new"));
    let result = download(&release, &zip, progress).and_then(|_| {
        let _ = fs::remove_dir_all(&staging);
        unpack(&zip, &staging, &|_| {})?;
        fs::write(staging.join("version.txt"), &release.tag).map_err(|e| e.to_string())?;
        swap_in(&staging, &langs.join(id))
    });
    let _ = fs::remove_file(&zip);
    let _ = fs::remove_dir_all(&staging);
    result.map(|_| release.tag)
}

/// Installs a [`LOCAL`] translation as `<data>/languages/<id>` from the player's copy of its patch: its
/// `.zip`, or a folder with the same files unpacked (such as a dump unpacked into `romfs/` and `exefs/`). Takes the
/// same three things as a download. Returns the version shown for it: the zip's or the folder's name.
pub fn install_from(
    data: &Path,
    id: &str,
    source: &Path,
    progress: &dyn Fn(f64),
) -> Result<String, String> {
    if !LOCAL.contains(&id) {
        return Err(format!("'{id}' is downloaded, not installed from a file"));
    }
    let langs = data.join("languages");
    fs::create_dir_all(&langs).map_err(|e| e.to_string())?;
    let staging = langs.join(format!("{id}.new"));
    let _ = fs::remove_dir_all(&staging);
    let name = if source.is_dir() {
        source.file_name()
    } else {
        source.file_stem()
    };
    let version: String = name
        .map(|n| n.to_string_lossy().trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "installed".into())
        .chars()
        .take(60)
        .collect();
    let result = if source.is_dir() {
        copy_folder(source, &staging, progress)
    } else {
        unpack(source, &staging, progress)
    }
    .and_then(|_| check_magic(&staging))
    .and_then(|_| fs::write(staging.join("version.txt"), &version).map_err(|e| e.to_string()))
    .and_then(|_| swap_in(&staging, &langs.join(id)));
    let _ = fs::remove_dir_all(&staging);
    result.map(|_| version)
}

/// A wrong file picked by mistake shows here rather than as a game that does not start
fn check_magic(dir: &Path) -> Result<(), String> {
    let starts_with = |path: PathBuf, magic: &[u8]| -> bool {
        let mut head = [0u8; 4];
        File::open(path)
            .and_then(|mut f| f.read_exact(&mut head))
            .is_ok()
            && head == magic
    };
    if !starts_with(dir.join("patch.rom"), b"ROM2") {
        return Err("Its patch.rom is not a game archive (ROM2).".into());
    }
    if !starts_with(dir.join("exefs").join("main"), b"NSO0") {
        return Err("Its exefs/main is not the game's executable (NSO).".into());
    }
    Ok(())
}

/// Puts `new` in place of `target`, keeping the old copy until the new one is in, so a failure never leaves neither
fn swap_in(new: &Path, target: &Path) -> Result<(), String> {
    let mut old = target.as_os_str().to_owned();
    old.push(".old");
    let old = std::path::PathBuf::from(old);
    // an earlier swap whose rollback failed left the only copy aside: it comes back before anything else
    if !target.exists() && old.exists() {
        fs::rename(&old, target).map_err(|e| e.to_string())?;
    }
    let _ = fs::remove_dir_all(&old);
    let had_old = target.exists();
    if had_old {
        fs::rename(target, &old)
            .map_err(|e| format!("Cannot replace the old version (is the game running?): {e}"))?;
    }
    if let Err(e) = fs::rename(new, target) {
        if had_old {
            let _ = fs::rename(&old, target);
        }
        return Err(e.to_string());
    }
    let _ = fs::remove_dir_all(&old);
    Ok(())
}

fn download(release: &Release, to: &Path, progress: &dyn Fn(f64)) -> Result<(), String> {
    let resp = agent()
        .get(&release.url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;
    let total = resp
        .header("Content-Length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(release.size)
        .max(1);
    let mut reader = resp.into_reader();
    let mut file = File::create(to).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 1 << 20];
    let mut done = 0u64;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        progress(done as f64 / total as f64);
    }
    if release.size != 0 && done != release.size {
        return Err(format!(
            "Download incomplete ({done} of {} bytes).",
            release.size
        ));
    }
    Ok(())
}

/// Where a file of a patch goes in the language folder, from its path in the archive or folder (`\` read as `/`), or
/// None for one the port does not need: `romfs/patch.rom`, `exefs/main` and the IPS patches named by a build id,
/// under `exefs_patches/` (Atmosphère) or `exefs/` (Yuzu). The name is untrusted: the result is always one of
/// these fixed names.
fn destination(name: &str) -> Option<PathBuf> {
    let name = format!("/{}", name.replace('\\', "/"));
    let lower = name.to_ascii_lowercase();
    let file_name = name.rsplit('/').next().unwrap_or_default();
    let stem = file_name
        .strip_suffix(".ips")
        .or_else(|| file_name.strip_suffix(".IPS"))
        .unwrap_or_default();
    if lower.ends_with("/romfs/patch.rom") {
        Some("patch.rom".into())
    } else if lower.ends_with("/exefs/main") {
        Some(Path::new("exefs").join("main"))
    } else if (lower.contains("/exefs_patches/") || lower.contains("/exefs/"))
        && !stem.is_empty()
        && stem.chars().all(|c| c.is_ascii_hexdigit())
    {
        Some(Path::new("exefs").join(format!("{stem}.ips")))
    } else {
        None
    }
}

/// Copies `from` to `to` in pieces, adding them to `done` and reporting `done / total`
fn copy_counting(
    from: &mut impl Read,
    to: &Path,
    done: &mut u64,
    total: u64,
    progress: &dyn Fn(f64),
) -> io::Result<()> {
    let mut out = File::create(to)?;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = from.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        *done += n as u64;
        progress((*done as f64 / total.max(1) as f64).clamp(0.0, 1.0));
    }
    out.sync_all()
}

/// Copies just the three things the port needs out of the patch archive. Entry names are untrusted:
/// files are only ever written under fixed names.
fn unpack(zip: &Path, dir: &Path, progress: &dyn Fn(f64)) -> Result<(), String> {
    // a zip picked on Android opens only through the picker's descriptor
    let mut archive = zip::ZipArchive::new(crate::open_picked(zip).map_err(|e| e.to_string())?)
        .map_err(|e| format!("This is not a valid zip: {e}"))?;
    fs::create_dir_all(dir.join("exefs")).map_err(|e| e.to_string())?;
    let mut wanted = Vec::new();
    let mut total = 0u64;
    for i in 0..archive.len() {
        let entry = archive.by_index_raw(i).map_err(|e| e.to_string())?;
        let name = entry.name().map_err(|e| e.to_string())?;
        if let Some(dest) = destination(&name) {
            total = total.saturating_add(entry.size());
            wanted.push((i, dest));
        }
    }
    let mut done = 0;
    for (i, dest) in wanted {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().unwrap_or_default().to_string();
        copy_counting(&mut entry, &dir.join(dest), &mut done, total, progress)
            .map_err(|e| format!("Cannot unpack {name}: {e}"))?;
    }
    if !dir.join("patch.rom").is_file() || !dir.join("exefs").join("main").is_file() {
        return Err(
            "The archive does not have the expected layout (romfs/patch.rom and exefs/main)."
                .into(),
        );
    }
    Ok(())
}

/// The same three things out of a folder holding the patch unpacked. Links are not followed, and only a few levels
/// are searched (an Atmosphère copy has them 3 deep, under `contents/<title id>/`).
fn copy_folder(source: &Path, dir: &Path, progress: &dyn Fn(f64)) -> Result<(), String> {
    fn walk(root: &Path, at: &Path, depth: u32, found: &mut Vec<(PathBuf, PathBuf, u64)>) {
        let Ok(entries) = fs::read_dir(at) else {
            return;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() && depth < 5 {
                walk(root, &path, depth + 1, found);
            } else if kind.is_file() {
                let relative = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .into_owned();
                if let Some(dest) = destination(&relative) {
                    let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    found.push((path, dest, size));
                }
            }
        }
    }
    let mut found = Vec::new();
    walk(source, source, 0, &mut found);
    let mut rom = false;
    let mut main = None;
    let mut ips = None;
    for (path, dest, _) in &found {
        let duplicate = if dest == Path::new("patch.rom") {
            std::mem::replace(&mut rom, true)
        } else if dest == Path::new("exefs/main") {
            main.replace(path).is_some()
        } else {
            ips.replace(dest).is_some()
        };
        if duplicate {
            return Err(
                "Multiple patches found. Choose the top-level folder of a single unpacked patch."
                    .into(),
            );
        }
    }
    let Some(main) = main.filter(|_| rom) else {
        return Err("Missing romfs/patch.rom or exefs/main. Choose the top-level folder of the unpacked patch.".into());
    };
    if let Some(ips) = ips {
        // Atmosphère can hold patches for other games. An IPS name is the NSO build ID (sometimes shortened).
        let mut header = [0; 0x60];
        File::open(main)
            .and_then(|mut f| f.read_exact(&mut header))
            .map_err(|e| format!("Cannot read the build ID of exefs/main: {e}"))?;
        let id = crate::nx::hex(&header[0x40..]);
        let stem = ips
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_ascii_lowercase();
        if !id.starts_with(&stem) {
            return Err("The IPS does not match exefs/main. Choose the top-level folder of a single unpacked patch.".into());
        }
    } else if main
        .ancestors()
        .nth(3)
        .and_then(Path::file_name)
        .is_some_and(|n| n.eq_ignore_ascii_case("contents"))
    {
        // contents/<title id>/exefs/main normally needs its sibling tree. Never search outside the selection.
        return Err("Missing the system text patch. Choose the top-level folder containing both contents and exefs_patches, or the original .zip.".into());
    }
    fs::create_dir_all(dir.join("exefs")).map_err(|e| e.to_string())?;
    let total = found
        .iter()
        .fold(0u64, |sum, (_, _, size)| sum.saturating_add(*size));
    let mut done = 0;
    for (from, dest, _) in found {
        let mut file =
            File::open(&from).map_err(|e| format!("Cannot read {}: {e}", from.display()))?;
        copy_counting(&mut file, &dir.join(dest), &mut done, total, progress)
            .map_err(|e| format!("Cannot copy {}: {e}", from.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{fs, io::Write};

    #[test]
    fn unpacks_only_the_three_files_and_swaps_them_in() {
        let dir = std::env::temp_dir().join(format!("open catbox langs {}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("release.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
        for name in [
            "atmosphere/contents/x/romfs/patch.rom",
            "atmosphere/contents/x/exefs/main",
            "atmosphere/exefs_patches/x/ABCDEF.ips",
            "atmosphere/exefs_patches/x/../../../evil.ips",
            "../../outside.txt",
            "readme.txt",
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(name.as_bytes()).unwrap();
        }
        zip.finish().unwrap();

        let staging = dir.join("en.new");
        super::unpack(&zip_path, &staging, &|_| {}).unwrap();
        let mut files = walk(&staging);
        files.sort();
        assert_eq!(files, ["exefs/ABCDEF.ips", "exefs/main", "patch.rom"]);
        assert!(!dir.join("outside.txt").exists());

        // the old copy is replaced, and gone once the new one is in
        let target = dir.join("en");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("version.txt"), "old").unwrap();
        super::swap_in(&staging, &target).unwrap();
        assert!(target.join("patch.rom").is_file() && !target.join("version.txt").exists());
        assert!(!dir.join("en.old").exists());
        // a failed swap (nothing to put in) keeps the old copy
        assert!(super::swap_in(&dir.join("missing"), &target).is_err());
        assert!(target.join("patch.rom").is_file());
        // a copy left aside by a failed rollback comes back first
        fs::rename(&target, dir.join("en.old")).unwrap();
        assert!(super::swap_in(&dir.join("missing"), &target).is_err());
        assert!(target.join("patch.rom").is_file());
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The Chinese patch's zip: made on Windows (`\` in its names), with no `atmosphere/` folder above `contents/`
    #[test]
    fn installs_a_local_translation_from_its_zip() {
        let dir =
            std::env::temp_dir().join(format!("open catbox local zip {}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("patch_atmos v1.0.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
        for (name, data) in [
            (r"contents\01006a300ba2c000\exefs\main", &b"NSO0 main"[..]),
            (r"contents\01006a300ba2c000\exefs\main.npdm", b"npdm"),
            (r"contents\01006a300ba2c000\romfs\patch.rom", b"ROM2 patch"),
            (
                r"exefs_patches\umineko\7616F8963DACCD70E20FF3904E13367F96F2D9B3000000000000000000000000.ips",
                b"PATCH",
            ),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();

        let data = dir.join("data");
        let fractions = std::cell::RefCell::new(Vec::new());
        let version =
            super::install_from(&data, "zh", &zip_path, &|f| fractions.borrow_mut().push(f))
                .unwrap();
        assert_eq!(version, "patch_atmos v1.0");
        let lang = data.join("languages").join("zh");
        let mut files = walk(&lang);
        files.sort();
        assert_eq!(
            files,
            [
                "exefs/7616F8963DACCD70E20FF3904E13367F96F2D9B3000000000000000000000000.ips",
                "exefs/main",
                "patch.rom",
                "version.txt"
            ]
        );
        assert_eq!(
            super::installed(&data, "zh").as_deref(),
            Some("patch_atmos v1.0")
        );
        assert_eq!(fractions.borrow().last().copied(), Some(1.0));
        // a downloaded translation is never installed from a file
        assert!(super::install_from(&data, "en", &zip_path, &|_| {}).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn installs_patch_yuzu_from_zip_and_folder() {
        let dir = std::env::temp_dir().join(format!("open catbox yuzu {}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let folder = dir.join("unpacked");
        fs::create_dir_all(&folder).unwrap();
        let zip_path = dir.join("patch_yuzu.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
        let mut main = [0; 0x60];
        main[..4].copy_from_slice(b"NSO0");
        main[0x40..0x48].copy_from_slice(&0x7616F8963DACCD70u64.to_be_bytes());
        for (name, data) in [
            ("UminekoCatboxChinese/romfs/patch.rom", &b"ROM2 patch"[..]),
            ("UminekoCatboxChinese/exefs/main", &main),
            ("UminekoCatboxChinese/exefs/7616F8963DACCD70.ips", b"PATCH"),
            ("UminekoCatboxChinese/exefs/main.npdm", b"ignored"),
        ] {
            let path = folder.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, data).unwrap();
            zip.start_file(
                name.replace('/', "\\"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();

        for source in [zip_path, folder] {
            super::install_from(&dir, "zh", &source, &|_| {}).unwrap();
            let mut files = walk(&dir.join("languages/zh"));
            files.sort();
            assert_eq!(
                files,
                [
                    "exefs/7616F8963DACCD70.ips",
                    "exefs/main",
                    "patch.rom",
                    "version.txt"
                ]
            );
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn atmosphere_needs_the_whole_patch_folder() {
        let dir = std::env::temp_dir().join(format!("open catbox atmos {}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let root = dir.join("patch_atmos");
        let title = root.join("contents/01006a300ba2c000");
        let patches = root.join("exefs_patches/umineko");
        fs::create_dir_all(title.join("romfs")).unwrap();
        fs::create_dir_all(title.join("exefs")).unwrap();
        fs::create_dir_all(&patches).unwrap();
        fs::write(title.join("romfs/patch.rom"), "ROM2 patch").unwrap();
        let mut main = [0; 0x60];
        main[..4].copy_from_slice(b"NSO0");
        main[0x40..0x42].copy_from_slice(&[0xab, 0xcd]);
        fs::write(title.join("exefs/main"), main).unwrap();
        fs::write(patches.join("ABCD.ips"), "PATCH").unwrap();

        let install = |path: &std::path::Path| super::install_from(&dir, "zh", path, &|_| {});
        install(&root).unwrap();
        for inner in [&title, title.parent().unwrap()] {
            assert!(install(inner).unwrap_err().contains("exefs_patches"));
        }
        for extra in ["romfs/patch.rom", "exefs/main", "exefs/1234.ips"] {
            let path = root.join("other").join(extra);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "another patch").unwrap();
            assert!(install(&root).unwrap_err().contains("Multiple"));
            fs::remove_file(path).unwrap();
        }
        fs::rename(patches.join("ABCD.ips"), patches.join("1234.ips")).unwrap();
        assert!(install(&root).unwrap_err().contains("does not match"));
        assert_eq!(
            fs::read(dir.join("languages/zh/exefs/ABCD.ips")).unwrap(),
            b"PATCH"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    /// A pre-patched dump has Chinese system texts in main itself, with no separate IPS.
    #[test]
    fn installs_a_local_translation_from_an_unpacked_folder() {
        let dir =
            std::env::temp_dir().join(format!("open catbox local folder {}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let unpacked = dir.join("Umineko unpacked");
        fs::create_dir_all(unpacked.join("romfs")).unwrap();
        fs::create_dir_all(unpacked.join("exefs")).unwrap();
        fs::write(unpacked.join("romfs").join("data.rom"), "ROM2 base game").unwrap();
        fs::write(unpacked.join("romfs").join("patch.rom"), "ROM2 patch").unwrap();
        fs::write(unpacked.join("exefs").join("main"), "NSO0 main").unwrap();
        fs::write(unpacked.join("exefs").join("sdk"), "NSO0 sdk").unwrap();

        let data = dir.join("data");
        assert_eq!(
            super::install_from(&data, "zh", &unpacked, &|_| {}).unwrap(),
            "Umineko unpacked"
        );
        let mut files = walk(&data.join("languages").join("zh"));
        files.sort();
        assert_eq!(files, ["exefs/main", "patch.rom", "version.txt"]);

        // the folder above it, or a wrong file inside, is refused and the installed copy stays
        assert!(super::install_from(&data, "zh", &unpacked.join("romfs"), &|_| {}).is_err());
        fs::write(unpacked.join("romfs").join("patch.rom"), "not a rom").unwrap();
        assert!(super::install_from(&data, "zh", &unpacked, &|_| {}).is_err());
        assert_eq!(
            super::installed(&data, "zh").as_deref(),
            Some("Umineko unpacked")
        );
        assert!(!data.join("languages").join("zh.new").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    fn walk(dir: &std::path::Path) -> Vec<String> {
        let mut out = Vec::new();
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                out.extend(walk(&path).into_iter().map(|f| format!("{name}/{f}")));
            } else {
                out.push(name);
            }
        }
        out
    }
}
