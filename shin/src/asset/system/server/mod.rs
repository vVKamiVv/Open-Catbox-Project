mod accessor;
mod context;

use std::{
    fmt::Debug,
    fs::File,
    future::Future,
    hash::Hash,
    ops::{Deref, DerefMut},
    path::{Path, PathBuf},
    sync::{Arc, RwLock, Weak},
};

use anyhow::{Context, Result, anyhow, bail};
use derive_more::From;
use indexmap::IndexMap;
use shin_core::{
    format::rom::{RomFileReader, RomReader},
    primitives::stateless_reader::StatelessFile,
};
use tracing::debug;

pub use self::{
    accessor::{AssetDataAccessor, AssetDataCursor},
    context::AssetLoadContext,
};

pub trait Asset: Send + Sync + Sized + 'static {
    type Args: Clone + Hash + Eq + Debug + Send + Sync + 'static;

    /// Load an asset from the provided data accessor.
    ///
    /// The future returned by this function will be spawned on the IO task pool.
    /// Blocking is to be avoided, as it will starve the IO task pool.
    /// CPU-intensive work should be offloaded to the compute task pool.
    fn load(
        context: &Arc<AssetLoadContext>,
        args: Self::Args,
        name: &str,
        data: AssetDataAccessor,
    ) -> impl Future<Output = Result<Self>> + Send;
}

struct AssetMap<T: Asset>(IndexMap<(String, T::Args), Weak<T>>);

impl<T: Asset> Deref for AssetMap<T> {
    type Target = IndexMap<(String, T::Args), Weak<T>>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl<T: Asset> DerefMut for AssetMap<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

pub struct AssetServer {
    io: AssetIo,
    context: Arc<AssetLoadContext>,
    loaded_assets: RwLock<anymap3::Map<dyn core::any::Any + Send + Sync>>,
}

impl AssetServer {
    pub fn new(io: AssetIo, context: AssetLoadContext) -> Self {
        Self {
            io,
            context: Arc::new(context),
            loaded_assets: RwLock::new(anymap3::Map::new()),
        }
    }

    pub async fn load<T: Asset, P: AsRef<str>>(&self, path: P) -> Result<Arc<T>>
    where
        T::Args: Default,
    {
        self.load_with_args(path, T::Args::default()).await
    }

    pub async fn load_with_args<T: Asset, P: AsRef<str>>(
        &self,
        path: P,
        args: T::Args,
    ) -> Result<Arc<T>> {
        let path = &resolve_parent_dirs(path.as_ref());

        let asset_map_key = (path.to_string(), args.clone());

        if let Some(loaded) = self.loaded_assets.read().unwrap().get::<AssetMap<T>>() {
            if let Some(asset) = loaded.get(&asset_map_key) {
                if let Some(asset) = asset.upgrade() {
                    debug!("Loaded asset from cache: {}", path);
                    return Ok(asset);
                }
            }
        }

        debug!("Loading asset: {}", path);

        // could not find the asset in the cache, load it
        let data = self
            .io
            .read_file(path)
            .with_context(|| format!("Reading asset {:?}", path))?;

        let context = self.context.clone();

        // just await the task
        let asset = T::load(&context, args, path, data)
            .await
            .with_context(|| format!("Loading asset {:?}", path))?;
        let asset = Arc::new(asset);

        self.loaded_assets
            .write()
            .unwrap()
            .entry::<AssetMap<T>>()
            .or_insert_with(|| AssetMap(IndexMap::default()))
            .insert(asset_map_key, Arc::downgrade(&asset));

        Ok(asset)
    }

    /// Load an asset synchronously. This is useful for assets not requiring much CPU time to load.
    /// Though it might cause lockups if the loading is not blazing fast (tm).
    ///
    /// Ideally I want to get rid of all uses of this function
    pub fn load_sync<T: Asset>(&self, path: impl AsRef<str>) -> Result<Arc<T>>
    where
        T::Args: Default,
    {
        shin_tasks::block_on(self.load(path))
    }

    /// The asset's file as stored, without loading it (the galleries' export reads it on a background thread)
    pub fn open(&self, path: impl AsRef<str>) -> Result<AssetDataAccessor> {
        let path = resolve_parent_dirs(path.as_ref());
        self.io
            .read_file(&path)
            .with_context(|| format!("Reading asset {path:?}"))
    }
}

#[derive(Debug, From)]
pub enum AssetIo {
    Dir(DirAssetIo),
    RomFile(RomAssetIo),
    Layered(LayeredAssetIo),
}

impl AssetIo {
    pub fn new_dir(dir_path: impl AsRef<Path>) -> Result<Self> {
        let dir_path = dir_path.as_ref();
        let meta = std::fs::metadata(dir_path).with_context(|| {
            format!(
                "Failed to get metadata for {:?}, cannot use as asset directory",
                dir_path
            )
        })?;
        if !meta.is_dir() {
            bail!(
                "{:?} is not a directory, cannot use as asset directory",
                dir_path
            );
        }

        Ok(AssetIo::Dir(DirAssetIo::new(dir_path.to_path_buf())))
    }

    pub fn new_rom(rom_path: impl AsRef<Path>) -> Result<Self> {
        let rom_path = rom_path.as_ref();
        let rom = File::open(rom_path)
            .context("Opening ROM file")
            .and_then(|rom| StatelessFile::new(rom).context("Creating stateless file"))
            .and_then(RomReader::new)
            .with_context(|| format!("Failed to open {:?}, cannot use as asset ROM", rom_path))?;

        Ok(AssetIo::RomFile(RomAssetIo::new(
            rom,
            Some(&rom_path.display().to_string()),
        )))
    }

    fn read_file(&self, path: &str) -> Result<AssetDataAccessor> {
        match self {
            AssetIo::Dir(io) => io.read_file(path),
            AssetIo::RomFile(io) => io.read_file(path),
            AssetIo::Layered(io) => io.read_file(path),
        }
    }
}

#[derive(Debug)]
pub struct DirAssetIo {
    root_path: PathBuf,
}

impl DirAssetIo {
    pub fn new(root_path: PathBuf) -> Self {
        Self { root_path }
    }

    fn read_file(&self, path: &str) -> Result<AssetDataAccessor> {
        match self.find(path, Path::is_file) {
            Some(found) => Ok(AssetDataAccessor::from_file(found)),
            None => bail!("Asset {:?} not found", path),
        }
    }

    /// The file (`Path::is_file`) or folder (`Path::is_dir`) at `path`. The game's paths are matched without regard
    /// to case, as inside its archives; on case-sensitive file systems (Linux) an unpacked folder may spell them
    /// differently
    fn find(&self, path: &str, kind: fn(&Path) -> bool) -> Option<PathBuf> {
        let relative = path.trim_start_matches('/');
        let full_path = self.root_path.join(relative);
        if kind(&full_path) {
            return Some(full_path);
        }
        find_ignoring_case(&self.root_path, relative, kind)
    }
}

/// `relative` under `root`, each part matched without regard to case, when it is of `kind` (a file or a folder)
fn find_ignoring_case(root: &Path, relative: &str, kind: fn(&Path) -> bool) -> Option<PathBuf> {
    let mut current = root.to_path_buf();
    for part in relative.split('/').filter(|part| !part.is_empty()) {
        let exact = current.join(part);
        current = if exact.exists() {
            exact
        } else {
            std::fs::read_dir(&current)
                .ok()?
                .filter_map(|entry| entry.ok())
                .find(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .eq_ignore_ascii_case(part)
                })?
                .path()
        };
    }
    kind(&current).then_some(current)
}

#[cfg(test)]
mod case_tests {
    use std::path::Path;

    use super::find_ignoring_case;

    #[test]
    fn finds_files_whatever_their_case() {
        let root = std::env::temp_dir().join(format!("shin-case-{}", std::process::id()));
        std::fs::create_dir_all(root.join("BGM")).unwrap();
        std::fs::write(root.join("BGM").join("Umib_001.NXA"), b"x").unwrap();
        // (on case-insensitive file systems the plain path is found already)
        let found = find_ignoring_case(&root, "bgm/umib_001.nxa", Path::is_file).unwrap();
        assert_eq!(std::fs::read(&found).unwrap(), b"x");
        assert!(find_ignoring_case(&root, "bgm/missing.nxa", Path::is_file).is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }
}

pub struct RomAssetIo {
    rom: Arc<RomReader<StatelessFile>>,
    label: Option<String>,
}

impl Debug for RomAssetIo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("RomAssetIo")
            .field(&self.label.as_deref().unwrap_or("unnamed"))
            .finish()
    }
}

impl RomAssetIo {
    pub fn new(rom: RomReader<StatelessFile>, label: Option<&str>) -> Self {
        Self {
            rom: Arc::new(rom),
            label: label.map(|s| s.to_string()),
        }
    }

    fn read_file(&self, path: &str) -> Result<AssetDataAccessor> {
        // 1. find the file in the ROM
        let file = self
            .rom
            .find_file(path)
            .with_context(|| format!("Finding asset {:?}", path))?;
        let file = RomFileReader::new(self.rom.clone(), file);
        Ok(AssetDataAccessor::from_rom_file(file))
    }
}

#[derive(Debug, Default)]
pub struct LayeredAssetIo {
    io: Vec<AssetIo>,
}

impl LayeredAssetIo {
    pub fn new() -> Self {
        Self { io: Vec::new() }
    }

    pub fn is_empty(&self) -> bool {
        self.io.is_empty()
    }

    pub fn with(&mut self, io: AssetIo) {
        self.io.push(io);
    }

    pub fn try_with_dir(&mut self, dir_path: impl AsRef<Path>) -> Result<()> {
        self.with(AssetIo::new_dir(dir_path)?);
        Ok(())
    }

    /// The file at `path` in every layer that has it, top first (each mod's `text.tsv`, which are merged)
    pub fn read_every_layer(&self, path: &str) -> Vec<AssetDataAccessor> {
        self.io.iter().filter_map(|io| io.read_file(path).ok()).collect()
    }

    /// A folder above every layer so far: it wins over them
    pub fn try_with_dir_on_top(&mut self, dir_path: impl AsRef<Path>) -> Result<()> {
        self.io.insert(0, AssetIo::new_dir(dir_path)?);
        Ok(())
    }

    pub fn try_with_rom(&mut self, rom_path: impl AsRef<Path>) -> Result<()> {
        self.with(AssetIo::new_rom(rom_path)?);
        Ok(())
    }

    fn read_file(&self, path: &str) -> Result<AssetDataAccessor> {
        read_from_layers(&self.io, path)
    }
}

/// The first layer's file; a folder (a mod's, or a patch folder) may instead hold it in a common format (see
/// [`common_format`]), which then wins at that layer and carries the game's own file from the layers below
fn read_from_layers(layers: &[AssetIo], path: &str) -> Result<AssetDataAccessor> {
    let mut errors = Vec::new();
    for (i, io) in layers.iter().enumerate() {
        match io.read_file(path) {
            Ok(data) => return Ok(data),
            Err(err) => errors.push(err),
        }
        if let (AssetIo::Dir(dir), Some(alternative)) = (io, common_format(path)) {
            let found = match &alternative {
                CommonFormat::File(path) => dir.read_file(path).ok(),
                CommonFormat::Folder(path) => {
                    dir.find(path, Path::is_dir).map(AssetDataAccessor::from_folder)
                }
            };
            if let Some(data) = found {
                return Ok(data.replacing(read_from_layers(&layers[i + 1..], path).ok()));
            }
        }
    }

    Err(anyhow!(
        "Failed to read asset {:?} from all layers: {:?}",
        path,
        errors
    ))
}

enum CommonFormat {
    File(String),
    Folder(String),
}

/// Port-only (`research/docs/modkit.md`, step 2): what a mod may hold instead of the game's file at `path`: a PNG
/// for a picture, an Ogg Opus file for a sound, a folder of PNGs (named as `sdu` decodes them) for a texture archive
/// or a sprite
fn common_format(path: &str) -> Option<CommonFormat> {
    let (stem, extension) = path.rsplit_once('.')?;
    Some(match extension.to_ascii_lowercase().as_str() {
        "pic" => CommonFormat::File(format!("{stem}.png")),
        "nxa" => CommonFormat::File(format!("{stem}.ogg")),
        "txa" | "bup" => CommonFormat::Folder(stem.to_string()),
        _ => return None,
    })
}

/// Drops each `dir/..` pair: some table entries reach another directory this way (the title's sea sound is BGM
/// `../se/umilse_002`, so `/bgm/../se/umilse_002.nxa`), which the original's file system resolves
fn resolve_parent_dirs(path: &str) -> String {
    // `\` is a separator on Windows too: a script's name with `..\` in it must not reach outside a mod's folder
    let path = path.replace('\\', "/");
    if !path.contains("..") {
        return path;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            ".." if parts.len() > 1 => {
                parts.pop();
            }
            ".." => {}
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

#[cfg(test)]
mod tests {
    #[test]
    fn mods_win_over_the_translation_and_the_data_first_given_on_top() {
        let root = std::env::temp_dir().join(format!("shin-mods-{}", std::process::id()));
        let file = |dir: &str, text: &str| {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join("a.txt"), text).unwrap();
        };
        file("assets/data", "data");
        file("lang/patch", "patch");
        file("mod1", "mod1");
        file("mod2", "mod2");
        std::fs::write(root.join("mod2").join("b.txt"), "mod2 only").unwrap();

        let read = |mods: &[std::path::PathBuf], path: &str| {
            let (io, _) = super::super::locate::locate_assets(
                Some(&root.join("assets")),
                Some(&root.join("lang")),
                mods,
            )
            .unwrap();
            String::from_utf8(io.read_file(path).unwrap().read_all_sync()).unwrap()
        };
        let mods = [root.join("mod1"), root.join("mod2")];
        assert_eq!(read(&mods, "/a.txt"), "mod1");
        assert_eq!(read(&mods, "/b.txt"), "mod2 only");
        assert_eq!(read(&[], "/a.txt"), "patch");
        // a missing mod folder is skipped
        assert_eq!(read(&[root.join("gone")], "/a.txt"), "patch");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn resolve_parent_dirs() {
        assert_eq!(
            super::resolve_parent_dirs("/bgm/../se/umilse_002.nxa"),
            "/se/umilse_002.nxa"
        );
        assert_eq!(super::resolve_parent_dirs("/bgm/a.nxa"), "/bgm/a.nxa");
        assert_eq!(
            super::resolve_parent_dirs("/bgm/..\\..\\..\\secret.txt"),
            "/secret.txt"
        );
    }
}
