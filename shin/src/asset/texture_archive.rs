use std::sync::Arc;

use anyhow::{Context, Result};
use shin_core::format::texture_archive::{TextureArchive as Archive, read_texture_archive};
pub use shin_derive::TextureArchive;
use shin_render::gpu_texture::GpuTexture;

use crate::asset::system::{Asset, AssetDataAccessor, AssetLoadContext};

pub trait TextureArchiveBuilder {
    type Output;

    fn new() -> Self;
    fn add_texture(&mut self, name: &str, texture: GpuTexture);
    fn build(self) -> Self::Output;
}

pub trait TextureArchive: Sync + Send + 'static {
    type Builder: TextureArchiveBuilder<Output = Self>;
}

impl<T: TextureArchive> Asset for T {
    type Args = ();

    async fn load(
        context: &Arc<AssetLoadContext>,
        _args: (),
        name: &str,
        data: AssetDataAccessor,
    ) -> Result<Self> {
        let label = format!("TXA[{}]", name);
        let context = context.clone();

        shin_tasks::compute::spawn(move || {
            let archive = read_archive(&data)?;

            let mut builder = T::Builder::new();

            for (tex_name, index) in archive.name_to_index {
                let texture = &archive.textures[index];

                let texture = GpuTexture::new_static_from_rgba_image(
                    &context.wgpu_device,
                    &context.wgpu_queue,
                    Some(&format!("{}/{}", label, tex_name)),
                    texture,
                );

                builder.add_texture(&tex_name, texture);
            }

            Ok(builder.build())
        })
        .await
    }
}

/// Every texture of an archive by name, for archives too large to list in a [`TextureArchive`] struct
pub struct NamedTextures {
    by_name: std::collections::HashMap<String, GpuTexture>,
    /// The names in archive order
    order: Vec<String>,
}

impl NamedTextures {
    /// The texture called `name`; panics when the archive has none, as a missing texture is a bug in the caller
    pub fn get(&self, name: &str) -> &GpuTexture {
        self.by_name
            .get(name)
            .unwrap_or_else(|| panic!("texture archive has no texture {name:?}"))
    }

    /// Whether the archive has a texture called `name` (`0x7100118b00`)
    pub fn contains(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }

    /// The first texture of the archive (`0x7100118ae0` with index 0)
    pub fn first(&self) -> Option<&GpuTexture> {
        self.order.first().map(|name| self.get(name))
    }
}

impl Asset for NamedTextures {
    type Args = ();

    async fn load(
        context: &Arc<AssetLoadContext>,
        _args: (),
        name: &str,
        data: AssetDataAccessor,
    ) -> Result<Self> {
        let label = format!("TXA[{}]", name);
        let context = context.clone();

        shin_tasks::compute::spawn(move || {
            let archive = read_archive(&data)?;
            let mut order = archive.name_to_index.iter().collect::<Vec<_>>();
            order.sort_by_key(|&(_, &index)| index);
            Ok(Self {
                order: order.iter().map(|(name, _)| (*name).clone()).collect(),
                by_name: archive
                    .name_to_index
                    .iter()
                    .map(|(tex_name, &index)| {
                        let texture = GpuTexture::new_static_from_rgba_image(
                            &context.wgpu_device,
                            &context.wgpu_queue,
                            Some(&format!("{}/{}", label, tex_name)),
                            &archive.textures[index],
                        );
                        (tex_name.clone(), texture)
                    })
                    .collect(),
            })
        })
        .await
    }
}

/// Every texture of an archive as an image in memory, for pictures the port composes itself (the character screen's
/// portraits over their card)
pub struct TextureImages {
    pub by_name: std::collections::HashMap<String, image::RgbaImage>,
}

impl Asset for TextureImages {
    type Args = ();

    async fn load(
        _context: &Arc<AssetLoadContext>,
        _args: (),
        _name: &str,
        data: AssetDataAccessor,
    ) -> Result<Self> {
        shin_tasks::compute::spawn(move || {
            let archive = read_archive(&data)?;
            let mut textures = archive.textures.into_iter().map(Some).collect::<Vec<_>>();
            Ok(Self {
                by_name: archive
                    .name_to_index
                    .into_iter()
                    .filter_map(|(name, index)| Some((name, textures[index].take()?)))
                    .collect(),
            })
        })
        .await
    }
}

/// The archive; or a mod's folder of PNGs standing in for it (`research/docs/modkit.md`, step 2), merged over the
/// game's: each `<texture>.png`, named as `sdu texture-archive decode` writes them, replaces the texture of that name
/// (keeping its place, so the engine's lookups by number still find it) or adds one
pub fn read_archive(data: &AssetDataAccessor) -> Result<Archive> {
    let Some(folder) = data.folder() else {
        return read_texture_archive(&data.read_all_sync());
    };
    let mut archive = match data.replaced() {
        Some(original) => read_texture_archive(&original.read_all_sync())?,
        None => Archive {
            textures: Vec::new(),
            name_to_index: Default::default(),
            vindex_to_index: Default::default(),
        },
    };
    for entry in
        std::fs::read_dir(folder).with_context(|| format!("Reading {}", folder.display()))?
    {
        let path = entry?.path();
        let is_png = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("png"));
        let Some(name) = path.file_stem().and_then(|n| n.to_str()).filter(|_| is_png) else {
            continue;
        };
        let image = image::open(&path)
            .with_context(|| format!("Reading {}", path.display()))?
            .to_rgba8();
        let known = archive
            .name_to_index
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|(_, &index)| index);
        match known {
            Some(index) => archive.textures[index] = image,
            None => {
                archive
                    .name_to_index
                    .insert(name.to_string(), archive.textures.len());
                archive.textures.push(image);
            }
        }
    }
    Ok(archive)
}
