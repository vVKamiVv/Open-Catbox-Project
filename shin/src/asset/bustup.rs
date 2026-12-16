use std::{
    marker::PhantomData,
    sync::{Arc, Weak},
};

use anyhow::{Context, Result, bail};
use bevy_utils::HashMap;
use glam::{Vec2, vec2};
use indexmap::IndexMap;
use once_cell::sync::OnceCell;
use shin_core::format::{
    bustup::{
        BustupBlockId, BustupBlockPromise, BustupBlockPromiseToken, BustupBuilder, BustupId,
        BustupSkeleton,
        default_builder::{Bustup as CpuBustup, DefaultBustupBuilder, Tidy},
        read_bustup,
    },
    picture::{PicBlock, image_blocks},
};

use crate::asset::{
    picture::{GpuPictureBlock, GpuTextureBuilderContext},
    system::{
        Asset, AssetDataAccessor, AssetLoadContext,
        cache::{AssetCache, CacheLoadHandle, CacheLoaderHandle, CacheLookupResult},
    },
};

type BlockCache = AssetCache<BustupBlockId, GpuPictureBlock>;
type BlockCacheLoadHandle = CacheLoadHandle<GpuPictureBlock>;
type BlockCacheLoaderHandle = CacheLoaderHandle<BustupBlockId, GpuPictureBlock>;

#[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
pub struct CharacterId(i32);

impl CharacterId {
    pub fn new(id: i32) -> Self {
        Self(id)
    }
}

struct GpuBustupBuilder<'b> {
    phantom: PhantomData<&'b ()>,
}

struct GpuBustupBuilderArgs<'a> {
    context: GpuTextureBuilderContext<'a>,
    cache: &'a BlockCache,
    label: String,
    expression: String,
    character_id: CharacterId,
    disable_animations: bool,
}

struct GpuBustupSkeleton<'a> {
    pub origin_x: i16,
    pub origin_y: i16,
    pub effective_width: u16,
    pub effective_height: u16,
    pub bustup_id: BustupId,

    pub base_blocks: Vec<GpuBustupBlockPromise<'a>>,
    pub face1: Option<GpuBustupBlockPromise<'a>>,
    pub face2: Option<GpuBustupBlockPromise<'a>>,
    pub mouth_blocks: Vec<GpuBustupBlockPromise<'a>>,
    pub eye_blocks: Vec<GpuBustupBlockPromise<'a>>,
}

enum GpuBustupBlockPromise<'a> {
    Loaded(Arc<GpuPictureBlock>),
    Loading(BlockCacheLoadHandle),
    LoadRequired(BlockCacheLoaderHandle, BustupBlockPromise<'a>),
}

pub struct Bustup {
    pub origin_x: i16,
    pub origin_y: i16,
    pub effective_width: u16,
    pub effective_height: u16,
    pub bustup_id: BustupId,

    pub base_blocks: Vec<Arc<GpuPictureBlock>>,
    pub face1: Option<Arc<GpuPictureBlock>>,
    pub face2: Option<Arc<GpuPictureBlock>>,
    pub mouth_blocks: Vec<Arc<GpuPictureBlock>>,
    pub eye_blocks: Vec<Arc<GpuPictureBlock>>,
}

impl<'a> GpuBustupBlockPromise<'a> {
    pub fn new(cache: &BlockCache, promise: BustupBlockPromise<'a>) -> Self {
        match cache.lookup(promise.get_id()) {
            CacheLookupResult::Loaded(block) => Self::Loaded(block),
            CacheLookupResult::Loading(load_handle) => Self::Loading(load_handle),
            CacheLookupResult::LoadRequired(loader_handle) => {
                Self::LoadRequired(loader_handle, promise)
            }
        }
    }

    pub fn materialize(
        self,
        cache: &BlockCache,
        token: &BustupBlockPromiseToken<Arc<GpuPictureBlock>>,
    ) -> Arc<GpuPictureBlock> {
        match self {
            GpuBustupBlockPromise::Loaded(block) => block,
            GpuBustupBlockPromise::Loading(load_handle) => load_handle.wait(),
            GpuBustupBlockPromise::LoadRequired(loader_handle, promise) => {
                let block = promise.get(token).clone();
                cache.finish_load(loader_handle, block.clone());

                block
            }
        }
    }
}

impl<'b> BustupBuilder for GpuBustupBuilder<'b> {
    type Args = GpuBustupBuilderArgs<'b>;
    type Skeleton<'a> = GpuBustupSkeleton<'a>;
    type BlockType = Arc<GpuPictureBlock>;
    type Output = Bustup;

    fn new<'a>(args: &Self::Args, skeleton: BustupSkeleton<'a>) -> Self::Skeleton<'a> {
        let BustupSkeleton {
            origin_x,
            origin_y,
            effective_width,
            effective_height,
            bustup_id,
            base_blocks,
            mut expressions,
        } = skeleton;

        let lower_block =
            |block: BustupBlockPromise<'a>| GpuBustupBlockPromise::new(args.cache, block);

        let base_blocks = base_blocks.into_iter().map(lower_block).collect::<Vec<_>>();

        let mut face1 = None;
        let mut face2 = None;
        let mut mouth_blocks = Vec::new();
        let mut eye_blocks = Vec::new();

        // `0x7100035350`: an animated bustup leaves the first mouth and the first eyes out (its mouth frames for
        // lip-sync levels 0-2 and its blink frames are the rest, so at rest it shows the second of each); with
        // animations disabled only the first of each is kept
        let frames = |blocks: Vec<BustupBlockPromise<'a>>| {
            let skip = (!args.disable_animations) as usize;
            let take = if args.disable_animations { 1 } else { usize::MAX };
            blocks
                .into_iter()
                .skip(skip)
                .take(take)
                .map(lower_block)
                .collect::<Vec<_>>()
        };

        if let Some(expression) = expressions.swap_remove(&args.expression) {
            face1 = expression.face1.map(lower_block);
            face2 = expression.face2.map(lower_block);
            mouth_blocks = frames(expression.mouth_blocks);
            eye_blocks = frames(expression.eye_blocks);
        }

        GpuBustupSkeleton {
            origin_x,
            origin_y,
            effective_width,
            effective_height,
            bustup_id,
            base_blocks,
            face1,
            face2,
            mouth_blocks,
            eye_blocks,
        }
    }

    fn new_block(args: &Self::Args, data_offset: u32, block: PicBlock) -> Result<Self::BlockType> {
        Ok(Arc::new(GpuPictureBlock::new(
            args.context,
            block,
            &format!("{}/{}", args.label, data_offset),
        )))
    }

    fn build(
        args: &Self::Args,
        skeleton: Self::Skeleton<'_>,
        token: BustupBlockPromiseToken<Self::BlockType>,
    ) -> Result<Self::Output> {
        let GpuBustupSkeleton {
            origin_x,
            origin_y,
            effective_width,
            effective_height,
            bustup_id,
            base_blocks,
            face1,
            face2,
            mouth_blocks,
            eye_blocks,
        } = skeleton;

        let lower_block = |block: GpuBustupBlockPromise| block.materialize(args.cache, &token);

        let base_blocks = base_blocks.into_iter().map(lower_block).collect::<Vec<_>>();
        let face1 = face1.map(|block| lower_block(block));
        let face2 = face2.map(|block| lower_block(block));
        let mouth_blocks = mouth_blocks
            .into_iter()
            .map(lower_block)
            .collect::<Vec<_>>();
        let eye_blocks = eye_blocks.into_iter().map(lower_block).collect::<Vec<_>>();

        Ok(Bustup {
            origin_x,
            origin_y,
            effective_width,
            effective_height,
            bustup_id,
            base_blocks,
            face1,
            face2,
            mouth_blocks,
            eye_blocks,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BustupArgs {
    pub expression: String,
    pub character_id: CharacterId,
    pub disable_animations: bool,
}

impl Asset for Bustup {
    type Args = BustupArgs;

    async fn load(
        context: &Arc<AssetLoadContext>,
        args: BustupArgs,
        name: &str,
        data: AssetDataAccessor,
    ) -> Result<Self> {
        let label = format!("{}[{}]", name, args.expression);
        let context = context.clone();

        // the mods' folders standing in for this sprite (top first), over the game's own file
        let mut folders = Vec::new();
        let mut game = Some(&data);
        while let Some(folder) = game.and_then(|d| d.folder()) {
            folders.push(folder.to_path_buf());
            game = game.and_then(|d| d.replaced());
        }
        let Some(game) = game else {
            bail!("A sprite folder changes the game's sprite of the same name, and there is none");
        };
        let bytes = game.read_all().await;
        shin_tasks::compute::spawn(move || {
            let gpu_args = GpuBustupBuilderArgs {
                context: GpuTextureBuilderContext {
                    wgpu_device: &context.wgpu_device,
                    wgpu_queue: &context.wgpu_queue,
                },
                cache: &context.bustup_cache,
                label: label.clone(),
                expression: args.expression.clone(),
                character_id: args.character_id,
                disable_animations: args.disable_animations,
            };
            let mut bustup = read_bustup::<GpuBustupBuilder>(&bytes, gpu_args)?;

            // a mod's sprite: only the parts it has PNGs for are built again, so the rest stay exactly the game's
            let names: std::collections::HashSet<String> = folders
                .iter()
                .flat_map(|f| std::fs::read_dir(f).into_iter().flatten().flatten())
                .filter_map(|e| e.file_name().into_string().ok())
                .collect();
            let has = |name: &str| names.contains(&format!("{name}.png"));
            let prefix = format!("{}_", args.expression);
            let changes_this_expression = names.iter().any(|n| n.starts_with(&prefix));
            // (the whole sprite is decoded on the CPU for that, so not when nothing here changes)
            if !has("base") && !changes_this_expression {
                return Ok(bustup);
            }
            let sprite = read_sprite(&data)?;
            let gpu = |block: PicBlock, part: &str| {
                Arc::new(GpuPictureBlock::new(
                    GpuTextureBuilderContext {
                        wgpu_device: &context.wgpu_device,
                        wgpu_queue: &context.wgpu_queue,
                    },
                    block,
                    &format!("{label}/{part}"),
                ))
            };
            if has("base") {
                bustup.base_blocks = image_blocks(&sprite.base_image)
                    .into_iter()
                    .enumerate()
                    .map(|(i, ((x, y), mut block))| {
                        block.offset_x = x;
                        block.offset_y = y;
                        gpu(block, &format!("base{i}"))
                    })
                    .collect();
                bustup.effective_width = sprite.base_image.width() as u16;
                bustup.effective_height = sprite.base_image.height() as u16;
            }
            let Some(expression) = sprite.expressions.get(&args.expression) else {
                return Ok(bustup);
            };
            let name = &args.expression;
            for (slot, face, part) in [
                (&mut bustup.face1, &expression.face1, "face1"),
                (&mut bustup.face2, &expression.face2, "face2"),
            ] {
                if let Some(face) = face.as_ref().filter(|_| has(&format!("{name}_{part}"))) {
                    *slot = Some(gpu(face.clone(), part));
                }
            }
            // which of the game's frames each kept one is: as `GpuBustupBuilder::new`, an animated sprite leaves the
            // first out, else only the first is kept
            let frame = |kept: usize| if args.disable_animations { 0 } else { kept + 1 };
            for (slots, blocks, part) in [
                (&mut bustup.mouth_blocks, &expression.mouths, "mouth"),
                (&mut bustup.eye_blocks, &expression.eyes, "eye"),
            ] {
                for (kept, slot) in slots.iter_mut().enumerate() {
                    let index = frame(kept);
                    if let Some(block) = blocks
                        .get(index)
                        .filter(|_| has(&format!("{name}_{part}_{index}")))
                    {
                        *slot = gpu(block.clone(), &format!("{part}{index}"));
                    }
                }
            }
            Ok(bustup)
        })
        .await
    }
}

/// A sprite read whole on the CPU; or a mod's folder of PNGs standing in for it (`research/docs/modkit.md`, step 2),
/// put into the game's sprite of the same name. The PNGs are named as `sdu bustup decode` writes them: `base.png`
/// (the whole base, as the game draws it), `<expression>_face1.png`, `_face2.png`, `_mouth_<n>.png` and
/// `_eye_<n>.png` (each part's texture with its one-pixel border, the same size as the game's; it keeps the part's
/// place and shape)
pub fn read_sprite(data: &AssetDataAccessor) -> Result<CpuBustup> {
    let Some(folder) = data.folder() else {
        return read_bustup::<DefaultBustupBuilder>(&data.read_all_sync(), Tidy(true));
    };
    let original = data
        .replaced()
        .context("A sprite folder changes the game's sprite of the same name, and there is none")?;
    let mut sprite = match original.folder() {
        // a lower mod's folder, over the game's sprite
        Some(_) => read_sprite(original)?,
        // as stored, so a part's pixels the game does not draw (but samples half a pixel into at its edges) stay the
        // game's
        None => read_bustup::<DefaultBustupBuilder>(&original.read_all_sync(), Tidy(false))?,
    };
    let png = |name: &str| -> Result<Option<image::RgbaImage>> {
        // a name from the sprite file (a broken one's) never leads out of the mod's folder
        if name.contains(['/', '\\', ':']) || name.contains("..") {
            return Ok(None);
        }
        let path = folder.join(format!("{name}.png"));
        if !path.is_file() {
            return Ok(None);
        }
        Ok(Some(
            std::fs::read(&path)
                .map_err(anyhow::Error::from)
                .and_then(|bytes| crate::asset::picture::decode_png(&bytes))
                .with_context(|| format!("Reading {}", path.display()))?,
        ))
    };
    let replace = |block: &mut PicBlock, name: &str| -> Result<()> {
        if let Some(image) = png(name)? {
            if image.dimensions() != block.data.dimensions() {
                bail!(
                    "{name}.png is {}x{}; the game's part is {}x{}",
                    image.width(),
                    image.height(),
                    block.data.width(),
                    block.data.height()
                );
            }
            // only what the game draws comes from the PNG (`sdu` clears the rest)
            for rect in block.opaque_rects.iter().chain(&block.transparent_rects) {
                for y in rect.from_y as u32 + 1..rect.to_y as u32 + 1 {
                    for x in rect.from_x as u32 + 1..rect.to_x as u32 + 1 {
                        if x < image.width() && y < image.height() {
                            block.data.put_pixel(x, y, *image.get_pixel(x, y));
                        }
                    }
                }
            }
        }
        Ok(())
    };
    if let Some(base) = png("base")? {
        sprite.base_image = base;
    }
    for (name, expression) in &mut sprite.expressions {
        if let Some(face) = &mut expression.face1 {
            replace(face, &format!("{name}_face1"))?;
        }
        if let Some(face) = &mut expression.face2 {
            replace(face, &format!("{name}_face2"))?;
        }
        for (i, mouth) in expression.mouths.iter_mut().enumerate() {
            replace(mouth, &format!("{name}_mouth_{i}"))?;
        }
        for (i, eye) in expression.eyes.iter_mut().enumerate() {
            replace(eye, &format!("{name}_eye_{i}"))?;
        }
    }
    Ok(sprite)
}
