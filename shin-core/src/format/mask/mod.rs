//! Support for MSK format, storing 8-bit grayscale mask textures

use std::borrow::Cow;

use anyhow::{Context, Result, ensure};
use binrw::{BinRead, BinWrite};
use image::{GrayImage, Luma};
use itertools::Itertools;

/// More rects than a mask of [`super::picture::MAX_PIXELS`] could have (one per 4x4 block)
const MAX_RECTS: u32 = (super::picture::MAX_PIXELS / 16) as u32;

#[derive(BinRead, BinWrite)]
#[brw(little, magic = b"MSK4")]
struct MskHeader {
    #[br(assert(version == 1))]
    #[bw(assert(*version == 1))]
    pub version: u32,
    pub file_size: u32,
    pub mask_id: u32,
    pub width: u16,
    pub height: u16,
    pub data_offset: u32,
    pub data_size: u32,
    pub vertices_data: u32,
    pub vertices_size: u32,
}

pub struct MaskTexture {
    pub id: u32,
    pub regions: RegionData,
    pub texels: GrayImage,
}

fn read_texels(texels_data: &[u8], width: u32, height: u32) -> Result<GrayImage> {
    super::picture::check_size(width, height)?;
    let mut source = std::io::Cursor::new(texels_data);
    let source = &mut source;

    let compressed_size = u32::read_le(source)? as usize;

    let data = &source.get_ref()[(source.position() as usize)..];

    let stride = ((width + 0xf) & 0xfffffff0) as usize;
    let decompressed_size = stride * height as usize;

    let data = if compressed_size != 0 {
        // need to decompress...
        let mut out_buffer = Vec::with_capacity(decompressed_size);
        let compressed = data
            .get(..compressed_size)
            .context("Compressed mask out of its section")?;
        super::lz77::decompress::<12>(compressed, &mut out_buffer);

        ensure!(
            out_buffer.len() == decompressed_size,
            "Mask decompressed to {} bytes, expected {decompressed_size}",
            out_buffer.len()
        );

        Cow::Owned(out_buffer)
    } else {
        ensure!(
            data.len() == decompressed_size,
            "Mask has {} bytes, expected {decompressed_size}",
            data.len()
        );
        Cow::Borrowed(data)
    };

    let mut result = GrayImage::new(width, height);
    // no columns (and a zero stride below)
    if stride == 0 {
        return Ok(result);
    }

    for (row_data, result_row) in data.chunks_exact(stride).zip_eq(result.rows_mut()) {
        for (src, dst) in row_data
            .iter()
            .copied()
            .take(width as usize)
            .zip_eq(result_row)
        {
            *dst = Luma([src]);
        }
    }

    Ok(result)
}

#[derive(BinRead, BinWrite, Debug, Copy, Clone)]
#[br(little)]
pub struct MaskRect {
    pub from_x: u16,
    pub from_y: u16,
    pub to_x: u16,
    pub to_y: u16,
}

#[derive(BinRead, BinWrite, Debug, Copy, Clone)]
#[br(little)]
pub struct MaskRegionInfo {
    pub rect_count: u32,
    /// Area in 4x4 blocks
    pub region_area: u32,
}

#[derive(BinRead, Debug, Clone)]
pub struct RegionData {
    pub black_regions: MaskRegionInfo,
    pub white_regions: MaskRegionInfo,
    // a broken file's counts would wrap the sum below, or ask for billions of rects
    #[br(assert(
        black_regions.rect_count.checked_add(white_regions.rect_count)
            .and_then(|n| n.checked_add(transparent_regions.rect_count))
            .is_some_and(|n| n <= MAX_RECTS),
        "The mask has more than {MAX_RECTS} rects"
    ))]
    pub transparent_regions: MaskRegionInfo,
    #[br(count = black_regions.rect_count + white_regions.rect_count + transparent_regions.rect_count)]
    pub rects: Vec<MaskRect>,
}

fn read_regions(vertices_data: &[u8]) -> Result<RegionData> {
    let mut source = std::io::Cursor::new(vertices_data);

    let vertex_data = RegionData::read_le(&mut source)?;

    Ok(vertex_data)
}

pub fn read_mask(source: &[u8]) -> Result<MaskTexture> {
    let mut source = std::io::Cursor::new(source);
    let source = &mut source;

    let header = MskHeader::read(source)?;

    let section = |offset: u32, size: u32| {
        source
            .get_ref()
            .get(offset as usize..)
            .and_then(|data| data.get(..size as usize))
            .context("Mask section out of the file")
    };
    let data = section(header.data_offset, header.data_size)?;
    let vertices_data = section(header.vertices_data, header.vertices_size)?;

    let regions = read_regions(vertices_data)?;
    let texels = read_texels(data, header.width as u32, header.height as u32)?;

    Ok(MaskTexture {
        id: header.mask_id,
        regions,
        texels,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn texels_cut_short_are_errors() {
        // 2x1: one row of 16 bytes (the stride), uncompressed
        let mut data = 0u32.to_le_bytes().to_vec();
        data.extend([7; 16]);
        let texels = super::read_texels(&data, 2, 1).unwrap();
        assert_eq!(texels.get_pixel(1, 0).0, [7]);
        assert!(super::read_texels(&data[..10], 2, 1).is_err());
        // a compressed size past the data
        let mut data = 100u32.to_le_bytes().to_vec();
        data.extend([0; 4]);
        assert!(super::read_texels(&data, 2, 1).is_err());
        // a size past the limit is refused before anything is reserved
        assert!(super::read_texels(&data, 65535, 65535).is_err());
    }

    #[test]
    fn rect_counts_that_wrap_are_errors() {
        // black 0xFFFFFFFF + white 1 + transparent 0 wraps to 0 as a u32
        let mut data = Vec::new();
        for count in [u32::MAX, 1, 0] {
            data.extend(count.to_le_bytes());
            data.extend(0u32.to_le_bytes());
        }
        assert!(super::read_regions(&data).is_err());
        // one rect, as stated
        let mut data = Vec::new();
        for count in [1u32, 0, 0] {
            data.extend(count.to_le_bytes());
            data.extend(0u32.to_le_bytes());
        }
        data.extend([0, 0, 0, 0, 4, 0, 4, 0]);
        assert_eq!(super::read_regions(&data).unwrap().rects.len(), 1);
    }
}
