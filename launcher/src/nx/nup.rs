//! `.nup` (github.com/a55uka/nup, SPEC.md "1.0-draft", MIT): a dump's ExeFS and RomFS files, already
//! decrypted and unpacked, as file trees in one file. No keys are needed. Little-endian throughout:
//!
//! - Superblock, 0x80 bytes: `NUP\x01`, header size u16 (0x80), header version u16, TOC offset u64 (= header
//!   size), TOC size u64, SHA-256 of the TOC, blob offset u64 (16-aligned), file size u64, package count u32,
//!   flags u32 (0), then a UUID and zeros.
//! - TOC: `TOC\x01`, package count u32, dir count u64, file count u64, string pool offset u64 and size u64 (from
//!   the TOC's start), reserved u64; then packages (0x40: title ID u64, root/ExeFS/RomFS dir u32 each, or
//!   0xFFFFFFFF, version u32, kind u8 (0 base, 1 update, 2 DLC), flags u8), dirs (0x18: name offset u32, name
//!   length u32, first child u32, child count u32), files (0x50: name offset u32, name length u32, size u64,
//!   absolute extent offset u64, extent size u64, SHA-256 of the unpacked bytes, codec u8 (0 raw, 1 one zstd
//!   frame), codec flags u8 (0)), the children (u32 node ids: below the dir count a dir, else a file) up to
//!   the string pool.
//!
//! An update package holds the whole patched tree, so it shadows the base package by path. The packages'
//! optional metadata blocks are not read.

use std::io::{self, Read};

use sha2::{Digest, Sha256};

use super::{invalid, le_u32, le_u64, FileRegion, Reader, Storage};

pub const BASE: u8 = 0;
pub const UPDATE: u8 = 1;
const NO_DIR: u32 = u32::MAX;
const RAW: u8 = 0;
const ZSTD: u8 = 1;

pub struct Package {
    pub title_id: u64,
    pub version: u32,
    pub kind: u8,
    exefs: u32,
    romfs: u32,
}

struct Dir {
    name: Vec<u8>,
    first: usize,
    count: usize,
}

pub struct NupFile {
    name: Vec<u8>,
    pub size: u64,
    extent: u64,
    stored: u64,
    pub sha256: [u8; 32],
    codec: u8,
}

pub struct Nup {
    raw: FileRegion,
    pub packages: Vec<Package>,
    dirs: Vec<Dir>,
    files: Vec<NupFile>,
    children: Vec<u32>,
}

fn name(pool: &[u8], e: &[u8]) -> io::Result<Vec<u8>> {
    let (at, len) = (le_u32(e, 0) as usize, le_u32(e, 4) as usize);
    pool.get(at..at.saturating_add(len))
        .map(<[u8]>::to_vec)
        .ok_or_else(|| invalid("a name is outside the string pool"))
}

impl Nup {
    /// Reads and checks the superblock and the whole table of contents (against its SHA-256) before trusting any of it.
    pub fn open(mut raw: FileRegion) -> io::Result<Nup> {
        let mut h = [0u8; 0x80];
        raw.read_at(0, &mut h)?;
        if &h[..4] != b"NUP\x01" {
            return Err(invalid("not a .nup"));
        }
        let header_size = u16::from_le_bytes([h[4], h[5]]) as u64;
        let (toc_at, toc_size, blob) = (le_u64(&h, 8), le_u64(&h, 0x10), le_u64(&h, 0x38));
        let file_size = le_u64(&h, 0x40);
        if file_size > raw.len {
            return Err(invalid("the file is incomplete"));
        }
        if file_size != raw.len
            || header_size < 0x80
            || toc_at != header_size
            || le_u32(&h, 0x4C) != 0
            || blob % 16 != 0
            || toc_size > 64 << 20
            || toc_at + toc_size > blob
            || blob > file_size
        {
            return Err(invalid("its header is invalid"));
        }
        let mut toc = vec![0u8; toc_size as usize];
        raw.read_at(toc_at, &mut toc)?;
        if Sha256::digest(&toc).as_slice() != &h[0x18..0x38] {
            return Err(invalid("its table of contents is damaged"));
        }

        let bad = || invalid("its table of contents is invalid");
        if toc.len() < 0x30 || &toc[..4] != b"TOC\x01" {
            return Err(bad());
        }
        let package_count = le_u32(&toc, 4) as usize;
        let (dir_count, file_count) = (le_u64(&toc, 8), le_u64(&toc, 0x10));
        let (pool_at, pool_size) = (le_u64(&toc, 0x18), le_u64(&toc, 0x20));
        let len = toc.len() as u64;
        if package_count == 0
            || package_count != le_u32(&h, 0x48) as usize
            || dir_count > len / 0x18
            || file_count > len / 0x50
            || pool_at.checked_add(pool_size).is_none_or(|end| end > len)
        {
            return Err(bad());
        }
        let (dir_count, file_count) = (dir_count as usize, file_count as usize);
        let dirs_at = 0x30 + package_count * 0x40;
        let files_at = dirs_at + dir_count * 0x18;
        let children_at = files_at + file_count * 0x50;
        let pool_at = pool_at as usize;
        if children_at > pool_at || !(pool_at - children_at).is_multiple_of(4) {
            return Err(bad());
        }
        let pool = &toc[pool_at..pool_at + pool_size as usize];
        let children: Vec<u32> = toc[children_at..pool_at]
            .chunks(4)
            .map(|c| le_u32(c, 0))
            .collect();
        let nodes = (dir_count + file_count) as u64;
        if children.iter().any(|&c| c as u64 >= nodes) {
            return Err(bad());
        }

        let dirs = (0..dir_count)
            .map(|i| {
                let e = &toc[dirs_at + i * 0x18..][..0x18];
                let (first, count) = (le_u32(e, 8) as usize, le_u32(e, 0xC) as usize);
                if first + count > children.len() {
                    return Err(bad());
                }
                Ok(Dir {
                    name: name(pool, e)?,
                    first,
                    count,
                })
            })
            .collect::<io::Result<Vec<_>>>()?;

        let files = (0..file_count)
            .map(|i| {
                let e = &toc[files_at + i * 0x50..][..0x50];
                let f = NupFile {
                    name: name(pool, e)?,
                    size: le_u64(e, 8),
                    extent: le_u64(e, 0x10),
                    stored: le_u64(e, 0x18),
                    sha256: e[0x20..0x40].try_into().unwrap(),
                    codec: e[0x40],
                };
                if f.codec > ZSTD || e[0x41] != 0 {
                    return Err(invalid("it uses a compression this launcher can't read"));
                }
                let inside = f.extent >= blob
                    && f.extent
                        .checked_add(f.stored)
                        .is_some_and(|end| end <= file_size);
                if f.size > 0 && (!inside || (f.codec == RAW && f.stored != f.size)) {
                    return Err(invalid("a file's data is outside the .nup"));
                }
                Ok(f)
            })
            .collect::<io::Result<Vec<_>>>()?;

        let packages = (0..package_count)
            .map(|i| {
                let e = &toc[0x30 + i * 0x40..][..0x40];
                let p = Package {
                    title_id: le_u64(e, 0),
                    exefs: le_u32(e, 0xC),
                    romfs: le_u32(e, 0x10),
                    version: le_u32(e, 0x14),
                    kind: e[0x18],
                };
                let dir_ok = |d: u32| d == NO_DIR || (d as usize) < dir_count;
                if p.kind >= 5 || e[0x19] & !1 != 0 || !dir_ok(p.exefs) || !dir_ok(p.romfs) {
                    return Err(bad());
                }
                Ok(p)
            })
            .collect::<io::Result<Vec<_>>>()?;

        Ok(Nup {
            raw,
            packages,
            dirs,
            files,
            children,
        })
    }

    /// A file of a package by its path, as `exefs/main` or `romfs/data.rom`.
    pub fn find(&self, package: &Package, path: &str) -> Option<&NupFile> {
        let (top, rest) = path.split_once('/')?;
        let mut dir = match top {
            "exefs" => package.exefs,
            "romfs" => package.romfs,
            _ => return None,
        };
        let mut parts = rest.split('/').peekable();
        while let Some(part) = parts.next() {
            let d = self.dirs.get(dir as usize)?;
            let node = *self.children[d.first..d.first + d.count]
                .iter()
                .find(|&&n| self.node_name(n) == part.as_bytes())?;
            match (node as usize).checked_sub(self.dirs.len()) {
                Some(file) if parts.peek().is_none() => return self.files.get(file),
                None if parts.peek().is_some() => dir = node,
                _ => return None,
            }
        }
        None
    }

    fn node_name(&self, node: u32) -> &[u8] {
        let node = node as usize;
        match node.checked_sub(self.dirs.len()) {
            None => &self.dirs[node].name,
            Some(file) => &self.files[file].name,
        }
    }

    /// The file's unpacked bytes (its first [`NupFile::size`] of them; a caller checks [`NupFile::sha256`]).
    pub fn open_file(&self, f: &NupFile) -> io::Result<Box<dyn Read>> {
        let raw = Reader::new(Box::new(self.raw.sub(f.extent, f.stored)?), 0, f.stored);
        Ok(match f.codec {
            ZSTD => Box::new(zstd::stream::read::Decoder::new(raw)?),
            _ => Box::new(raw),
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::PathBuf;

    /// `(in romfs, else exefs, name, bytes, zstd)`
    pub type TestFile<'a> = (bool, &'a str, &'a [u8], bool);

    /// A .nup of packages `(title ID, kind, version, files)`, each with a root, an exefs and a romfs dir
    pub fn build(packages: &[(u64, u8, u32, &[TestFile])]) -> Vec<u8> {
        let (mut dirs, mut files, mut children, mut pool) = (vec![], vec![], vec![], vec![]);
        let mut blobs: Vec<(Vec<u8>, u64, [u8; 32], u8)> = vec![];
        let mut recs = vec![];
        let dir_count = packages.len() as u32 * 3;
        let file_count: usize = packages.iter().map(|p| p.3.len()).sum();
        let intern = |s: &str, pool: &mut Vec<u8>| {
            let at = pool.len() as u32;
            pool.extend(s.as_bytes());
            (at, s.len() as u32)
        };
        for (i, (title, kind, version, list)) in packages.iter().enumerate() {
            let root = i as u32 * 3;
            for (d, n) in [(0, ""), (1, "exefs"), (2, "romfs")] {
                let kids: Vec<u32> = match d {
                    0 => vec![root + 1, root + 2],
                    _ => list
                        .iter()
                        .enumerate()
                        .filter(|f| f.1 .0 == (d == 2))
                        .map(|(j, _)| {
                            dir_count
                                + packages[..i].iter().map(|p| p.3.len()).sum::<usize>() as u32
                                + j as u32
                        })
                        .collect(),
                };
                let (at, len) = intern(n, &mut pool);
                dirs.push((at, len, children.len() as u32, kids.len() as u32));
                children.extend(kids);
            }
            for (_, n, data, zstd) in list.iter() {
                let (at, len) = intern(n, &mut pool);
                let stored = if *zstd {
                    zstd::encode_all(*data, 3).unwrap()
                } else {
                    data.to_vec()
                };
                files.push((at, len));
                blobs.push((
                    stored,
                    data.len() as u64,
                    Sha256::digest(data).into(),
                    *zstd as u8,
                ));
            }
            let mut p = vec![0u8; 0x40];
            p[..8].copy_from_slice(&title.to_le_bytes());
            p[8..12].copy_from_slice(&root.to_le_bytes());
            p[12..16].copy_from_slice(&(root + 1).to_le_bytes());
            p[16..20].copy_from_slice(&(root + 2).to_le_bytes());
            p[20..24].copy_from_slice(&version.to_le_bytes());
            p[0x18] = *kind;
            recs.push(p);
        }
        assert_eq!(files.len(), file_count);
        let pool_at =
            0x30 + recs.len() * 0x40 + dirs.len() * 0x18 + files.len() * 0x50 + children.len() * 4;
        let toc_len = pool_at + pool.len();
        let blob = (0x80 + toc_len).next_multiple_of(16) as u64;
        let mut extents = vec![];
        let mut end = blob;
        for (stored, ..) in &blobs {
            extents.push(end);
            end = (end + stored.len() as u64).next_multiple_of(16);
        }

        let mut toc = b"TOC\x01".to_vec();
        toc.extend((recs.len() as u32).to_le_bytes());
        for v in [
            dirs.len() as u64,
            files.len() as u64,
            pool_at as u64,
            pool.len() as u64,
            0,
        ] {
            toc.extend(v.to_le_bytes());
        }
        recs.iter().for_each(|r| toc.extend(r));
        for (at, len, first, count) in dirs {
            for v in [at, len, first, count] {
                toc.extend(v.to_le_bytes());
            }
            toc.extend(0u64.to_le_bytes());
        }
        for (i, (at, len)) in files.iter().enumerate() {
            let (stored, size, sha, codec) = &blobs[i];
            toc.extend(at.to_le_bytes());
            toc.extend(len.to_le_bytes());
            for v in [*size, extents[i], stored.len() as u64] {
                toc.extend(v.to_le_bytes());
            }
            toc.extend(sha);
            toc.push(*codec);
            toc.extend([0u8; 15]);
        }
        children.iter().for_each(|c| toc.extend(c.to_le_bytes()));
        toc.extend(&pool);

        let mut nup = vec![0u8; end as usize];
        nup[..4].copy_from_slice(b"NUP\x01");
        nup[4..6].copy_from_slice(&0x80u16.to_le_bytes());
        nup[6..8].copy_from_slice(&1u16.to_le_bytes());
        nup[8..16].copy_from_slice(&0x80u64.to_le_bytes());
        nup[0x10..0x18].copy_from_slice(&(toc.len() as u64).to_le_bytes());
        nup[0x38..0x40].copy_from_slice(&blob.to_le_bytes());
        nup[0x40..0x48].copy_from_slice(&end.to_le_bytes());
        nup[0x48..0x4C].copy_from_slice(&(recs.len() as u32).to_le_bytes());
        nup[0x80..0x80 + toc.len()].copy_from_slice(&toc);
        for (i, (stored, ..)) in blobs.iter().enumerate() {
            nup[extents[i] as usize..][..stored.len()].copy_from_slice(stored);
        }
        rehash(&mut nup);
        nup
    }

    /// Writes the TOC's SHA-256 again after a test changed the TOC
    pub fn rehash(nup: &mut [u8]) {
        let len = le_u64(nup, 0x10) as usize;
        let hash = Sha256::digest(&nup[0x80..0x80 + len]);
        nup[0x18..0x38].copy_from_slice(&hash);
    }

    pub fn write(name: &str, bytes: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("catbox-test-{}-{name}", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn open(name: &str, bytes: &[u8]) -> io::Result<Nup> {
        let path = write(name, bytes);
        let nup = Nup::open(FileRegion::whole(&path).unwrap());
        let _ = std::fs::remove_file(path);
        nup
    }

    fn read(nup: &Nup, p: usize, path: &str) -> Vec<u8> {
        let f = nup.find(&nup.packages[p], path).unwrap();
        let mut out = vec![];
        nup.open_file(f).unwrap().read_to_end(&mut out).unwrap();
        assert_eq!(out.len() as u64, f.size);
        assert_eq!(Sha256::digest(&out).as_slice(), f.sha256);
        out
    }

    #[test]
    fn raw_and_zstd_files() {
        let big = vec![7u8; 100_000];
        let bytes = build(&[
            (
                1,
                BASE,
                0,
                &[
                    (true, "data.rom", &big, true),
                    (false, "main", b"base", false),
                ],
            ),
            (
                1,
                UPDATE,
                0x30000,
                &[
                    (true, "patch.rom", b"patch", false),
                    (false, "main", b"new", true),
                ],
            ),
        ]);
        let nup = open("ok.nup", &bytes).unwrap();
        assert_eq!(nup.packages.len(), 2);
        assert_eq!(
            (nup.packages[1].kind, nup.packages[1].version),
            (UPDATE, 0x30000)
        );
        assert_eq!(read(&nup, 0, "romfs/data.rom"), big);
        assert_eq!(read(&nup, 0, "exefs/main"), b"base");
        assert_eq!(read(&nup, 1, "exefs/main"), b"new");
        assert_eq!(read(&nup, 1, "romfs/patch.rom"), b"patch");
        assert!(nup.find(&nup.packages[0], "romfs/patch.rom").is_none());
        assert!(nup.find(&nup.packages[0], "romfs").is_none());
        assert!(nup.find(&nup.packages[0], "data/x").is_none());
    }

    #[test]
    fn damaged_files_are_refused() {
        let good = build(&[(1, BASE, 0, &[(true, "data.rom", b"0123456789", false)])]);
        // the file record's extent offset and codec
        let rec = 0x80 + 0x30 + 0x40 + 3 * 0x18;
        let err = |bytes: &[u8]| open("bad.nup", bytes).err().unwrap().to_string();

        let mut b = good.clone();
        b[rec] ^= 1;
        assert!(err(&b).contains("damaged"), "TOC hash");

        let mut b = good.clone();
        b[rec + 0x10..rec + 0x18].copy_from_slice(&(good.len() as u64 - 4).to_le_bytes());
        rehash(&mut b);
        assert!(err(&b).contains("outside"), "extent past the end");

        let mut b = good.clone();
        b[rec + 0x40] = 2;
        rehash(&mut b);
        assert!(err(&b).contains("compression"), "unknown codec");

        assert!(err(&good[..good.len() - 1]).contains("incomplete"));
        let mut b = good.clone();
        b[3] = 2;
        assert!(err(&b).contains("not a .nup"), "another major version");
    }
}
