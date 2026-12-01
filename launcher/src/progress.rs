//! A save's progress, for the Saves tab: how much of each of the scenario select's 48 pieces has been read, which are
//! finished, and how full the Picture, Music and Movie Boxes are.
//!
//! The pieces are cut from the language's script. Its first jump on the scenario id (`jt $v0`, right after the entry
//! point) lists where each piece starts, in the scenario select's order; a line belongs to the piece starting nearest
//! before it. The save's read set is indexed by a line's message id - 1, as the game marks it (MSGSET). A piece's
//! state is its persist slot (scenario + 1), as the scenario select reads it: 0 locked, 1 new, 2 available, 3 or more
//! finished.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::SystemTime,
};

use serde::Serialize;
use shin_core::{
    format::{
        save::{index_set::IndexSet, SaveData},
        scenario::{instructions::Instruction, Scenario},
    },
    vm::command::CompiletimeCommand,
};

/// The scenario select's pieces: Main 0-7, Tea Party 8-15, ???? 16-23, Tsubasa 24-43, Hane 44-45, Saku 46-47
pub const PIECES: usize = 48;
/// The Movie Box shows the first ten movies (`shin/src/movie_box.rs`)
const MOVIE_BOX: usize = 10;

#[derive(Serialize)]
pub struct Piece {
    /// 0 locked, 1 new, 2 available, 3 or more finished
    pub state: i32,
    pub lines: usize,
    pub read: usize,
}

#[derive(Serialize)]
pub struct Count {
    pub got: usize,
    pub of: usize,
}

#[derive(Serialize)]
pub struct Progress {
    /// In the scenario select's order
    pub pieces: Vec<Piece>,
    pub pictures: Count,
    pub music: Count,
    pub movies: Count,
}

/// What the script says, which does not change while the language stays the same
struct Script {
    /// Each piece's message ids
    lines: Vec<Vec<u32>>,
    /// The Picture Box's pictures, the Music Box's tracks and the Movie Box's movies, by the ids the save unlocks
    pictures: Vec<usize>,
    music: Vec<usize>,
    movies: Vec<usize>,
}

/// The last script parsed, by where it came from: walking it takes a moment, and a language can be updated in place
static CACHE: Mutex<Option<(Files, Arc<Script>)>> = Mutex::new(None);
/// Each file the script is read from, with when it was last changed
type Files = Vec<(PathBuf, Option<SystemTime>)>;

fn script(data: &Path, lang: &str) -> Result<Arc<Script>, String> {
    // the files `music::script` reads, as they are now
    let key: Files = [
        data.join("languages").join(lang).join("patch.rom"),
        data.join("data.rom"),
    ]
    .into_iter()
    .map(|path| {
        let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        (path, modified)
    })
    .collect();
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, script)) = cache.as_ref().filter(|(cached, _)| *cached == key) {
        return Ok(script.clone());
    }
    let bytes = crate::music::script(data, lang).ok_or("The game data is not set up.")?;
    let script = Arc::new(parse(bytes)?);
    *cache = Some((key, script.clone()));
    Ok(script)
}

fn parse(bytes: Vec<u8>) -> Result<Script, String> {
    let unreadable = |e: &dyn std::fmt::Display| format!("Cannot read the script: {e}");
    let scenario = Scenario::new(bytes.into()).map_err(|e| unreadable(&e))?;
    // the file is padded with zeros to 16 bytes
    let raw = scenario.raw();
    let end = raw.len() - raw.iter().rev().take_while(|&&b| b == 0).count();

    let mut reader = scenario.instruction_reader(scenario.entrypoint_address());
    let mut starts = None;
    let mut found = Vec::new();
    while (reader.position().0 as usize) < end {
        let at = reader.position().0;
        match reader.read().map_err(|e| unreadable(&e))? {
            Instruction::jt { table, .. } if starts.is_none() && table.0.len() == PIECES => {
                starts = Some(table.0.iter().map(|address| address.0).collect::<Vec<_>>());
            }
            Instruction::Command(CompiletimeCommand::MSGSET(line)) => {
                found.push((at, line.msg_id.0))
            }
            _ => {}
        }
    }
    let starts = starts.ok_or("The script has no scenario select.")?;

    // the pieces by where they start, to find the one before each line
    let mut order: Vec<usize> = (0..PIECES).collect();
    order.sort_by_key(|&piece| starts[piece]);
    let mut lines = vec![Vec::new(); PIECES];
    for (at, id) in found {
        let before = order.partition_point(|&piece| starts[piece] <= at);
        // lines before the first piece are shared code, part of no piece
        if let Some(i) = before.checked_sub(1) {
            lines[order[i]].push(id);
        }
    }
    for ids in &mut lines {
        ids.sort_unstable();
        ids.dedup();
    }

    let tables = scenario.info_tables();
    Ok(Script {
        lines,
        pictures: tables
            .picture_box_info
            .iter()
            .flat_map(|entry| entry.picture_ids.0.iter().map(|id| id.into_i32() as usize))
            .collect(),
        music: tables
            .music_box_info
            .iter()
            .map(|entry| entry.bgm_id.into_i32() as usize)
            .collect(),
        movies: (0..tables.movie_info.len().min(MOVIE_BOX)).collect(),
    })
}

fn count(ids: &[usize], unlocked: &IndexSet) -> Count {
    Count {
        got: ids.iter().filter(|&&id| unlocked.contains(id)).count(),
        of: ids.len(),
    }
}

/// The progress of the save at `savedata` in `lang`; `None` when there is no save yet
pub fn progress(savedata: &Path, data: &Path, lang: &str) -> Result<Option<Progress>, String> {
    let Ok(bytes) = std::fs::read(savedata) else {
        return Ok(None);
    };
    let save = SaveData::decode(&bytes).map_err(|_| "This save cannot be read.")?;
    let script = script(data, lang)?;
    let vectors = &save.save_vectors;

    let pieces = script
        .lines
        .iter()
        .enumerate()
        .map(|(piece, ids)| {
            let mut state = save.persist_data.get(piece + 1);
            // Episode 1 can always be started, as on the scenario select
            if piece == 0 {
                state = state.max(2);
            }
            Piece {
                state,
                lines: ids.len(),
                // message id 0 has no place in the read set; the game counts it as read
                read: ids
                    .iter()
                    .filter(|&&id| id == 0 || vectors.seen_messages.contains(id as usize - 1))
                    .count(),
            }
        })
        .collect();
    Ok(Some(Progress {
        pieces,
        pictures: count(&script.pictures, &vectors.unlocked_cgs),
        music: count(&script.music, &vectors.unlocked_bgms),
        movies: count(&script.movies, &vectors.unlocked_movies),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the game data set up by the launcher on this computer (`OPEN_CATBOX_DATA`, a language in `OPEN_CATBOX_LANG`)
    #[test]
    #[ignore]
    fn real_script_has_every_piece() {
        let data = PathBuf::from(std::env::var("OPEN_CATBOX_DATA").unwrap());
        let lang = std::env::var("OPEN_CATBOX_LANG").unwrap_or("en".into());
        let script = script(&data, &lang).unwrap();
        assert!(script.lines.iter().all(|ids| !ids.is_empty()));
        // Episode 1 is the longest of the first pieces, the Tea Parties far shorter
        assert!(script.lines[0].len() > 5000 && script.lines[8].len() < 1000);
        assert!(
            !script.pictures.is_empty()
                && !script.music.is_empty()
                && script.movies.len() == MOVIE_BOX
        );
    }
}
