//! Mods' text tables (`research/docs/modkit.md`, step 3; the format in `shin_core::format::text_table`): every
//! layer's `/text.tsv` (each mod's, and a translation's `patch/` folder's), merged at each game start, a higher mod's
//! entry winning. The scenario (its tables, and through it the script's commands) and the executable's texts read
//! it.

use std::sync::{Arc, RwLock};

use shin_core::format::text_table::TextTable;
use tracing::{info, warn};

use crate::asset::system::LayeredAssetIo;

/// Replaced at each game start: on iOS the launcher can start the game again, with another language or mods
static TEXTS: RwLock<Option<Arc<TextTable>>> = RwLock::new(None);

pub const PATH: &str = "/text.tsv";

/// Reads and merges the tables; a table that cannot be read is skipped with a warning
pub fn load(io: &LayeredAssetIo) {
    let mut merged = TextTable::default();
    for data in io.read_every_layer(PATH) {
        match TextTable::parse_bytes(&data.read_all_sync()) {
            Ok(table) => merged.add_below(table),
            Err(e) => warn!("Skipping a mod's text.tsv: {e:#}"),
        }
    }
    if !merged.is_empty() {
        info!("Mods' text tables loaded");
    }
    *TEXTS.write().unwrap() = Some(Arc::new(merged));
}

/// The merged table, or `None` when no mod has one
pub fn get() -> Option<Arc<TextTable>> {
    TEXTS.read().unwrap().clone().filter(|t| !t.is_empty())
}
