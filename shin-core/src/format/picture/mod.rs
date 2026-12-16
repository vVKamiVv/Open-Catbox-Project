//! Support for decoding PIC format used by the game
//!
//! The picture format splits the picture in blocks that are first separately transformed by using a dictionary or a differential encoding and an optional lz77 compression on top.
//!
//! It also stores a list of transparent and opaque rectangular regions of each block, allowing for a more efficient two-pass rendering.

use std::{borrow::Cow, collections::BTreeMap, io};

use anyhow::{Context, Result, bail, ensure};
use binrw::{Endian, prelude::*};
use bitflags::bitflags;
use bytemuck::{Pod, Zeroable};
use image::{ImageBuffer, RgbaImage};
use itertools::Itertools;
use parking_lot::Mutex;
use rayon::prelude::*;

/// The most pixels a picture, texture or mask may have: twice the game's largest (an ending scroll, 1920x30660). A
/// broken file's header must not make the game reserve gigabytes before its data is checked.
pub const MAX_PIXELS: u64 = 128 << 20;

/// Refuses an image of more than [`MAX_PIXELS`]
pub fn check_size(width: u32, height: u32) -> Result<()> {
    ensure!(
        width as u64 * height as u64 <= MAX_PIXELS,
        "A {width}x{height} image is larger than {MAX_PIXELS} pixels"
    );
    Ok(())
}

#[derive(BinRead, BinWrite, Debug)]
#[brw(little, magic = b"PIC4")]
struct PicHeader {
    version: u32,
    file_size: u32,
    origin_x: i16,
    origin_y: i16,
    effective_width: u16,
    effective_height: u16,
    /// Some sort of flags. Varying bit (1 << 0) seen in files, the game has code to handle the (1 << 1) bit somehow
    field_20: u32,
    block_count: u32,
    picture_id: u32,
    /// Scale in units of 1/4096
    scale: u32,
}

#[derive(BinRead, BinWrite, Debug)]
#[brw(little)]
struct PicBlockDesc {
    x: u16,
    y: u16,
    // from the beginning of the pic file
    offset: u32,
    size: u32,
}

bitflags! {
    #[derive(PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Clone, Copy)]
    struct CompressionFlags: u16 {
        // ShinDataUtil has inverted bits...
        // ("Separate alpha" and "differential encoding")
        // the actual values strored in the file are inverted so I decided to invert them in this bitfield too
        const USE_INLINE_ALPHA = 0b00000001;
        const USE_DICT_ENCODING = 0b00000010;
    }
}

impl BinRead for CompressionFlags {
    type Args<'a> = ();

    fn read_options<R: io::Read + io::Seek>(
        reader: &mut R,
        endian: Endian,
        _: (),
    ) -> BinResult<Self> {
        let flags = u16::read_options(reader, endian, ())?;
        CompressionFlags::from_bits(flags).ok_or_else(|| {
            binrw::Error::Io(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Invalid compression flags: {}", flags),
            ))
        })
    }
}
impl BinWrite for CompressionFlags {
    type Args<'a> = ();

    fn write_options<W: io::Write + io::Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        _: (),
    ) -> BinResult<()> {
        self.bits().write_options(writer, endian, ())
    }
}

#[derive(BinRead, BinWrite, Debug)]
#[br(little)]
struct PicBlockHeader {
    compression_flags: CompressionFlags,
    opaque_rect_count: u16,
    transparent_rect_count: u16,
    /// specifies amount of padding before (possibly compressed) data in 2-byte words
    padding_before_data: u16,
    offset_x: u16,
    offset_y: u16,
    width: u16,
    height: u16,
    compressed_size: u32,
}

impl PicBlockHeader {
    pub fn use_inline_alpha(&self) -> bool {
        self.compression_flags
            .contains(CompressionFlags::USE_INLINE_ALPHA)
    }
    pub fn use_dict_encoding(&self) -> bool {
        self.compression_flags
            .contains(CompressionFlags::USE_DICT_ENCODING)
    }
}

#[derive(BinRead, BinWrite, Debug, Copy, Clone)]
#[br(little)]
pub struct PicBlockRect {
    pub from_x: u16,
    pub from_y: u16,
    pub to_x: u16,
    pub to_y: u16,
}

#[derive(Zeroable, Pod, Copy, Clone, Default, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct Rgba8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl From<Rgba8> for image::Rgba<u8> {
    #[inline(always)]
    fn from(v: Rgba8) -> Self {
        Self([v.r, v.g, v.b, v.a])
    }
}

pub trait PictureBuilder: Send {
    type Args;
    type Output: Send;

    fn new(
        args: Self::Args,
        effective_width: u32,
        effective_height: u32,
        origin_x: i32,
        origin_y: i32,
        picture_id: u32,
    ) -> Self;

    fn add_block(
        &mut self,
        data_offset: u32,
        positions: Vec<(u32, u32)>,
        block: PicBlock,
    ) -> Result<()>;

    fn build(self) -> Result<Self::Output>;
}

#[derive(Debug, Clone)]
pub struct PicBlock {
    pub offset_x: u32,
    pub offset_y: u32,
    pub opaque_rects: Vec<PicBlockRect>,
    pub transparent_rects: Vec<PicBlockRect>,
    pub data: RgbaImage,
}

impl PicBlock {
    pub fn new(
        offset_x: u32,
        offset_y: u32,
        width: u32,
        height: u32,
        opaque_rects: Vec<PicBlockRect>,
        transparent_rects: Vec<PicBlockRect>,
    ) -> Self {
        Self {
            offset_x,
            offset_y,
            opaque_rects,
            transparent_rects,
            data: ImageBuffer::new(width, height),
        }
    }

    pub fn empty() -> Self {
        Self {
            offset_x: 0,
            offset_y: 0,
            opaque_rects: Vec::new(),
            transparent_rects: Vec::new(),
            data: ImageBuffer::new(0, 0),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.data.width() == 0 && self.data.height() == 0
    }
}

pub struct SimpleMergedPicture {
    pub image: RgbaImage,
    pub origin_x: i32,
    pub origin_y: i32,
    pub picture_id: u32,
}

impl PictureBuilder for SimpleMergedPicture {
    type Args = ();
    type Output = SimpleMergedPicture;

    fn new(
        _: (),
        effective_width: u32,
        effective_height: u32,
        origin_x: i32,
        origin_y: i32,
        picture_id: u32,
    ) -> Self {
        SimpleMergedPicture {
            image: RgbaImage::new(effective_width, effective_height),
            origin_x,
            origin_y,
            picture_id,
        }
    }

    fn add_block(
        &mut self,
        _data_offset: u32,
        positions: Vec<(u32, u32)>,
        block: PicBlock,
    ) -> Result<()> {
        for &(x, y) in &positions {
            draw_block(&mut self.image, &block, x as i64, y as i64, false);
        }

        Ok(())
    }

    fn build(self) -> Result<Self::Output> {
        Ok(self)
    }
}

pub struct SimplePicture {
    pub blocks: Vec<(Vec<(u32, u32)>, PicBlock)>,
    pub effective_width: u32,
    pub effective_height: u32,
    pub origin_x: i32,
    pub origin_y: i32,
    pub picture_id: u32,
}

impl PictureBuilder for SimplePicture {
    type Args = ();
    type Output = SimplePicture;

    fn new(
        _: (),
        effective_width: u32,
        effective_height: u32,
        origin_x: i32,
        origin_y: i32,
        picture_id: u32,
    ) -> Self {
        Self {
            blocks: vec![],
            effective_width,
            effective_height,
            origin_x,
            origin_y,
            picture_id,
        }
    }

    fn add_block(
        &mut self,
        _data_offset: u32,
        positions: Vec<(u32, u32)>,
        block: PicBlock,
    ) -> Result<()> {
        self.blocks.push((positions, block));
        Ok(())
    }

    fn build(self) -> Result<Self::Output> {
        Ok(self)
    }
}

fn decode_dict(
    image: &mut RgbaImage,
    dict: &[Rgba8; 0x100],
    encoded_data: &[u8],
    alpha_data: Option<&[u8]>,
    width: usize,
    stride: usize,
) {
    if let Some(alpha_data) = alpha_data {
        assert_eq!(alpha_data.len(), encoded_data.len());

        for ((row, alpha_row), dest_row) in encoded_data
            .chunks(stride)
            .zip(alpha_data.chunks(stride))
            .zip_eq(image.rows_mut())
        {
            for ((index, alpha), dest_pixel) in row[..width]
                .iter()
                .cloned()
                .zip(alpha_row[..width].iter().cloned())
                .zip_eq(dest_row)
            {
                let mut val = dict[index as usize];
                val.a = alpha;
                *dest_pixel = val.into();
            }
        }
    } else {
        for (row, dest_row) in encoded_data.chunks(stride).zip_eq(image.rows_mut()) {
            for (index, dest_pixel) in row[..width].iter().cloned().zip_eq(dest_row) {
                *dest_pixel = dict[index as usize].into();
            }
        }
    }
}

/// Row 0 is stored as plain RGBA; every following row stores per-channel deltas from the row above (wrapping).
fn decode_differential(image: &mut RgbaImage, data: &[u8], width: usize, stride: usize) {
    let row_len = width * 4;
    let height = image.height() as usize;
    let out: &mut [u8] = image;
    for (y, src) in data[..stride * height].chunks_exact(stride).enumerate() {
        let (done, rest) = out.split_at_mut(y * row_len);
        let dst = &mut rest[..row_len];
        if y == 0 {
            dst.copy_from_slice(&src[..row_len]);
        } else {
            let above = &done[(y - 1) * row_len..];
            for ((d, &s), &a) in dst.iter_mut().zip(&src[..row_len]).zip(above) {
                *d = a.wrapping_add(s);
            }
        }
    }
}

pub fn read_texture(
    data: &[u8],
    compressed_size: usize,
    target_image: &mut RgbaImage,
    use_dict_encoding: bool,
    use_inline_alpha: bool,
) -> Result<()> {
    let width = target_image.width();
    let height = target_image.height();
    // nothing to draw (and a zero stride below)
    if width == 0 || height == 0 {
        return Ok(());
    }

    // TODO: maybe replace this bit alignment magic with easier to understand operations?
    let differential_stride = ((width * 4 + 0xf) & 0xfffffff0) as usize;
    let dictionary_stride = ((width + 3) & 0xfffffffc) as usize;

    let decompressed_size = if use_dict_encoding {
        let mut out_size = dictionary_stride * height as usize;
        if !use_inline_alpha {
            out_size *= 2;
        }
        out_size += 0x400; // for the dictionary
        out_size
    } else {
        differential_stride * height as usize
    };
    let data = if compressed_size != 0 {
        // need to decompress...
        let mut out_buffer = Vec::with_capacity(decompressed_size);
        let compressed = data
            .get(..compressed_size)
            .context("Compressed texture out of its block")?;
        super::lz77::decompress::<12>(compressed, &mut out_buffer);

        ensure!(
            decompressed_size == out_buffer.len(),
            "Texture decompressed to {} bytes, expected {decompressed_size}",
            out_buffer.len()
        );

        Cow::Owned(out_buffer)
    } else {
        Cow::Borrowed(
            data.get(..decompressed_size)
                .context("Texture out of its block")?,
        )
    };

    if use_dict_encoding {
        let stride = dictionary_stride;
        let dictionary = &data[..0x400];
        let encoded_data = &data[0x400..0x400 + stride * height as usize];
        let alpha_data = if !use_inline_alpha {
            Some(&data[0x400 + stride * height as usize..])
        } else {
            None
        };

        let dictionary = bytemuck::pod_read_unaligned::<[Rgba8; 0x100]>(dictionary);

        if !use_inline_alpha {
            debug_assert!(
                dictionary
                    .iter()
                    // if we have inline alpha we can't have any transparent pixels
                    // (the second case is for empty dictionary entries, where all the components are 0)
                    .all(|v| v.a == 0xff || v == &Rgba8::default())
            );
        }

        decode_dict(
            target_image,
            &dictionary,
            encoded_data,
            alpha_data,
            width as usize,
            stride,
        )
    } else {
        decode_differential(target_image, &data, width as usize, differential_stride)
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn differential_rows_add_to_row_above() {
        // 2x2 image, stride padded to 16 bytes; row 1 has deltas including a wrap-around (0x01 - 0x02)
        let mut data = vec![0u8; 32];
        data[..8].copy_from_slice(&[0x10, 0x20, 0x30, 0xff, 0x01, 0x02, 0x03, 0xff]);
        data[16..24].copy_from_slice(&[0x01, 0x00, 0xff, 0x00, 0xfe, 0x00, 0x00, 0x00]);
        let mut image = RgbaImage::new(2, 2);
        read_texture(&data, 0, &mut image, false, true).unwrap();
        // data cut short or decompressing to the wrong size is an error, not a panic
        assert!(read_texture(&data[..31], 0, &mut image, false, true).is_err());
        assert!(read_texture(&[0x00, 1, 2], 3, &mut image, false, true).is_err());
        assert!(read_texture(&data, 64, &mut image, true, false).is_err());
        assert_eq!(image.get_pixel(0, 0).0, [0x10, 0x20, 0x30, 0xff]);
        assert_eq!(image.get_pixel(1, 0).0, [0x01, 0x02, 0x03, 0xff]);
        assert_eq!(image.get_pixel(0, 1).0, [0x11, 0x20, 0x2f, 0xff]);
        assert_eq!(image.get_pixel(1, 1).0, [0xff, 0x02, 0x03, 0xff]);
    }

    #[test]
    fn the_games_largest_pictures_fit_the_limit() {
        // the ending scrolls and the widest picture (`eve_last1`)
        assert!(check_size(1920, 30660).is_ok());
        assert!(check_size(15650, 1080).is_ok());
        assert!(check_size(65535, 65535).is_err());
    }

    #[test]
    fn a_block_too_large_is_refused_before_it_is_allocated() {
        // flags, no rects, no padding, at 0,0, 65535x65535 (17 GB of pixels), nothing compressed
        let mut header = [0u8; 20];
        header[12..16].copy_from_slice(&[0xff; 4]);
        assert!(
            read_picture_block(&header)
                .unwrap_err()
                .to_string()
                .contains("larger than")
        );
    }
}

/// Read a picture block from the data
///
/// If the block data is an empty slice, the function will return an empry image block
/// (this is used in some bustups)
pub fn read_picture_block(block_data: &[u8]) -> Result<PicBlock> {
    use io::Seek;

    if block_data.is_empty() {
        // the game actually supports "empty" picture blocks...
        // handle them specially, since they are not really structured the same way
        return Ok(PicBlock::empty());
    }

    let mut reader = io::Cursor::new(block_data);
    let header: PicBlockHeader = reader.read_le().context("Reading block header")?;

    let opaque_rects = (0..header.opaque_rect_count)
        .map(|_| reader.read_le())
        .collect::<BinResult<Vec<PicBlockRect>>>()?;
    let transparent_rects = (0..header.transparent_rect_count)
        .map(|_| reader.read_le())
        .collect::<BinResult<Vec<PicBlockRect>>>()?;

    // skip padding
    reader.seek(io::SeekFrom::Current(header.padding_before_data as i64 * 2))?;

    let width = header.width as u32;
    let height = header.height as u32;
    check_size(width, height)?;

    let mut block = PicBlock::new(
        header.offset_x as u32,
        header.offset_y as u32,
        width,
        height,
        opaque_rects,
        transparent_rects,
    );

    read_texture(
        block_data
            .get(reader.position() as usize..)
            .context("Block padding past its end")?,
        header.compressed_size as usize,
        &mut block.data,
        header.use_dict_encoding(),
        header.use_inline_alpha(),
    )?;

    Ok(block)
}

/// Draws `block` as the game does: each rect's pixels, taken from inside the texture's one-pixel border, at `(x, y)`
/// plus the block's offset (`shin/src/asset/picture.rs`, `GpuPictureBlock::new`, maps a rect's `from` to texel
/// `from + 1`). `blend` mixes by alpha (a sprite's face over its base) instead of replacing.
pub fn draw_block(image: &mut RgbaImage, block: &PicBlock, x: i64, y: i64, blend: bool) {
    use image::Pixel as _;
    let (width, height) = block.data.dimensions();
    // a block with rects but no texture has no pixels to take
    if width == 0 || height == 0 {
        return;
    }
    for rect in block.opaque_rects.iter().chain(&block.transparent_rects) {
        for py in rect.from_y as u32..rect.to_y as u32 {
            for px in rect.from_x as u32..rect.to_x as u32 {
                let tx = x + (block.offset_x + px) as i64;
                let ty = y + (block.offset_y + py) as i64;
                if tx < 0 || ty < 0 || tx >= image.width() as i64 || ty >= image.height() as i64 {
                    continue;
                }
                let source = *block
                    .data
                    .get_pixel((px + 1).min(width - 1), (py + 1).min(height - 1));
                let target = image.get_pixel_mut(tx as u32, ty as u32);
                if blend {
                    target.blend(&source);
                } else {
                    *target = source;
                }
            }
        }
    }
}

/// Port-only (`research/docs/modkit.md`, step 2): a whole image, such as a mod's PNG, cut into blocks as the game's
/// own pictures are, each with where its inside starts. Each block's texture has a one-pixel border repeating the
/// neighbouring pixels (the game samples half a pixel into it at a block's right and bottom edges), its rect covers
/// the inside; a block with any transparency is drawn blended, the rest opaque.
pub fn image_blocks(image: &RgbaImage) -> Vec<((u32, u32), PicBlock)> {
    // the inside of a block, so a texture is 1024 square with its border
    const TILE: u32 = 1022;
    let (width, height) = image.dimensions();
    let mut blocks = Vec::new();
    for y0 in (0..height).step_by(TILE as usize) {
        for x0 in (0..width).step_by(TILE as usize) {
            let (w, h) = (TILE.min(width - x0), TILE.min(height - y0));
            let data = RgbaImage::from_fn(w + 2, h + 2, |dx, dy| {
                let x = (x0 + dx).saturating_sub(1).min(width - 1);
                let y = (y0 + dy).saturating_sub(1).min(height - 1);
                *image.get_pixel(x, y)
            });
            let rect = PicBlockRect {
                from_x: 0,
                from_y: 0,
                to_x: w as u16,
                to_y: h as u16,
            };
            let opaque =
                (y0..y0 + h).all(|y| (x0..x0 + w).all(|x| image.get_pixel(x, y)[3] == 255));
            let (opaque_rects, transparent_rects) = if opaque {
                (vec![rect], vec![])
            } else {
                (vec![], vec![rect])
            };
            blocks.push((
                (x0, y0),
                PicBlock {
                    offset_x: 0,
                    offset_y: 0,
                    opaque_rects,
                    transparent_rects,
                    data,
                },
            ));
        }
    }
    blocks
}

/// A picture from a whole image (see [`image_blocks`]), each block drawn at its position
pub fn picture_from_image<B: PictureBuilder>(
    args: B::Args,
    image: &RgbaImage,
    origin_x: i32,
    origin_y: i32,
) -> Result<B::Output> {
    let (width, height) = image.dimensions();
    let mut builder = B::new(args, width, height, origin_x, origin_y, 0);
    for (index, (position, block)) in image_blocks(image).into_iter().enumerate() {
        builder.add_block(index as u32, vec![position], block)?;
    }
    builder.build()
}

#[derive(Debug, Copy, Clone)]
pub struct PictureHeaderInfo {
    pub origin_x: i16,
    pub origin_y: i16,
    pub effective_width: u16,
    pub effective_height: u16,
    pub block_count: u32,
    pub picture_id: u32,
}

pub fn read_picture_header(source: &[u8]) -> Result<PictureHeaderInfo> {
    let mut source = io::Cursor::new(source);
    let header: PicHeader = BinRead::read(&mut source)?;

    if header.version != 3 {
        bail!("Unsupported picture format version {}", header.version);
    }

    if header.file_size != source.get_ref().len() as u32 {
        bail!("File size mismatch");
    }

    if !matches!(header.field_20, 0..=3) {
        bail!("Unknown field_20 value {}", header.field_20);
    }

    if header.scale != 4096 {
        bail!("Unsupported scale value {}/4096", header.scale);
    }

    Ok(PictureHeaderInfo {
        origin_x: header.origin_x,
        origin_y: header.origin_y,
        effective_width: header.effective_width,
        effective_height: header.effective_height,
        block_count: header.block_count,
        picture_id: header.picture_id,
    })
}

/// Reads and decodes a picture.
///
/// NOTE: this will spawn rayon tasks and block waiting for them. If you don't want blocking wrap it with [`shin_tasks::compute::spawn`].
pub fn read_picture<B: PictureBuilder>(source: &[u8], builder_args: B::Args) -> Result<B::Output> {
    let mut source = io::Cursor::new(source);
    let header: PicHeader = BinRead::read(&mut source)?;

    if header.version != 3 {
        bail!("Unsupported picture format version {}", header.version);
    }

    if header.file_size != source.get_ref().len() as u32 {
        bail!("File size mismatch");
    }

    if !matches!(header.field_20, 0..=3) {
        bail!("Unknown field_20 value {}", header.field_20);
    }

    if header.scale != 4096 {
        bail!("Unsupported scale value {}/4096", header.scale);
    }
    check_size(
        header.effective_width as u32,
        header.effective_height as u32,
    )?;

    let mut blocks = BTreeMap::new();
    for _ in 0..header.block_count {
        let block_desc: PicBlockDesc = BinRead::read(&mut source)?;
        let block_data = source
            .get_ref()
            .get(block_desc.offset as usize..)
            .and_then(|data| data.get(..block_desc.size as usize))
            .context("Picture block out of the file")?;
        let (positions, _) = blocks
            .entry(block_desc.offset)
            .or_insert_with(|| (Vec::new(), block_data));
        positions.push((block_desc.x as u32, block_desc.y as u32));
    }

    let builder = B::new(
        builder_args,
        header.effective_width as u32,
        header.effective_height as u32,
        header.origin_x as i32,
        header.origin_y as i32,
        header.picture_id,
    );

    // TODO: in bustups we collect blocks into a vector, while here we call builder methods directly from rayon tasks
    // We should decide which is better, because the inconsistency is killing me
    let builder = Mutex::new(builder);
    blocks
        .into_par_iter()
        .map(|(data_offset, (pos, data))| (data_offset, pos, read_picture_block(data)))
        .try_for_each(|(data_offset, pos, block)| {
            builder.lock().add_block(data_offset, pos, block?)
        })?;

    let builder = builder.into_inner();

    builder.build()
}

#[cfg(test)]
mod from_image_tests {
    use super::*;

    #[test]
    fn blocks_hold_the_image_with_a_border_and_cover_it() {
        // 2100 x 30: three blocks across, the last one transparent
        let image = RgbaImage::from_fn(2100, 30, |x, y| {
            image::Rgba([
                (x % 251) as u8,
                y as u8,
                7,
                if x >= 2050 { 128 } else { 255 },
            ])
        });
        let picture = picture_from_image::<SimplePicture>((), &image, 1050, 15).unwrap();
        assert_eq!(
            (picture.effective_width, picture.effective_height),
            (2100, 30)
        );
        assert_eq!((picture.origin_x, picture.origin_y), (1050, 15));
        assert_eq!(picture.blocks.len(), 3);
        let mut covered = 0;
        for (positions, block) in &picture.blocks {
            let (x0, y0) = positions[0];
            let rect = block
                .opaque_rects
                .iter()
                .chain(&block.transparent_rects)
                .next()
                .unwrap();
            let (w, h) = (rect.to_x as u32, rect.to_y as u32);
            assert_eq!(block.data.dimensions(), (w + 2, h + 2));
            for y in 0..h {
                for x in 0..w {
                    assert_eq!(
                        block.data.get_pixel(x + 1, y + 1),
                        image.get_pixel(x0 + x, y0 + y)
                    );
                }
            }
            // the border repeats the neighbours (or the edge)
            assert_eq!(
                block.data.get_pixel(0, 1),
                image.get_pixel(x0.saturating_sub(1), y0)
            );
            assert_eq!(block.transparent_rects.len(), usize::from(x0 + w > 2050));
            covered += w * h;
        }
        assert_eq!(covered, 2100 * 30);
    }
}
