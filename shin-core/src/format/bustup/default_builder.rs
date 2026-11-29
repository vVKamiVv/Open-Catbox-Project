use bitvec::bitbox;
use image::RgbaImage;
use indexmap::IndexMap;

use crate::format::{
    bustup::{
        BustupBlockPromise, BustupBlockPromiseToken, BustupBuilder, BustupId, BustupSkeleton,
    },
    picture::{PicBlock, draw_block},
};

pub struct DefaultBustupBuilder;

/// Whether each part's texture is tidied: the pixels outside what the game draws cleared (what `sdu` writes), or
/// kept as stored (to rebuild a part exactly, as a mod's sprite does)
#[derive(Debug, Clone, Copy)]
pub struct Tidy(pub bool);

impl BustupBuilder for DefaultBustupBuilder {
    type Args = Tidy;
    type Skeleton<'a> = BustupSkeleton<'a>;
    type BlockType = PicBlock;
    type Output = Bustup;

    fn new<'a>(_args: &Self::Args, skeleton: BustupSkeleton<'a>) -> Self::Skeleton<'a> {
        skeleton
    }

    fn new_block(
        args: &Self::Args,
        _data_offset: u32,
        mut block: PicBlock,
    ) -> anyhow::Result<Self::BlockType> {
        if args.0 {
            cleanup_unused_areas(&mut block);
        }
        Ok(block)
    }

    fn build(
        _args: &Self::Args,
        skeleton: Self::Skeleton<'_>,
        token: BustupBlockPromiseToken<PicBlock>,
    ) -> anyhow::Result<Self::Output> {
        let mut base_image = RgbaImage::new(
            skeleton.effective_width as u32,
            skeleton.effective_height as u32,
        );

        let lower_block = |block: BustupBlockPromise| block.get(&token).clone();

        for block in skeleton.base_blocks {
            let block = lower_block(block);

            draw_block(&mut base_image, &block, 0, 0, true);
        }

        let mut expressions = IndexMap::new();
        for (name, expression) in skeleton.expressions {
            let face1 = expression.face1.map(lower_block);
            let face2 = expression.face2.map(lower_block);
            let mouths = expression
                .mouth_blocks
                .into_iter()
                .map(lower_block)
                .collect();
            let eyes = expression.eye_blocks.into_iter().map(lower_block).collect();

            expressions.insert(
                name,
                BustupExpression {
                    face1,
                    face2,
                    mouths,
                    eyes,
                },
            );
        }

        Ok(Bustup {
            base_image,
            origin: (skeleton.origin_x, skeleton.origin_y),
            bustup_id: skeleton.bustup_id,
            expressions,
        })
    }
}

pub struct Bustup {
    pub base_image: RgbaImage,
    pub origin: (i16, i16),
    pub bustup_id: BustupId,
    pub expressions: IndexMap<String, BustupExpression>,
}

pub struct BustupExpression {
    pub face1: Option<PicBlock>,
    pub face2: Option<PicBlock>,
    pub mouths: Vec<PicBlock>,
    pub eyes: Vec<PicBlock>,
}

fn cleanup_unused_areas(block: &mut PicBlock) {
    let mut bitbox = bitbox![0u32; block.data.width() as usize * block.data.height() as usize];
    let coord_to_index = |x: u32, y: u32| (y * block.data.width() + x) as usize;
    for vertex in block
        .opaque_rects
        .iter()
        .chain(block.transparent_rects.iter())
    {
        // the texels the game draws: a rect's `from` is texel `from + 1`, inside the one-pixel border
        // (`picture::draw_block`)
        let clamp_y = |y: u16| std::cmp::min(y, block.data.height() as u16);
        let clamp_x = |x: u16| std::cmp::min(x, block.data.width() as u16);
        for y in clamp_y(vertex.from_y + 1)..clamp_y(vertex.to_y + 1) {
            for x in clamp_x(vertex.from_x + 1)..clamp_x(vertex.to_x + 1) {
                bitbox.set(coord_to_index(x as u32, y as u32), true);
            }
        }
    }

    for (pixel, mask) in block.data.pixels_mut().zip(bitbox) {
        if !mask {
            *pixel = image::Rgba([0, 0, 0, 0]);
        }
    }
}
