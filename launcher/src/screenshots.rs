//! The game's screenshots (F12, or the story's touch button), in `screenshots` in the launcher's home, where the
//! launcher tells the game to put them (`--screenshot-dir`): `<date> <time>.png`, with a 480 px wide JPEG of each in
//! `thumbs/` that the game writes beside it for this list.

use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn dir(home: &Path) -> PathBuf {
    home.join("screenshots")
}

/// The screenshots' names (without `.png`), newest first
pub fn list(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut shots: Vec<(std::time::SystemTime, String)> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().into_string().ok()?;
            let stem = name.strip_suffix(".png")?.to_string();
            let modified = entry.metadata().ok()?.modified().ok()?;
            Some((modified, stem))
        })
        .collect();
    shots.sort_by(|a, b| b.cmp(a));
    shots.into_iter().map(|(_, name)| name).collect()
}

/// The PNG of `name`, which must be one [`list`] gives (anything else is refused, so a name cannot reach outside)
pub fn path(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let plain = !name.is_empty() && !name.contains(['/', '\\', ':']) && name != "." && name != "..";
    let path = dir.join(format!("{name}.png"));
    if !plain || !path.is_file() {
        return Err("This screenshot is gone.".into());
    }
    Ok(path)
}

fn thumb(dir: &Path, name: &str) -> PathBuf {
    dir.join("thumbs").join(format!("{name}.jpg"))
}

/// The thumbnail of `name`, or the picture itself when it has none
pub fn read_thumb(dir: &Path, name: &str) -> Result<Vec<u8>, String> {
    let full = path(dir, name)?;
    fs::read(thumb(dir, name))
        .or_else(|_| fs::read(full))
        .map_err(|e| e.to_string())
}

pub fn read(dir: &Path, name: &str) -> Result<Vec<u8>, String> {
    fs::read(path(dir, name)?).map_err(|e| e.to_string())
}

pub fn delete(dir: &Path, name: &str) -> Result<(), String> {
    fs::remove_file(path(dir, name)?).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(thumb(dir, name));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_newest_first_and_refuses_other_names() {
        let dir = std::env::temp_dir().join(format!("catbox-shots-{}", std::process::id()));
        fs::create_dir_all(dir.join("thumbs")).unwrap();
        fs::write(dir.join("a.png"), b"a").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(dir.join("b.png"), b"b").unwrap();
        fs::write(dir.join("thumbs").join("b.jpg"), b"small").unwrap();
        fs::write(dir.join("notes.txt"), b"x").unwrap();

        assert_eq!(list(&dir), ["b", "a"]);
        assert_eq!(read_thumb(&dir, "b").unwrap(), b"small");
        assert_eq!(read_thumb(&dir, "a").unwrap(), b"a");
        for bad in ["../a", "thumbs/b", "notes", "", ".."] {
            assert!(read(&dir, bad).is_err(), "{bad}");
        }
        delete(&dir, "b").unwrap();
        assert!(!dir.join("thumbs").join("b.jpg").exists());
        assert_eq!(list(&dir), ["a"]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
