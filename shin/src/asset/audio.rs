use std::sync::Arc;

use anyhow::{Context, Result};
use shin_core::format::{
    audio::{AudioFile, read_audio, read_ogg_opus},
    sysse::{SysSe, read_sys_se},
};

use crate::asset::system::{Asset, AssetDataAccessor, AssetLoadContext};

impl Asset for AudioFile {
    type Args = ();

    async fn load(
        _context: &Arc<AssetLoadContext>,
        _args: (),
        _name: &str,
        data: AssetDataAccessor,
    ) -> Result<Self> {
        read_sound(&data.read_all().await)
    }
}

/// An `.nxa`, or a mod's Ogg Opus file standing in for one (`research/docs/modkit.md`, step 2)
pub fn read_sound(bytes: &[u8]) -> Result<AudioFile> {
    if bytes.starts_with(b"OggS") {
        read_ogg_opus(bytes).context("Reading a mod's Ogg Opus file")
    } else {
        read_audio(bytes).context("Parsing audio file")
    }
}

/// `/sysse.bin`: the engine's built-in system sounds, by name
impl Asset for SysSe {
    type Args = ();

    async fn load(
        _context: &Arc<AssetLoadContext>,
        _args: (),
        _name: &str,
        data: AssetDataAccessor,
    ) -> Result<Self> {
        read_sys_se(&data.read_all().await).context("Parsing sysse.bin")
    }
}
