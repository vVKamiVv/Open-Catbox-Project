use std::{collections::BTreeMap, sync::Arc};

use anyhow::Result;
use glam::{Vec2, vec2};
use shin_core::format::picture::{
    PicBlock, PicBlockRect, PictureBuilder, picture_from_image, read_picture_header,
};
use shin_render::{
    gpu_texture::GpuTexture,
    shaders::types::{
        buffer::{Buffer, OwnedIndexBuffer, OwnedVertexBuffer},
        vertices::PosTexVertex,
    },
};

use crate::asset::system::{Asset, AssetDataAccessor, AssetLoadContext};

pub struct GpuPictureBlock {
    pub vertex_buffer: OwnedVertexBuffer<PosTexVertex>,
    pub index_buffer: OwnedIndexBuffer,
    pub opaque_rect_count: usize,
    pub transparent_rect_count: usize,
    pub texture: GpuTexture,
}

impl GpuPictureBlock {
    pub const VERTICES_PER_RECT: usize = 4;
    pub const INDICES_PER_RECT: usize = 6;

    pub fn new(context: GpuTextureBuilderContext, block: PicBlock, label: &str) -> Self {
        let rect_count = block.opaque_rects.len() + block.transparent_rects.len();

        let mut vertex_buffer = Vec::with_capacity(rect_count * Self::VERTICES_PER_RECT);
        let mut index_buffer = Vec::with_capacity(rect_count * Self::INDICES_PER_RECT);

        let offset_x = block.offset_x as f32;
        let offset_y = block.offset_y as f32;

        let width = block.data.width() as f32;
        let height = block.data.height() as f32;

        let mut emit_rect = |PicBlockRect {
                                 from_x,
                                 from_y,
                                 to_x,
                                 to_y,
                             }: PicBlockRect| {
            let from_x = from_x as f32;
            let to_x = to_x as f32;
            let from_y = from_y as f32;
            let to_y = to_y as f32;

            let x_left = (offset_x + from_x, (from_x + 1.0) / width);
            let x_right = (offset_x + to_x + 0.5, (to_x + 0.5 + 1.0) / width);
            let y_top = (offset_y + from_y, (from_y + 1.0) / height);
            let y_bottom = (offset_y + to_y + 0.5, (to_y + 0.5 + 1.0) / height);

            let vertices: [_; Self::VERTICES_PER_RECT] = [
                (x_left, y_top),
                (x_right, y_top),
                (x_left, y_bottom),
                (x_right, y_bottom),
            ];

            let index_base = vertex_buffer.len() as u16;
            let indices: [u16; Self::INDICES_PER_RECT] = [0, 1, 2, 3, 2, 1].map(|i| index_base + i);

            vertex_buffer.extend(vertices.map(|((px, tx), (py, ty))| PosTexVertex {
                position: vec2(px, py),
                texture_position: vec2(tx, ty),
            }));
            index_buffer.extend(indices);
        };

        block.opaque_rects.iter().cloned().for_each(&mut emit_rect);
        block
            .transparent_rects
            .iter()
            .cloned()
            .for_each(&mut emit_rect);

        let vertex_buffer = Buffer::allocate_vertex(
            context.wgpu_device,
            &vertex_buffer,
            Some(&format!("{}/vertex", label)),
        );
        let index_buffer = Buffer::allocate_index(
            context.wgpu_device,
            &index_buffer,
            Some(&format!("{}/index", label)),
        );

        // wgpu refuses an empty texture: a block with no pixels (a broken mod's picture, with no rects to draw) gets
        // one transparent texel
        let empty = image::RgbaImage::new(1, 1);
        let data = if block.data.width() == 0 || block.data.height() == 0 {
            &empty
        } else {
            &block.data
        };
        let texture = GpuTexture::new_static_from_rgba_image(
            context.wgpu_device,
            context.wgpu_queue,
            Some(label),
            data,
        );

        GpuPictureBlock {
            vertex_buffer,
            index_buffer,
            opaque_rect_count: block.opaque_rects.len(),
            transparent_rect_count: block.transparent_rects.len(),
            texture,
        }
    }
}

#[derive(Copy, Clone)]
pub struct GpuTextureBuilderContext<'a> {
    pub wgpu_device: &'a wgpu::Device,
    pub wgpu_queue: &'a wgpu::Queue,
}

struct GpuPictureBuilder<'a> {
    context: GpuTextureBuilderContext<'a>,
    label: String,
    effective_width: u32,
    effective_height: u32,
    origin_x: i32,
    origin_y: i32,
    blocks: BTreeMap<u32, (Vec<Vec2>, GpuPictureBlock)>,
}

impl<'a> PictureBuilder for GpuPictureBuilder<'a> {
    type Args = (GpuTextureBuilderContext<'a>, String);
    type Output = Picture;

    fn new(
        (context, label): Self::Args,
        effective_width: u32,
        effective_height: u32,
        origin_x: i32,
        origin_y: i32,
        _picture_id: u32,
    ) -> Self {
        GpuPictureBuilder {
            context,
            label,
            effective_width,
            effective_height,
            origin_x,
            origin_y,
            blocks: BTreeMap::new(),
        }
    }

    fn add_block(
        &mut self,
        data_offset: u32,
        positions: Vec<(u32, u32)>,
        block: PicBlock,
    ) -> Result<()> {
        let block = GpuPictureBlock::new(
            self.context,
            block,
            &format!("{}/{}", self.label, data_offset),
        );
        let positions = positions
            .into_iter()
            .map(|(x, y)| vec2(x as f32, y as f32))
            .collect::<Vec<_>>();

        assert!(
            self.blocks
                .insert(data_offset, (positions, block))
                .is_none()
        );

        Ok(())
    }

    fn build(self) -> Result<Self::Output> {
        let Self {
            context: _,
            label,
            effective_width,
            effective_height,
            origin_x,
            origin_y,
            blocks,
        } = self;
        Ok(Picture {
            label,
            effective_width,
            effective_height,
            origin_x,
            origin_y,
            blocks,
        })
    }
}

/// A Picture, uploaded to GPU on demand (because doing it in the asset loading context is awkward)
pub struct Picture {
    #[expect(unused)] // labels are nice for debugging
    pub label: String,
    pub effective_width: u32,
    pub effective_height: u32,
    pub origin_x: i32,
    pub origin_y: i32,
    pub blocks: BTreeMap<u32, (Vec<Vec2>, GpuPictureBlock)>,
}

impl Asset for Picture {
    type Args = ();

    async fn load(
        context: &Arc<AssetLoadContext>,
        _args: (),
        name: &str,
        data: AssetDataAccessor,
    ) -> Result<Self> {
        let label = format!("Pic[{}]", name);
        let bytes = data.read_all().await;

        if is_png(&bytes) {
            // a mod's PNG standing in for the game's picture: placed as the game's was when it is the same size,
            // else around its centre
            let original = match data.replaced() {
                Some(original) => read_picture_header(&original.read_all().await).ok(),
                None => None,
            };
            let context = context.clone();
            return shin_tasks::compute::spawn(move || {
                let image = decode_png(&bytes)?;
                let (width, height) = image.dimensions();
                let (origin_x, origin_y) = original
                    .filter(|o| {
                        (o.effective_width as u32, o.effective_height as u32) == (width, height)
                    })
                    .map_or((width as i32 / 2, height as i32 / 2), |o| {
                        (o.origin_x as i32, o.origin_y as i32)
                    });
                picture_from_image::<GpuPictureBuilder>(
                    (
                        GpuTextureBuilderContext {
                            wgpu_device: &context.wgpu_device,
                            wgpu_queue: &context.wgpu_queue,
                        },
                        label,
                    ),
                    &image,
                    origin_x,
                    origin_y,
                )
            })
            .await;
        }
        let data = bytes;

        // TODO: lookup if there's already a picture with this ID in the cache
        // Not sure if it makes sense to do so though: we are already caching pictures by their name
        // I don't think it's possible to have two pictures with the same ID but different names (why would they do it?)

        // Move the read_picture to compute task pool since it spawns rayon tasks
        let context = context.clone();
        shin_tasks::compute::spawn(move || {
            shin_core::format::picture::read_picture::<GpuPictureBuilder>(
                &data,
                (
                    GpuTextureBuilderContext {
                        wgpu_device: &context.wgpu_device,
                        wgpu_queue: &context.wgpu_queue,
                    },
                    label,
                ),
            )
        })
        .await
    }
}

/// A PNG file (a mod's picture, `research/docs/modkit.md`, step 2) rather than a `.pic`
pub fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
}

/// A mod's PNG (a picture, a texture, a sprite part), decoded; one larger than the game reads
/// ([`shin_core::format::picture::MAX_PIXELS`]) is refused before it is decoded
pub fn decode_png(bytes: &[u8]) -> Result<image::RgbaImage> {
    use shin_core::format::picture::{MAX_PIXELS, check_size};
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(u16::MAX as u32);
    limits.max_image_height = Some(u16::MAX as u32);
    // 8 bytes a pixel: a 16-bit RGBA PNG is decoded at that size before it becomes 8-bit
    limits.max_alloc = Some(MAX_PIXELS * 8);
    reader.limits(limits);
    let image = reader.decode()?.to_rgba8();
    check_size(image.width(), image.height())?;
    Ok(image)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_png_past_the_size_limit_is_refused() {
        let png = |width| {
            let mut bytes = Vec::new();
            image::RgbaImage::new(width, 1)
                .write_to(
                    &mut std::io::Cursor::new(&mut bytes),
                    image::ImageFormat::Png,
                )
                .unwrap();
            bytes
        };
        assert_eq!(super::decode_png(&png(65535)).unwrap().width(), 65535);
        assert!(super::decode_png(&png(65536)).is_err());
    }
}
