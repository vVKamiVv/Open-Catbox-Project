use std::path::{Path, PathBuf};

use anyhow::bail;
use tracing::{debug, info, instrument, trace, warn};

use crate::asset::system::LayeredAssetIo;

#[instrument]
fn try_assets_directory(
    path: &Path,
    patch_base: Option<&Path>,
) -> anyhow::Result<Option<LayeredAssetIo>> {
    debug!("Trying assets directory {:?}...", path);
    if !path.is_dir() {
        debug!("Cannot use {:?} as assets directory, not a directory", path);
        return Ok(None);
    }
    let mut result = LayeredAssetIo::new();
    // a language's patch lives in its own folder (`--patch-dir`); without one, next to the data
    let patch_base = patch_base.unwrap_or(path);
    // try to use "data" directory first and them data.rom file
    if let Ok(patch_dir) = patch_base.join("patch").canonicalize() {
        trace!("Trying patch directory {:?}...", patch_dir);
        match result.try_with_dir(&patch_dir) {
            Ok(_) => trace!("Using patch directory {:?}", patch_dir),
            Err(err) => trace!("Cannot use {:?} as assets directory: {}", path, err),
        }
    }
    if let Ok(patch_rom) = patch_base.join("patch.rom").canonicalize() {
        trace!("Trying patch ROM {:?}...", patch_rom);
        match result.try_with_rom(&patch_rom) {
            Ok(_) => trace!("Using patch ROM {:?}", patch_rom),
            Err(err) => trace!("Cannot use {:?} as assets directory: {}", path, err),
        }
    }
    if let Ok(data_dir) = path.join("data").canonicalize() {
        trace!("Trying data directory {:?}...", data_dir);
        match result.try_with_dir(&data_dir) {
            Ok(_) => trace!("Using data directory {:?}", data_dir),
            Err(err) => trace!("Cannot use {:?} as assets directory: {}", path, err),
        }
    }
    if let Ok(data_rom) = path.join("data.rom").canonicalize() {
        trace!("Trying data ROM {:?}...", data_rom);
        match result.try_with_rom(&data_rom) {
            Ok(_) => trace!("Using data ROM {:?}", data_rom),
            Err(err) => trace!("Cannot use {:?} as assets directory: {}", path, err),
        }
    }

    if result.is_empty() {
        trace!("Cannot use {:?} as assets directory, no data found", path);
        Ok(None)
    } else {
        Ok(Some(result))
    }
}

/// Implements the logic for locating game assets.
///
/// The asset directory is expected to contain a "data" directory or a "data.rom" file.
///
/// It can also contain both, in which case the assets are searched in the "data" directory first, then in the "data.rom" file. This can be useful for translation mods.
///
/// The candidate asset directories are (in order)
/// 1. The directory specified on the command line with the `--assets-dir` option
/// 2. The directory specified in the `SHIN_ASSETS` environment variable
/// 3. The directory "assets" next to the executable
/// 4. The directory "assets" in the current working directory
/// 5. The user's shared data directory (see [`dirs_next::data_dir`], `/home/alice/.local/share/shin/assets` / `C:\Users\Alice\AppData\Roaming\shin\assets` / `/Users/Alice/Library/Application Support/shin/assets`).
///
/// The used asset directory is the first one having a "data" directory or a "data.rom" file; it is returned too.
///
/// The "patch" directory and "patch.rom" are looked for in `patch_dir` (`--patch-dir`) when given, else in the asset
/// directory. A `patch_dir` without them (the untranslated Japanese) leaves the data alone.
///
/// `mods` (`--mod`, port-only) are folders laid out like the game's data, layered above everything, the first above
/// the rest (`research/docs/modkit.md`).
#[allow(clippy::match_result_ok)]
pub fn locate_assets(
    cli_assets: Option<&Path>,
    patch_dir: Option<&Path>,
    mods: &[PathBuf],
) -> anyhow::Result<(LayeredAssetIo, PathBuf)> {
    // First, try the assets directory specified on the command line
    // Then, try the assets directory specified in the environment
    // Then, try the assets directory next to the executable
    // Then, try the assets directory in the current working directory
    // Then, try the user's shared data directory

    let mut try_list = Vec::new();

    if let Some(cli_assets) = cli_assets {
        try_list.push(cli_assets.to_path_buf());
    }

    if let Some(env_assets) = std::env::var_os("SHIN_ASSETS") {
        try_list.push(PathBuf::from(env_assets));
    }

    // a missing executable path or working directory only rules those candidates out
    if let Some(exe_assets) = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("assets")))
    {
        try_list.push(exe_assets);
    }

    if let Some(cwd_assets) = std::env::current_dir()
        .ok()
        .and_then(|cwd| cwd.join("assets").canonicalize().ok())
    {
        try_list.push(cwd_assets);
    }

    // |Platform | Value                                    | Example                                  |
    // | ------- | ---------------------------------------- | ---------------------------------------- |
    // | Linux   | `$XDG_DATA_HOME` or `$HOME`/.local/share | /home/alice/.local/share                 |
    // | macOS   | `$HOME`/Library/Application Support      | /Users/Alice/Library/Application Support |
    // | Windows | `{FOLDERID_RoamingAppData}`              | C:\Users\Alice\AppData\Roaming           |
    if let Some(shared_assets) = dirs_next::data_dir().map(|p| p.join("shin").join("assets")) {
        try_list.push(shared_assets);
    }

    for path in try_list.iter() {
        if let Some(mut result) = try_assets_directory(path, patch_dir)? {
            // the last given goes on first, so the first given ends up on top
            for dir in mods.iter().rev() {
                match result.try_with_dir_on_top(dir) {
                    Ok(()) => info!("Using the mod {:?}", dir),
                    Err(err) => warn!("Cannot use the mod {:?}: {}", dir, err),
                }
            }
            return Ok((result, path.clone()));
        }
    }

    bail!("Failed to locate assets directory, tried: {:#?}", try_list);
}
