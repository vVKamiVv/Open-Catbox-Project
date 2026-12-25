//! Mods (step 1 of `research/docs/modkit.md`): folders in `<data>\mods\`, each laid out like the game's data, with an
//! optional `mod.json` (`name`, `author`, `version`, `description`). The launcher keeps their order and which are on
//! in launcher.json (`mods`), and passes the ones on to the game as `--mod`, top first: where two replace the same
//! file, the higher one wins. Mods are added from a folder or a `.zip` the player picks; there is no download list.

use std::{
    collections::HashSet,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use shin_core::format::scenario::script_text::{Patch, script_hash};

use crate::saves::valid_name;

/// One mod's place in the list, as launcher.json keeps it
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub on: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Meta {
    name: Option<String>,
    author: Option<String>,
    version: Option<String>,
    description: Option<String>,
}

/// An installed mod, for the Mods tab
#[derive(Serialize)]
pub struct Mod {
    /// The folder's name
    pub id: String,
    pub on: bool,
    pub name: String,
    pub author: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
    pub files: usize,
    /// Mods turned on above this one that replace some of the same files (theirs win)
    pub covered_by: Vec<String>,
    /// Why `mod.json` could not be read
    pub problem: Option<String>,
    /// With a `script.patch`: the installed languages its patch was made for (empty: none of them)
    pub story: Option<Vec<String>>,
}

pub fn folder(data: &Path) -> PathBuf {
    data.join("mods")
}

/// The installed mods in the saved order; folders not in it yet come last, turned on
pub fn order(data: &Path, saved: &[Entry]) -> Vec<Entry> {
    let mut installed: Vec<String> = fs::read_dir(folder(data))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|id| !id.ends_with(".part"))
        .collect();
    installed.sort_by_key(|id| id.to_lowercase());
    let mut list: Vec<Entry> = saved
        .iter()
        .filter(|e| installed.contains(&e.id))
        .cloned()
        .collect();
    for id in installed {
        if !list.iter().any(|e| e.id == id) {
            list.push(Entry { id, on: true });
        }
    }
    list
}

/// The folders of the mods turned on, top first, for the game's `--mod`
pub fn enabled(data: &Path, saved: &[Entry]) -> Vec<PathBuf> {
    order(data, saved)
        .into_iter()
        .filter(|e| e.on)
        .map(|e| folder(data).join(e.id))
        .collect()
}

/// Whether a mod changes the story, and for which of `scripts` (language and its script's hash) its patch is
fn story(dir: &Path, scripts: &[(String, String)]) -> (Option<Vec<String>>, Option<String>) {
    let Ok(text) = fs::read_to_string(dir.join(STORY_PATCH)) else {
        return (None, None);
    };
    match Patch::parse(&text) {
        Ok(patch) => (
            Some(
                scripts
                    .iter()
                    .filter(|(_, hash)| hash == patch.script())
                    .map(|(lang, _)| lang.clone())
                    .collect(),
            ),
            None,
        ),
        Err(e) => (Some(Vec::new()), Some(format!("script.patch: {e:#}"))),
    }
}

/// A mod's story patch (`research/docs/modkit.md`, step 4)
pub const STORY_PATCH: &str = "script.patch";

/// Whether any installed mod has a story patch
pub fn any_story(data: &Path, saved: &[Entry]) -> bool {
    order(data, saved)
        .iter()
        .any(|e| folder(data).join(&e.id).join(STORY_PATCH).is_file())
}

/// The story mods turned on whose patch was made for `script` (the played language's script hash, worked out only
/// when a story mod is on; any, when it is unknown), top first, each with a fingerprint of its patch: what a save was
/// played with. The game skips the others.
pub fn story_mods(
    data: &Path,
    saved: &[Entry],
    script: impl FnOnce() -> Option<String>,
) -> String {
    let mut script = Some(script);
    let mut hash: Option<Option<String>> = None;
    enabled(data, saved)
        .iter()
        .filter_map(|dir| {
            let bytes = fs::read(dir.join(STORY_PATCH)).ok()?;
            let hash = hash.get_or_insert_with(|| script.take().and_then(|f| f()));
            if let Some(script) = hash.as_deref() {
                let patch = Patch::parse_bytes(&bytes).ok()?;
                if patch.script() != script {
                    return None;
                }
            }
            let name = dir.file_name()?.to_string_lossy().into_owned();
            Some(format!("{name}:{}", script_hash(&bytes)))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The story mods a save was last played with (beside it), compared with `now`: a warning when they differ and the
/// save already holds a game
pub fn story_warning(savedata: &Path, now: &str) -> Option<String> {
    if !savedata.is_file() {
        return None;
    }
    let last = fs::read_to_string(story_record(savedata)).unwrap_or_default();
    (last.trim() != now.trim()).then(|| {
        "This save was last played with other story mods, so its bookmarks may open in the wrong place. \
         Play anyway? A new save avoids this."
            .to_string()
    })
}

/// Where a save's story mods are remembered
pub fn story_record(savedata: &Path) -> PathBuf {
    savedata.with_file_name("story-mods.txt")
}

pub fn list(data: &Path, saved: &[Entry], scripts: &[(String, String)]) -> Vec<Mod> {
    let mut above: Vec<(String, HashSet<String>)> = Vec::new();
    let mut mods = Vec::new();
    for entry in order(data, saved) {
        let dir = folder(data).join(&entry.id);
        let (meta, problem) = match fs::read_to_string(dir.join("mod.json")) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (Meta::default(), None),
            Err(e) => (Meta::default(), Some(e.to_string())),
            // (a byte-order mark, as some Windows editors write, is skipped)
            Ok(text) => match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
                Ok(meta) => (meta, None),
                Err(e) => (Meta::default(), Some(format!("mod.json: {e}"))),
            },
        };
        let files = files(&dir);
        let (story, story_problem) = story(&dir, scripts);
        let problem = problem.or(story_problem);
        let covered_by = if entry.on {
            above
                .iter()
                .filter(|(_, theirs)| !theirs.is_disjoint(&files))
                .map(|(name, _)| name.clone())
                .collect()
        } else {
            Vec::new()
        };
        let name = meta.name.clone().unwrap_or_else(|| entry.id.clone());
        mods.push(Mod {
            id: entry.id,
            on: entry.on,
            name: name.clone(),
            author: meta.author,
            version: meta.version,
            description: meta.description,
            files: files.len(),
            covered_by,
            problem,
            story,
        });
        if entry.on {
            above.push((name, files));
        }
    }
    mods
}

/// The game files a mod replaces: its files' paths, lower-cased as the game looks them up, without `mod.json`
fn files(dir: &Path) -> HashSet<String> {
    let mut found = HashSet::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in fs::read_dir(&d).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Ok(rel) = path.strip_prefix(dir) {
                let rel = rel.to_string_lossy().replace('\\', "/").to_lowercase();
                if rel != "mod.json" && rel != "text.tsv" && rel != STORY_PATCH {
                    found.insert(rel);
                }
            }
        }
    }
    found
}

/// Copies a mod from a folder or a `.zip` into the mods folder; returns its id (the folder's or the archive's name)
pub fn add(data: &Path, from: &Path) -> Result<String, String> {
    let zip = from.is_file();
    let stem = if zip {
        from.file_stem()
    } else {
        from.file_name()
    };
    let id = valid_name(&stem.unwrap_or_default().to_string_lossy())?.to_string();
    let mods = folder(data);
    if from.starts_with(&mods) {
        return Err("This mod is already in the mods folder.".into());
    }
    // (a folder holding the mods folder, such as the game data, would be copied into itself without end)
    if mods.starts_with(from) {
        return Err("Choose the mod's own folder.".into());
    }
    let dest = mods.join(&id);
    if dest.exists() {
        return Err(format!(
            "A mod named \"{id}\" is already installed. Remove it first."
        ));
    }
    let staging = mods.join(format!("{id}.part"));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let copied = if zip {
        unzip(from, &staging)
    } else {
        copy_tree(from, &staging)
    };
    let result = copied.and_then(|count| {
        if count == 0 {
            return Err("This mod has no files.".into());
        }
        fs::rename(&staging, &dest).map_err(|e| e.to_string())
    });
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result.map(|_| id)
}

fn copy_tree(from: &Path, to: &Path) -> Result<usize, String> {
    let mut count = 0;
    for entry in fs::read_dir(from).map_err(|e| e.to_string())?.flatten() {
        let (path, dest) = (entry.path(), to.join(entry.file_name()));
        // a link is not followed: a mod folder's link to elsewhere would copy what is outside it
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
            count += copy_tree(&path, &dest)?;
        } else {
            fs::copy(&path, &dest).map_err(|e| format!("Cannot copy {}: {e}", path.display()))?;
            count += 1;
        }
    }
    Ok(count)
}

/// Only plain folder and file names: no drive, root or `..`
fn stays_inside(path: &Path) -> bool {
    path.components()
        .all(|c| matches!(c, std::path::Component::Normal(_)))
}

/// Unpacks an archive, dropping a single folder that holds everything (as zipping a mod's folder makes). Entry names
/// are untrusted: names that would leave the folder are refused.
fn unzip(zip: &Path, to: &Path) -> Result<usize, String> {
    let mut archive = zip::ZipArchive::new(crate::open_picked(zip).map_err(|e| e.to_string())?)
        .map_err(|e| format!("Not a valid zip: {e}"))?;
    let mut names = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        // zips made on Windows (PowerShell's Compress-Archive) may separate folders with `\`, which elsewhere is
        // a character of the name; checked again once it separates folders
        let raw = entry.name().map_err(|e| e.to_string())?;
        let name = PathBuf::from(raw.replace('\\', "/"));
        if entry.enclosed_name().is_none() || !stays_inside(&name) {
            return Err(format!("The archive has an unsafe path: {raw}"));
        }
        names.push((i, name));
    }
    let top = names
        .first()
        .and_then(|(_, n)| n.components().next())
        .map(|c| PathBuf::from(c.as_os_str()));
    let strip = top.filter(|top| {
        names
            .iter()
            .all(|(_, n)| n.components().count() > 1 && n.starts_with(top))
    });
    for (i, name) in &names {
        let rel = match &strip {
            Some(top) => name.strip_prefix(top).unwrap(),
            None => name.as_path(),
        };
        // without its top folder, `mod/C:/x` starts with a drive, which `join` would follow out of `to`
        if !stays_inside(rel) {
            return Err(format!(
                "The archive has an unsafe path: {}",
                name.display()
            ));
        }
        let dest = to.join(rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut entry = archive.by_index(*i).map_err(|e| e.to_string())?;
        let mut out = File::create(&dest).map_err(|e| e.to_string())?;
        io::copy(&mut entry, &mut out)
            .map_err(|e| format!("Cannot unpack {}: {e}", rel.display()))?;
    }
    Ok(names.len())
}

pub fn remove(data: &Path, id: &str) -> Result<(), String> {
    let id = valid_name(id)?;
    let dir = folder(data).join(id);
    if !dir.is_dir() {
        return Err("This mod is not installed.".into());
    }
    fs::remove_dir_all(&dir).map_err(|e| format!("Cannot delete the mod: {e}"))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("oc-mods-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn adds_folders_and_zips_keeps_order_and_finds_overlaps() {
        let root = temp("add");
        let data = root.join("data");
        // a folder mod with mod.json
        let a = root.join("Red menus");
        write(
            &a.join("mod.json"),
            r#"{ "name": "Red menus", "author": "Someone", "version": "1.0" }"#,
        );
        write(&a.join("picture/title.pic"), "a");
        assert_eq!(add(&data, &a).unwrap(), "Red menus");
        assert!(add(&data, &a).is_err(), "the same name twice");
        assert!(add(&data, &root).is_err(), "a folder holding the mods folder");

        // a zip of a folder: the folder is dropped; it replaces the same picture
        let zip_path = root.join("Blue.zip");
        let mut zip = zip::ZipWriter::new(File::create(&zip_path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("Blue/picture/title.pic", opts).unwrap();
        zip.write_all(b"b").unwrap();
        zip.start_file("Blue/bgm/umib_001.nxa", opts).unwrap();
        zip.write_all(b"b").unwrap();
        zip.finish().unwrap();
        assert_eq!(add(&data, &zip_path).unwrap(), "Blue");
        assert_eq!(
            fs::read_to_string(folder(&data).join("Blue/picture/title.pic")).unwrap(),
            "b"
        );

        // saved order: Blue above Red menus
        let saved = vec![
            Entry {
                id: "Blue".into(),
                on: true,
            },
            Entry {
                id: "Red menus".into(),
                on: true,
            },
        ];
        let mods = list(&data, &saved, &[]);
        assert_eq!(mods[0].id, "Blue");
        assert_eq!(mods[0].files, 2);
        assert_eq!(mods[1].author.as_deref(), Some("Someone"));
        assert_eq!(mods[1].files, 1, "mod.json is not a game file");
        assert_eq!(mods[1].covered_by, ["Blue"]);
        assert_eq!(
            enabled(&data, &saved),
            [folder(&data).join("Blue"), folder(&data).join("Red menus")]
        );

        // turned off: not passed to the game, and no longer covering the other
        let saved = vec![
            Entry {
                id: "Blue".into(),
                on: false,
            },
            Entry {
                id: "Red menus".into(),
                on: true,
            },
        ];
        assert_eq!(enabled(&data, &saved), [folder(&data).join("Red menus")]);
        assert!(list(&data, &saved, &[])[1].covered_by.is_empty());

        remove(&data, "Blue").unwrap();
        assert_eq!(
            order(&data, &saved),
            [Entry {
                id: "Red menus".into(),
                on: true
            }]
        );
        assert!(remove(&data, "../data").is_err());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn story_patches_name_their_language_and_saves_remember_them() {
        let root = temp("story");
        let data = root.join("data");
        let dir = folder(&data).join("Story");
        write(&dir.join(STORY_PATCH), "@script 00000000000000aa
@insert 00000010
");
        let saved = vec![Entry { id: "Story".into(), on: true }];
        let scripts = [
            ("en".to_string(), "00000000000000aa".to_string()),
            ("ja".to_string(), "bb".to_string()),
        ];
        let mods = list(&data, &saved, &scripts);
        assert_eq!(mods[0].story.as_deref(), Some(&["en".to_string()][..]));
        assert_eq!(mods[0].files, 0, "the patch is not a game file");

        // a save that exists and was played without it warns; once recorded, it does not
        let save = root.join("saves").join("SAVEDATA");
        let now = story_mods(&data, &saved, || None);
        assert!(now.starts_with("Story:"));
        assert!(story_warning(&save, &now).is_none(), "no save yet");
        write(&save, "x");
        assert!(story_warning(&save, &now).is_some());
        fs::write(story_record(&save), &now).unwrap();
        assert!(story_warning(&save, &now).is_none());
        // turned off: the save was played with it, so it warns again
        let off = vec![Entry { id: "Story".into(), on: false }];
        assert!(story_warning(&save, &story_mods(&data, &off, || None)).is_some());
        // a patch for another language's script is not played with
        assert_eq!(story_mods(&data, &saved, || Some("bb".into())), "");
        assert_eq!(story_mods(&data, &saved, || Some("00000000000000aa".into())), now);
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn refuses_archives_that_leave_the_folder() {
        let root = temp("slip");
        let zip_path = root.join("bad.zip");
        let mut zip = zip::ZipWriter::new(File::create(&zip_path).unwrap());
        zip.start_file("../outside.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"x").unwrap();
        zip.finish().unwrap();
        assert!(add(&root.join("data"), &zip_path).is_err());
        assert!(!root.join("data/outside.txt").exists());
        assert!(!folder(&root.join("data")).join("bad").exists());

        // `\` separates folders too (zips made on Windows), and cannot sneak a `..` past the check
        let zip_path = root.join("worse.zip");
        let mut zip = zip::ZipWriter::new(File::create(&zip_path).unwrap());
        zip.start_file("..\\outside.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"x").unwrap();
        zip.finish().unwrap();
        assert!(add(&root.join("data"), &zip_path).is_err());
        assert!(!root.join("data/outside.txt").exists());

        // Dropping the shared top folder cannot leave a path to a drive (elsewhere than on Windows, `C:` is a plain name)
        let outside = root.join("outside.txt");
        let zip_path = root.join("drive.zip");
        let mut zip = zip::ZipWriter::new(File::create(&zip_path).unwrap());
        zip.start_file(
            format!("mod/{}", outside.display()),
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(b"x").unwrap();
        zip.finish().unwrap();
        let added = add(&root.join("data"), &zip_path);
        assert!(!outside.exists());
        assert!(added.is_err() || cfg!(not(windows)));
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn reads_backslash_paths_as_folders() {
        let root = temp("backslash");
        let zip_path = root.join("winmod.zip");
        let mut zip = zip::ZipWriter::new(File::create(&zip_path).unwrap());
        zip.start_file("mod.json", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"{}").unwrap();
        zip.start_file("title\\logo.png", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"png").unwrap();
        zip.finish().unwrap();
        let id = add(&root.join("data"), &zip_path).unwrap();
        assert_eq!(id, "winmod");
        assert!(folder(&root.join("data")).join("winmod/title/logo.png").is_file());
        fs::remove_dir_all(&root).ok();
    }
}
