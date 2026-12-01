//! Transitions (`shin::Wiper`): what WIPE plays from the snapshot PAGEBACK took to the new page. Umineko's script uses
//! four: the default crossfade (type 0), the mask wipe (1), the whirl (8) and the glass shatter (9). [`timed`] runs a
//! wiper over a fixed time (the original's `TimedWiper`; the app's masked scene fades use it too). The original's six
//! other wipers are never used and not implemented. See `research/docs/engine-internals.md` §7.

mod default;
mod glass;
pub mod mask;
pub mod timed;
mod whirl;

use from_variants::FromVariants;
use shin_core::{
    format::scenario::{
        info::MaskId,
        instruction_elements::{lower_number_array, TypedNumberArray, UntypedNumberArray},
        Scenario,
    },
    time::Ticks,
    vm::command::types::{MaskFlags, MaskParam, WiperType},
};
use shin_derive::RenderClone;
use shin_render::{
    render_pass::RenderPass, shaders::types::texture::TextureSource, RenderRequestBuilder,
};

pub use self::{default::DefaultWiper, glass::GlassWiper};
use crate::{
    asset::{mask::MaskTexture, system::AssetServer},
    update::{AdvUpdatable, AdvUpdateContext},
    wiper::{mask::MaskWiper, whirl::WhirlWiper},
};

pub trait Wiper: AdvUpdatable {
    fn is_running(&self) -> bool;
    fn fast_forward(&mut self);
    fn render(
        &self,
        pass: &mut RenderPass,
        render_request_builder: RenderRequestBuilder,
        texture_target: TextureSource,
        texture_source: TextureSource,
    );
}

#[derive(Debug, RenderClone, FromVariants)]
pub enum AnyWiper {
    Default(DefaultWiper),
    Mask(MaskWiper),
    Whirl(WhirlWiper),
    Glass(GlassWiper),
}

impl AnyWiper {
    pub async fn load(
        asset_server: &AssetServer,
        scenario: &Scenario,
        ty: WiperType,
        duration: Ticks,
        params: UntypedNumberArray,
    ) -> AnyWiper {
        match ty {
            WiperType::Default => AnyWiper::Default(DefaultWiper::new(duration)),
            WiperType::Mask => {
                let (mask_id, param2, flags, _, _, _, _, _): TypedNumberArray<
                    MaskId,
                    MaskParam,
                    MaskFlags,
                > = lower_number_array(params);

                let mask_info = scenario.info_tables().mask_info(mask_id);
                let mask_path = mask_info.path();

                // the original falls back to the default wiper when the mask does not exist
                match asset_server.load::<MaskTexture, _>(&mask_path).await {
                    Ok(mask) => AnyWiper::Mask(MaskWiper::new(duration, mask, param2, flags)),
                    Err(e) => {
                        tracing::warn!(
                            "Mask {mask_path} did not load ({e:?}); crossfading instead"
                        );
                        AnyWiper::Default(DefaultWiper::new(duration))
                    }
                }
            }
            WiperType::Whirl => {
                let (direction, scale_param, ..): TypedNumberArray = lower_number_array(params);
                AnyWiper::Whirl(WhirlWiper::new(duration, direction, scale_param as f32))
            }
            // takes no parameters (`GlassWiperLoader` 0x710011c740 only passes the duration)
            WiperType::Glass => AnyWiper::Glass(GlassWiper::new(duration)),
            ty => {
                // shortcut: the six wipers Umineko never uses crossfade instead, implement one if a script needs it
                tracing::warn!("Wiper {ty:?} is not implemented; crossfading instead ({params:?})");
                AnyWiper::Default(DefaultWiper::new(duration))
            }
        }
    }
}

impl AdvUpdatable for AnyWiper {
    fn update(&mut self, context: &AdvUpdateContext) {
        match self {
            AnyWiper::Default(wiper) => wiper.update(context),
            AnyWiper::Mask(wiper) => wiper.update(context),
            AnyWiper::Whirl(wiper) => wiper.update(context),
            AnyWiper::Glass(wiper) => wiper.update(context),
        }
    }
}

impl Wiper for AnyWiper {
    fn is_running(&self) -> bool {
        match self {
            AnyWiper::Default(wiper) => wiper.is_running(),
            AnyWiper::Mask(wiper) => wiper.is_running(),
            AnyWiper::Whirl(wiper) => wiper.is_running(),
            AnyWiper::Glass(wiper) => wiper.is_running(),
        }
    }

    fn fast_forward(&mut self) {
        match self {
            AnyWiper::Default(wiper) => wiper.fast_forward(),
            AnyWiper::Mask(wiper) => wiper.fast_forward(),
            AnyWiper::Whirl(wiper) => wiper.fast_forward(),
            AnyWiper::Glass(wiper) => wiper.fast_forward(),
        }
    }

    fn render(
        &self,
        pass: &mut RenderPass,
        render_request_builder: RenderRequestBuilder,
        from_texture: TextureSource,
        to_texture: TextureSource,
    ) {
        match self {
            AnyWiper::Default(wiper) => {
                wiper.render(pass, render_request_builder, from_texture, to_texture)
            }
            AnyWiper::Mask(wiper) => {
                wiper.render(pass, render_request_builder, from_texture, to_texture)
            }
            AnyWiper::Whirl(wiper) => {
                wiper.render(pass, render_request_builder, from_texture, to_texture)
            }
            AnyWiper::Glass(wiper) => {
                wiper.render(pass, render_request_builder, from_texture, to_texture)
            }
        }
    }
}
