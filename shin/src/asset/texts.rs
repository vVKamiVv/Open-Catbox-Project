//! Mods' text tables (`research/docs/modkit.md`, step 3; the format in `shin_core::format::text_table`): every
//! layer's `/text.tsv` (each mod's, and a translation's `patch/` folder's), merged once at startup, a higher mod's
//! entry winning. The script's commands, the scenario's tables and the executable's texts read it.

use std::sync::{Arc, OnceLock};

use shin_core::format::text_table::TextTable;
use tracing::{info, warn};

use crate::asset::system::LayeredAssetIo;

static TEXTS: OnceLock<Arc<TextTable>> = OnceLock::new();

pub const PATH: &str = "/text.tsv";

/// Reads and merges the tables; a table that cannot be read is skipped with a warning
pub fn load(io: &LayeredAssetIo) {
    let mut merged = TextTable::default();
    for data in io.read_every_layer(PATH) {
        let bytes = data.read_all_sync();
        match std::str::from_utf8(&bytes)
            .map_err(anyhow::Error::from)
            .and_then(TextTable::parse)
        {
            Ok(table) => merged.add_below(table),
            Err(e) => warn!("Skipping a mod's text.tsv: {e:#}"),
        }
    }
    if !merged.is_empty() {
        info!("Mods' text tables loaded");
    }
    let _ = TEXTS.set(Arc::new(merged));
}

/// The merged table, or `None` when no mod has one
pub fn get() -> Option<Arc<TextTable>> {
    TEXTS.get().filter(|t| !t.is_empty()).cloned()
}
