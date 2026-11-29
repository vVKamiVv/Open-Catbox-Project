use std::{
    io,
    io::Read as _,
    path::{Path, PathBuf},
    sync::Arc,
};

use shin_core::{
    format::rom::{RomFileReader, RomReader},
    primitives::stateless_reader::StatelessFile,
};

#[derive(Clone)]
enum AssetDataAccessorInner {
    File(PathBuf),
    /// A mod's folder of PNGs standing in for a `.txa` or `.bup` (see [`AssetDataAccessor::folder`])
    Folder(PathBuf),
    RomFile(RomFileReader<StatelessFile, Arc<RomReader<StatelessFile>>>),
}

#[derive(Clone)]
pub struct AssetDataAccessor {
    inner: AssetDataAccessorInner,
    /// The game's own file, when this is a mod's file in a common format standing in for it (`.png` for `.pic`,
    /// `.ogg` for `.nxa`); `None` when the game has no such file
    replaces: Option<Box<AssetDataAccessor>>,
}

impl AssetDataAccessor {
    pub(super) fn from_file(path: PathBuf) -> AssetDataAccessor {
        AssetDataAccessor {
            inner: AssetDataAccessorInner::File(path),
            replaces: None,
        }
    }

    pub(super) fn from_rom_file(
        reader: RomFileReader<StatelessFile, Arc<RomReader<StatelessFile>>>,
    ) -> AssetDataAccessor {
        AssetDataAccessor {
            inner: AssetDataAccessorInner::RomFile(reader),
            replaces: None,
        }
    }

    pub(super) fn from_folder(path: PathBuf) -> AssetDataAccessor {
        AssetDataAccessor {
            inner: AssetDataAccessorInner::Folder(path),
            replaces: None,
        }
    }

    /// The file on disk, when it is one (a mod's or a patch folder's)
    pub fn file_path(&self) -> Option<&Path> {
        match &self.inner {
            AssetDataAccessorInner::File(path) => Some(path),
            _ => None,
        }
    }

    /// The mod's folder when this stands in for a texture archive or a sprite; its file reads are then empty
    pub fn folder(&self) -> Option<&Path> {
        match &self.inner {
            AssetDataAccessorInner::Folder(path) => Some(path),
            _ => None,
        }
    }

    pub(super) fn replacing(mut self, original: Option<AssetDataAccessor>) -> AssetDataAccessor {
        self.replaces = original.map(Box::new);
        self
    }

    /// The game's file this one stands in for (see `replaces`)
    pub fn replaced(&self) -> Option<&AssetDataAccessor> {
        self.replaces.as_deref()
    }
}

impl AssetDataAccessor {
    pub fn cursor(&self) -> AssetDataCursor {
        match &self.inner {
            AssetDataAccessorInner::File(file) => {
                let file = std::fs::File::open(file).expect("Opening file");
                AssetDataCursor {
                    inner: AssetDataCursorInner::File(file),
                }
            }
            AssetDataAccessorInner::RomFile(reader) => {
                let reader = reader.clone();
                AssetDataCursor {
                    inner: AssetDataCursorInner::RomFile(reader),
                }
            }
            // only texture archives and sprites come as folders, and they are read whole
            AssetDataAccessorInner::Folder(path) => {
                panic!("{} is a folder, not a file", path.display())
            }
        }
    }

    // TODO: would it be beneficial to return bytes::Bytes here? Do we need the Arc sharing?
    pub fn read_all_sync(&self) -> Vec<u8> {
        match &self.inner {
            AssetDataAccessorInner::File(path) => std::fs::read(path).expect("Reading file"),
            AssetDataAccessorInner::RomFile(reader) => {
                let mut result = Vec::new();
                reader
                    .clone()
                    .read_to_end(&mut result)
                    .expect("Reading rom file");
                result
            }
            AssetDataAccessorInner::Folder(_) => Vec::new(),
        }
    }

    pub async fn read_all(&self) -> Vec<u8> {
        // TODO: these should actually do async io :/
        // also, the sync (and file-based) impl won't work on web at all!
        self.read_all_sync()
    }
}

enum AssetDataCursorInner {
    File(std::fs::File),
    RomFile(RomFileReader<StatelessFile, Arc<RomReader<StatelessFile>>>),
}
pub struct AssetDataCursor {
    inner: AssetDataCursorInner,
}

// TODO: how about async reading?
impl io::Read for AssetDataCursor {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match &mut self.inner {
            AssetDataCursorInner::File(file) => file.read(buf),
            AssetDataCursorInner::RomFile(reader) => reader.read(buf),
        }
    }
}

impl io::Seek for AssetDataCursor {
    fn seek(&mut self, pos: io::SeekFrom) -> io::Result<u64> {
        match &mut self.inner {
            AssetDataCursorInner::File(file) => file.seek(pos),
            AssetDataCursorInner::RomFile(reader) => reader.seek(pos),
        }
    }
}
