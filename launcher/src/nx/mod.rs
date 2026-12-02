//! Native reader for Nintendo Switch dumps: NSP (PFS0) or XCI (HFS0) -> NCA -> ExeFS (PFS0) / RomFS,
//! including BKTR update patches (an update's RomFS stored as a patch over the base game's RomFS), and
//! `.nup` packages of files already unpacked ([`nup`]).
//!
//! Formats follow switchbrew.org (NCA, PFS0, HFS0, Gamecard, RomFS, Ticket pages) and hactool by SciresM
//! (ISC licence, `nca.c`/`bktr.c`), plus LibHac's names for the newer BKTR fields. Everything is read
//! through [`Storage`] on demand, so multi-GB files are streamed, never loaded whole.

mod bktr;
mod keys;
mod nca;
pub mod nup;
mod romfs;

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

use sha2::{Digest, Sha256};

pub use bktr::open_patch;
pub use keys::{hex, parse_ticket, parse_title_keys, Keys};
pub use nca::{Nca, FS_PFS0, FS_ROMFS};
pub use romfs::find_root_file;

/// Random-access byte source (a file region, a decrypted section, a patched RomFS, ...).
pub trait Storage {
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()>;
}

/// `len` bytes of a file starting at `start`.
pub struct FileRegion {
    file: File,
    start: u64,
    len: u64,
}

impl FileRegion {
    pub fn new(file: File, start: u64, len: u64) -> Self {
        Self { file, start, len }
    }

    pub fn whole(path: &Path) -> io::Result<Self> {
        let file = crate::open_picked(path)?;
        let len = file.metadata()?.len();
        Ok(Self::new(file, 0, len))
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn sub(&self, start: u64, len: u64) -> io::Result<Self> {
        if start.checked_add(len).is_none_or(|end| end > self.len) {
            return Err(invalid("region out of bounds"));
        }
        Ok(Self::new(self.file.try_clone()?, self.start + start, len))
    }
}

impl Storage for FileRegion {
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        // (offsets come from the dump: checked so a corrupt one cannot overflow past the check)
        if offset
            .checked_add(buf.len() as u64)
            .is_none_or(|end| end > self.len)
        {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "read past the end of the file region",
            ));
        }
        self.file.seek(SeekFrom::Start(self.start + offset))?;
        self.file.read_exact(buf)
    }
}

pub(crate) fn invalid(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

pub(crate) fn le_u32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

pub(crate) fn le_u64(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

/// Reads `len` bytes of a [`Storage`] from `at`, in order.
pub struct Reader {
    s: Box<dyn Storage>,
    pos: u64,
    end: u64,
}

impl Reader {
    pub fn new(s: Box<dyn Storage>, at: u64, len: u64) -> Self {
        Self {
            s,
            pos: at,
            end: at.saturating_add(len),
        }
    }
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = buf.len().min((self.end - self.pos) as usize);
        self.s.read_at(self.pos, &mut buf[..n])?;
        self.pos += n as u64;
        Ok(n)
    }
}

/// A dump, told apart by its contents rather than its name.
#[derive(Debug, PartialEq)]
pub enum Format {
    Nsp,
    Xci,
    Nup,
}

/// `NUP\x01` or `PFS0` at 0, or a gamecard header's `HEAD` at 0x100 (0x1100 when the dump kept the
/// 0x1000-byte key area in front). `None` for anything else.
pub fn detect(s: &mut dyn Storage, len: u64) -> io::Result<Option<Format>> {
    let mut head = vec![0u8; len.min(0x1104) as usize];
    s.read_at(0, &mut head)?;
    let at = |o: usize, magic: &[u8]| head.get(o..o + 4) == Some(magic);
    Ok(if at(0, b"NUP\x01") {
        Some(Format::Nup)
    } else if at(0, b"PFS0") {
        Some(Format::Nsp)
    } else if at(0x100, b"HEAD") || at(0x1100, b"HEAD") {
        Some(Format::Xci)
    } else {
        None
    })
}

/// The files of an XCI's secure partition (the game's NCAs). The gamecard header has the root HFS0's
/// offset at 0x130; the root's partitions are `update` (firmware only), `normal`, `logo` and `secure`.
pub fn xci_secure(s: &mut dyn Storage) -> io::Result<Vec<PfsFile>> {
    let mut magic = [0u8; 4];
    s.read_at(0x100, &mut magic)?;
    let card = if &magic == b"HEAD" { 0 } else { 0x1000 };
    let mut root = [0u8; 8];
    s.read_at(card + 0x130, &mut root)?;
    let root = card
        .checked_add(u64::from_le_bytes(root))
        .ok_or_else(|| invalid("XCI header is implausible"))?;
    let secure = hfs0_files(s, root)?
        .into_iter()
        .find(|f| f.name == "secure")
        .ok_or_else(|| invalid("the XCI has no secure partition"))?;
    hfs0_files(s, secure.offset)
}

/// A file inside a PFS0 or HFS0, with its offset relative to the storage.
pub struct PfsFile {
    pub name: String,
    pub offset: u64,
    pub size: u64,
}

/// PFS0 (an NSP, or an ExeFS): "PFS0", file count, string table size, reserved; then 0x18-byte
/// entries (data offset, size, name offset in the string table, reserved), the string table, and the data.
pub fn pfs0_files(s: &mut dyn Storage, at: u64) -> io::Result<Vec<PfsFile>> {
    fs_files(s, at, b"PFS0", 0x18)
}

/// HFS0 (an XCI and its partitions): a PFS0 with 0x40-byte entries (a hashed size and SHA-256 added).
pub fn hfs0_files(s: &mut dyn Storage, at: u64) -> io::Result<Vec<PfsFile>> {
    fs_files(s, at, b"HFS0", 0x40)
}

fn fs_files(
    s: &mut dyn Storage,
    at: u64,
    magic: &[u8; 4],
    entry: usize,
) -> io::Result<Vec<PfsFile>> {
    let mut head = [0u8; 0x10];
    s.read_at(at, &mut head)?;
    if &head[..4] != magic {
        return Err(invalid("not a PFS0/HFS0 container"));
    }
    let (count, strings) = (le_u32(&head, 4) as usize, le_u32(&head, 8) as usize);
    if count > 0x10000 || strings > 0x100000 {
        return Err(invalid("PFS0/HFS0 header is implausible"));
    }
    let mut table = vec![0u8; count * entry + strings];
    s.read_at(at + 0x10, &mut table)?;
    let data = at + 0x10 + table.len() as u64;
    let names = &table[count * entry..];
    (0..count)
        .map(|i| {
            let e = &table[i * entry..][..entry];
            let name = names
                .get(le_u32(e, 0x10) as usize..)
                .ok_or_else(|| invalid("PFS0 name out of range"))?;
            let name = &name[..name.iter().position(|&c| c == 0).unwrap_or(name.len())];
            Ok(PfsFile {
                name: String::from_utf8_lossy(name).into_owned(),
                // (a corrupt offset fails on reading, not here)
                offset: data.saturating_add(le_u64(e, 0)),
                size: le_u64(e, 8),
            })
        })
        .collect()
}

/// Streams the first `size` bytes of `r` into `dest`, returning their SHA-256 (lowercase hex).
/// `progress` gets the bytes written so far, every 64 MiB and at the end.
pub fn copy_out(
    r: &mut dyn Read,
    size: u64,
    dest: &Path,
    progress: &mut dyn FnMut(u64),
) -> io::Result<String> {
    let mut out = io::BufWriter::new(File::create(dest)?);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 4 << 20];
    let mut done = 0u64;
    while done < size {
        let n = buf.len().min((size - done) as usize);
        r.read_exact(&mut buf[..n])?;
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n])?;
        done += n as u64;
        if done % (64 << 20) < n as u64 || done == size {
            progress(done);
        }
    }
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(hex(&hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Storage for Vec<u8> {
        fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
            buf.copy_from_slice(&self[offset as usize..][..buf.len()]);
            Ok(())
        }
    }

    #[test]
    fn pfs0_listing() {
        let mut p = b"PFS0".to_vec();
        p.extend(2u32.to_le_bytes());
        p.extend(8u32.to_le_bytes());
        p.extend(0u32.to_le_bytes());
        for (off, size, name) in [(0u64, 3u64, 0u32), (3, 2, 2)] {
            p.extend(off.to_le_bytes());
            p.extend(size.to_le_bytes());
            p.extend(name.to_le_bytes());
            p.extend(0u32.to_le_bytes());
        }
        p.extend(b"a\0bc\0\0\0\0");
        p.extend(b"xyzuv");
        let files = pfs0_files(&mut p, 0).unwrap();
        assert_eq!(files[1].name, "bc");
        assert_eq!((files[1].offset, files[1].size), (0x48 + 3, 2));
        let mut b = [0u8; 2];
        p.read_at(files[1].offset, &mut b).unwrap();
        assert_eq!(&b, b"uv");
    }

    /// An HFS0 of `(name, data)` files
    fn hfs0(files: &[(&str, &[u8])]) -> Vec<u8> {
        let names: Vec<u8> = files
            .iter()
            .flat_map(|f| [f.0.as_bytes(), b"\0"].concat())
            .collect();
        let mut h = b"HFS0".to_vec();
        h.extend((files.len() as u32).to_le_bytes());
        h.extend((names.len() as u32).to_le_bytes());
        h.extend(0u32.to_le_bytes());
        let (mut off, mut name) = (0u64, 0u32);
        for (n, data) in files {
            h.extend(off.to_le_bytes());
            h.extend((data.len() as u64).to_le_bytes());
            h.extend(name.to_le_bytes());
            h.extend([0u8; 0x40 - 0x14]);
            off += data.len() as u64;
            name += n.len() as u32 + 1;
        }
        h.extend(names);
        files.iter().for_each(|f| h.extend(f.1));
        h
    }

    #[test]
    fn xci_secure_partition() {
        let secure = hfs0(&[("a.nca", b"NCA!"), ("b.tik", b"T")]);
        let root = hfs0(&[("update", b"fw"), ("normal", b""), ("secure", &secure)]);
        for key_area in [0usize, 0x1000] {
            let mut x = vec![0u8; key_area + 0x200];
            x[key_area + 0x100..][..4].copy_from_slice(b"HEAD");
            x[key_area + 0x130..][..8].copy_from_slice(&0x200u64.to_le_bytes());
            x.extend(&root);
            let len = x.len() as u64;
            assert_eq!(detect(&mut x, len).unwrap(), Some(Format::Xci));
            let files = xci_secure(&mut x).unwrap();
            assert_eq!(
                files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
                ["a.nca", "b.tik"]
            );
            let mut b = [0u8; 4];
            x.read_at(files[0].offset, &mut b).unwrap();
            assert_eq!(&b, b"NCA!");
        }
    }

    #[test]
    fn formats_by_contents() {
        let check = |mut b: Vec<u8>| {
            let len = b.len() as u64;
            detect(&mut b, len).unwrap()
        };
        assert_eq!(check(b"NUP\x01 and more".to_vec()), Some(Format::Nup));
        assert_eq!(check(b"PFS0".to_vec()), Some(Format::Nsp));
        assert_eq!(check(b"NUP\x02".to_vec()), None);
        assert_eq!(check(vec![0; 0x2000]), None);
        assert_eq!(check(vec![]), None);
    }
}
