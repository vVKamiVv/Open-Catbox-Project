//! Mods' script patches (`research/docs/modkit.md`, step 4; the format in
//! `shin_core::format::scenario::script_text`): every layer's `/script.patch`, read once at startup, top first, and
//! applied when the scenario loads. A patch made for another script (another language or version) is skipped, and a
//! set of patches that cannot apply leaves the script as it was; both are logged.

use std::sync::OnceLock;

use shin_core::format::scenario::script_text::{Patch, apply, script_hash};
use tracing::{error, info, warn};

use crate::asset::system::LayeredAssetIo;

static PATCHES: OnceLock<Vec<(String, Patch)>> = OnceLock::new();

pub const PATH: &str = "/script.patch";

pub fn load(io: &LayeredAssetIo) {
    let mut patches = Vec::new();
    for data in io.read_every_layer(PATH) {
        let name = data
            .file_path()
            .and_then(|p| p.parent())
            .and_then(|p| p.file_name())
            .map_or("a mod".to_string(), |n| n.to_string_lossy().into_owned());
        let bytes = data.read_all_sync();
        match std::str::from_utf8(&bytes)
            .map_err(anyhow::Error::from)
            .and_then(Patch::parse)
        {
            Ok(patch) => patches.push((name, patch)),
            Err(e) => warn!("Skipping {name}'s script.patch: {e:#}"),
        }
    }
    let _ = PATCHES.set(patches);
}

/// The script with the mods' patches made for it applied; the script as it is without any
pub fn patched(script: Vec<u8>) -> Vec<u8> {
    let Some(patches) = PATCHES.get().filter(|p| !p.is_empty()) else {
        return script;
    };
    let hash = script_hash(&script);
    let fitting: Vec<(String, Patch)> = patches
        .iter()
        .filter(|(name, patch)| {
            let fits = patch.script() == hash;
            if !fits {
                warn!(
                    "Skipping {name}'s script.patch: it was made for another script ({}; this one is {hash}, \
                     perhaps another language)",
                    patch.script()
                );
            }
            fits
        })
        .cloned()
        .collect();
    if fitting.is_empty() {
        return script;
    }
    match apply(&script, &fitting) {
        Ok(patched) => {
            let names: Vec<&str> = fitting.iter().map(|(n, _)| n.as_str()).collect();
            info!("Applied the script patches of {}", names.join(", "));
            patched
        }
        Err(e) => {
            error!(
                "The mods' script patches could not be applied, so the script is unchanged: {e:#}"
            );
            script
        }
    }
}
