//! SNSTeam publishes build resources on GitHub and the installable ZIPs in a public MEGA folder.
//! Resolve that folder from the authors' download page. No account, mirror or patch data is bundled.

use std::io::{Read, Write};
use std::path::Path;

use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit, KeyIvInit, StreamCipher};
use aes::Aes128;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use serde_json::{json, Value};

use super::{agent, Release, Source, MAX_PATCH_BYTES, USER_AGENT};

const PAGE: &str = "https://www.snsteam.club/download/saku/";
const UNAVAILABLE: &str = "Cannot reach SNSTeam's patch on MEGA. Try again or install from a ZIP.";
const DAMAGED: &str = "The Chinese patch download is incomplete or damaged. Try again.";

#[derive(Clone)]
pub(super) struct Patch {
    folder: String,
    handle: String,
    size: u64,
    key: [u8; 16],
    nonce: [u8; 8],
    mac: [u8; 8],
}

fn api(folder: &str, request: Value) -> Result<Value, String> {
    let response = agent()
        .post("https://g.api.mega.co.nz/cs")
        .query("n", folder)
        .set("User-Agent", USER_AGENT)
        .send_json(json!([request]))
        .map_err(|_| UNAVAILABLE)?;
    let mut reply: Value =
        serde_json::from_reader(response.into_reader().take(2 << 20)).map_err(|_| UNAVAILABLE)?;
    if !reply[0].is_object() {
        return Err(UNAVAILABLE.into());
    }
    Ok(reply[0].take())
}

fn folder_link(page: &str) -> Option<(&str, Aes128)> {
    let link = page
        .split_once("href=\"https://mega.nz/folder/")?
        .1
        .split('"')
        .next()?;
    let (id, key) = link.split_once('#')?;
    if B64.decode(id).ok()?.len() != 6 {
        return None;
    }
    Some((id, Aes128::new_from_slice(&B64.decode(key).ok()?).ok()?))
}

// MEGA wraps each file key with the public folder key. Its first half XOR the second half
// gives the file cipher key. The other 16 bytes hold the counter prefix and expected file MAC.
fn entry(folder: &str, cipher: &Aes128, node: &Value) -> Option<(String, Patch)> {
    if node["t"] != 0 {
        return None;
    }
    let handle = node["h"].as_str()?;
    let size = node["s"].as_u64()?;
    if B64.decode(handle).ok()?.len() != 6 || !(1..=MAX_PATCH_BYTES).contains(&size) {
        return None;
    }
    let wrapped = node["k"].as_str()?.split_once(':')?.1;
    let mut raw: [u8; 32] = B64.decode(wrapped).ok()?.try_into().ok()?;
    for block in raw.as_chunks_mut::<16>().0 {
        cipher.decrypt_block(block.into());
    }
    let key: [u8; 16] = std::array::from_fn(|i| raw[i] ^ raw[i + 16]);
    let aes = Aes128::new(&key.into());
    let mut attrs = B64.decode(node["a"].as_str()?).ok()?;
    if attrs.len() % 16 != 0 {
        return None;
    }
    let mut prev = [0u8; 16];
    for block in attrs.as_chunks_mut::<16>().0 {
        let saved = *block;
        aes.decrypt_block((&mut *block).into());
        for (byte, mask) in block.iter_mut().zip(prev) {
            *byte ^= mask;
        }
        prev = saved;
    }
    let text = std::str::from_utf8(attrs.strip_prefix(b"MEGA")?)
        .ok()?
        .trim_end_matches('\0');
    let info: Value = serde_json::from_str(text).ok()?;
    Some((
        info["n"].as_str()?.to_owned(),
        Patch {
            folder: folder.into(),
            handle: handle.into(),
            size,
            key,
            nonce: raw[16..24].try_into().ok()?,
            mac: raw[24..].try_into().ok()?,
        },
    ))
}

fn version(name: &str, restored: bool) -> Option<Vec<u32>> {
    let prefix = if restored {
        "patch_atmos还原版v"
    } else {
        "patch_atmos基础版v"
    };
    let parts = name.strip_prefix(prefix)?.strip_suffix(".zip")?.split('.');
    let numbers: Vec<_> = parts
        .map(|s| s.parse::<u32>().ok())
        .collect::<Option<_>>()?;
    (2..=4).contains(&numbers.len()).then_some(numbers)
}

fn listing() -> Result<Vec<(String, Patch)>, String> {
    let mut page = String::new();
    agent()
        .get(PAGE)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|_| UNAVAILABLE)?
        .into_reader()
        .take(2 << 20)
        .read_to_string(&mut page)
        .map_err(|_| UNAVAILABLE)?;
    let (folder, cipher) = folder_link(&page).ok_or(UNAVAILABLE)?;
    let list = api(folder, json!({"a":"f","c":1,"ca":1,"r":1}))?;
    Ok(list["f"]
        .as_array()
        .ok_or(UNAVAILABLE)?
        .iter()
        .filter_map(|node| entry(folder, &cipher, node))
        .collect())
}

pub(super) fn latest(id: &str) -> Result<Release, String> {
    let restored = id == "zh-restored";
    let (numbers, patch) = listing()?
        .into_iter()
        .filter_map(|(name, patch)| Some((version(&name, restored)?, patch)))
        .max_by(|a, b| a.0.cmp(&b.0))
        .ok_or(UNAVAILABLE)?;
    let v = numbers
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(".");
    let edition = if restored { "Restored" } else { "Basic" };
    Ok(Release {
        id: "zh".into(),
        tag: format!("{edition} v{v}"),
        size: patch.size,
        source: Source::Chinese(patch),
    })
}

impl Patch {
    fn url(&self) -> Result<String, String> {
        let reply = api(&self.folder, json!({"a":"g","g":1,"ssl":2,"n":self.handle}))?;
        let url = reply["g"].as_str().ok_or(UNAVAILABLE)?;
        let parsed = url::Url::parse(url).map_err(|_| UNAVAILABLE)?;
        let host = parsed.host_str().ok_or(UNAVAILABLE)?;
        if !url.starts_with("https://")
            || !(host.ends_with(".mega.co.nz") || host.ends_with(".mega.nz"))
            || reply["s"].as_u64() != Some(self.size)
        {
            return Err(UNAVAILABLE.into());
        }
        Ok(url.into())
    }

    pub(super) fn download(&self, to: &Path, progress: &dyn Fn(f64)) -> Result<(), String> {
        crate::home::ensure_space(to, self.size)?;
        let file = std::fs::File::create(to).map_err(|e| e.to_string())?;
        self.transfer(file, progress)
    }

    fn transfer(&self, writer: impl Write, progress: &dyn Fn(f64)) -> Result<(), String> {
        let url = self.url()?;
        let resp = ureq::AgentBuilder::new()
            .redirects(0)
            .timeout_connect(std::time::Duration::from_secs(15))
            .timeout_read(std::time::Duration::from_secs(30))
            .build()
            .get(&url)
            .set("User-Agent", USER_AGENT)
            .call()
            .map_err(|_| UNAVAILABLE)?;
        if resp.status() != 200 {
            return Err(UNAVAILABLE.into());
        }
        self.stream(resp.into_reader(), writer, progress)
    }

    // Check the same bytes that go into the temporary ZIP, before unpacking any of them.
    fn stream(
        &self,
        mut input: impl Read,
        mut out: impl Write,
        progress: &dyn Fn(f64),
    ) -> Result<(), String> {
        let mut iv = [0; 16];
        iv[..8].copy_from_slice(&self.nonce);
        let mut ctr = ctr::Ctr128BE::<Aes128>::new(&self.key.into(), &iv.into());
        let aes = Aes128::new(&self.key.into());
        iv[8..].copy_from_slice(&self.nonce);
        let mut file_mac = [0u8; 16];
        let mut data = vec![0; 1 << 20];
        let mut done = 0;
        let mut chunk = 0;
        while done < self.size {
            // MEGA authenticates 128 KiB, then 256 KiB, increasing up to 1 MiB per chunk.
            chunk = (chunk + (128 << 10)).min(1 << 20);
            let n = (self.size - done).min(chunk) as usize;
            input.read_exact(&mut data[..n]).map_err(|_| DAMAGED)?;
            ctr.apply_keystream(&mut data[..n]);
            let mut mac = iv;
            for block in data[..n].chunks(16) {
                for (a, b) in mac.iter_mut().zip(block) {
                    *a ^= b;
                }
                aes.encrypt_block((&mut mac).into());
            }
            for (a, b) in file_mac.iter_mut().zip(mac) {
                *a ^= b;
            }
            aes.encrypt_block((&mut file_mac).into());
            out.write_all(&data[..n]).map_err(|e| e.to_string())?;
            done += n as u64;
            progress(done as f64 / self.size as f64);
        }
        let got: [u8; 8] = std::array::from_fn(|i| {
            let j = i + (i / 4) * 4;
            file_mac[j] ^ file_mac[j + 4]
        });
        if got != self.mac || input.read(&mut [0]).map_err(|_| DAMAGED)? != 0 {
            return Err(DAMAGED.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_only_the_selected_edition() {
        assert_eq!(
            version("patch_atmos基础版v1.2.zip", false),
            Some(vec![1, 2])
        );
        assert_eq!(version("patch_atmos还原版v1.2.zip", true), Some(vec![1, 2]));
        assert!(version("patch_atmos还原版v1.2.zip", false).is_none());
        assert!(version("patch_yuzu基础版v1.2.zip", false).is_none());
        assert!(version("patch_atmos基础版v1.2.zip.exe", false).is_none());
        assert!(
            version("patch_atmos基础版v1.10.zip", false)
                > version("patch_atmos基础版v1.9.zip", false)
        );
    }

    #[test]
    fn verifies_the_bytes_written_across_a_chunk_boundary() {
        // Independent megajs fixture: 131085 identical bytes, key and nonce 0..24.
        let patch = Patch {
            folder: String::new(),
            handle: String::new(),
            size: 131085,
            key: std::array::from_fn(|i| i as u8),
            nonce: std::array::from_fn(|i| 16 + i as u8),
            mac: [0x0c, 0x58, 0x28, 0xc5, 0x22, 0x95, 0xca, 0x20],
        };
        let plain = vec![42; patch.size as usize];
        let mut bytes = plain.clone();
        let mut iv = [0; 16];
        iv[..8].copy_from_slice(&patch.nonce);
        ctr::Ctr128BE::<Aes128>::new(&patch.key.into(), &iv.into()).apply_keystream(&mut bytes);
        let mut out = Vec::new();
        patch.stream(&bytes[..], &mut out, &|_| {}).unwrap();
        assert_eq!(out, plain);
        bytes[2] ^= 1;
        assert!(patch.stream(&bytes[..], std::io::sink(), &|_| {}).is_err());
        assert!(patch
            .stream(&bytes[..12], std::io::sink(), &|_| {})
            .is_err());
    }

    #[test]
    #[ignore = "streams the public instructions image to a sink, without downloading a patch"]
    fn live_transfer() {
        let (_, image) = listing()
            .unwrap()
            .into_iter()
            .find(|(name, file)| name == "下载前必看.jpg" && file.size < 10 << 20)
            .unwrap();
        image.transfer(std::io::sink(), &|_| {}).unwrap();
    }

    #[test]
    #[ignore = "queries SNSTeam and MEGA metadata only"]
    fn live_patch_metadata() {
        for id in ["zh", "zh-restored"] {
            let r = latest(id).unwrap();
            assert_eq!(r.id, "zh");
            assert!(r.size > 0);
            let Source::Chinese(patch) = r.source else {
                panic!()
            };
            patch.url().unwrap();
            println!("{}: {} bytes", r.tag, r.size);
        }
    }
}
