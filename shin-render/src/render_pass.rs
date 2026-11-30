use glam::{vec3, vec4};
use shin_primitives::color::{FloatColor4, UnormColor};
use shin_render_shader_types::{
    buffer::VertexSource,
    texture::{DepthStencilTarget, TextureSamplerStore, TextureTarget, TextureTargetKind},
    uniforms::{
        BlurUniformParams, ClearUniformParams, EffectUniformParams, FillUniformParams,
        FontBorderUniformParams, FontUniformParams, LayerUniformParams, MaskUniformParams,
        MovieUniformParams, SpriteUniformParams, WiperDefaultUniformParams, WiperMaskUniformParams,
    },
    vertices::PosVertex,
};
use shin_render_shaders::{
    Blur, BlurBindings, Button, ButtonBindings, Clear, ClearBindings, Dissolve, DissolveBindings,
    Fill, FillBindings, Font, FontBindings, FontBorder, FontBorderBindings, Layer, LayerBindings,
    Mask, MaskBindings, Mosaic, MosaicBindings, Movie, MovieAlpha, MovieAlphaBindings,
    MovieBindings, Raster, RasterBindings, Ripple, RippleBindings, Shader, Sprite, SpriteBindings,
    TapEffect, TapEffectBindings,
    WiperDefault, WiperDefaultBindings, WiperGlass, WiperGlassBindings, WiperMask,
    WiperMaskBindings, WiperWhirl, WiperWhirlBindings,
};

use crate::{
    ColorBlendType, CullFace, DepthFunction, DepthState, DepthStencilState, DrawPrimitive,
    RenderProgramWithArguments, RenderRequest, RenderRequestBuilder, StencilFunction,
    StencilOperation, StencilPipelineState, StencilState,
    dynamic_buffer::DynamicBuffer,
    pipelines::{PipelineStorage, PipelineStorageKey},
};

pub struct RenderPass<'pipelines, 'dynbuffer, 'sampler, 'device, 'encoder> {
    pipeline_storage: &'pipelines mut PipelineStorage,
    dynamic_buffer: &'dynbuffer mut DynamicBuffer,
    sampler_store: &'sampler TextureSamplerStore,
    target_kind: TextureTargetKind,
    has_depth_stencil: bool,
    device: &'device wgpu::Device,
    pass: wgpu::RenderPass<'encoder>,
    /// Where the picture sits in the target (x, y, width, height), as the window's 16:9 area; scissor rects follow it
    viewport: Option<(f32, f32, f32, f32)>,
    /// The target's size: scissor rects are kept inside it
    target_size: (u32, u32),
}

impl<'pipelines, 'dynbuffer, 'sampler, 'device, 'encoder>
    RenderPass<'pipelines, 'dynbuffer, 'sampler, 'device, 'encoder>
{
    pub fn new(
        pipeline_storage: &'pipelines mut PipelineStorage,
        dynamic_buffer: &'dynbuffer mut DynamicBuffer,
        sampler_store: &'sampler TextureSamplerStore,
        device: &'device wgpu::Device,
        encoder: &'encoder mut wgpu::CommandEncoder,
        target_color: TextureTarget,
        target_depth_stencil: Option<DepthStencilTarget>,
        viewport: Option<(f32, f32, f32, f32)>,
        label: &str,
    ) -> Self {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_color.view,
                resolve_target: None,
                ops: wgpu::Operations {
                    // NOTE: using `Load` here can have some perf implications
                    // however, this is needed for ghosting effect to work (maybe there's something else)
                    // TODO: add a parameter determining whether to clear the texture or not
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: target_depth_stencil.map(|target_depth_stencil| {
                wgpu::RenderPassDepthStencilAttachment {
                    view: target_depth_stencil.view,
                    depth_ops: Some(wgpu::Operations {
                        // NOTE: potential incompatibility, shin _might_ not perform a clear when changing a render target
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: Some(wgpu::Operations {
                        // NOTE: potential incompatibility, shin _might_ not perform a clear when changing a render target
                        load: wgpu::LoadOp::Clear(0),
                        store: wgpu::StoreOp::Store,
                    }),
                }
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });

        if let Some((x, y, width, height)) = viewport {
            pass.set_viewport(x, y, width, height, 0.0, 1.0);
        }

        Self {
            pipeline_storage,
            dynamic_buffer,
            sampler_store,
            target_kind: target_color.kind,
            has_depth_stencil: target_depth_stencil.is_some(),
            device,
            pass,
            viewport,
            target_size: target_color.size,
        }
    }

    pub fn push_debug(&mut self, label: &str) {
        self.pass.push_debug_group(label)
    }

    pub fn pop_debug(&mut self) {
        self.pass.pop_debug_group()
    }

    fn run_impl<S: Shader>(
        &mut self,
        key: PipelineStorageKey,
        bindings: S::Bindings<'_>,
        vertices: VertexSource<S::Vertex>,
    ) {
        self.pipeline_storage.get::<S>(key).render(
            self.device,
            self.dynamic_buffer,
            self.sampler_store,
            &mut self.pass,
            bindings,
            vertices,
        )
    }

    #[tracing::instrument(skip_all, fields(shader = ?request.program.get_shader_name()))]
    pub fn run(&mut self, request: RenderRequest) {
        let pass = &mut self.pass;

        let RenderRequest {
            depth_stencil,
            color_blend_type,
            cull_faces,
            primitive,
            program,
        } = request;

        let (depth_stencil, stencil_reference) = depth_stencil.into_pipeline_parts();

        let key = PipelineStorageKey {
            target_kind: self.target_kind,
            draw_primitive: primitive,
            cull_face: cull_faces,
            blend_type: color_blend_type,
            depth_stencil: self.has_depth_stencil.then_some(depth_stencil),
        };
        pass.set_stencil_reference(stencil_reference as u32);

        match program {
            RenderProgramWithArguments::Clear { vertices, color } => self.run_impl::<Clear>(
                key,
                ClearBindings {
                    params: &ClearUniformParams { color },
                },
                vertices,
            ),
            RenderProgramWithArguments::Fill {
                vertices,
                transform,
            } => self.run_impl::<Fill>(
                key,
                FillBindings {
                    params: &FillUniformParams { transform },
                },
                vertices,
            ),
            RenderProgramWithArguments::Sprite {
                vertices,
                sprite,
                transform,
            } => self.run_impl::<Sprite>(
                key,
                SpriteBindings {
                    params: &SpriteUniformParams { transform },
                    sprite,
                },
                vertices,
            ),
            RenderProgramWithArguments::Font {
                vertices,
                glyph,
                transform,
                color1,
                color2,
            } => self.run_impl::<Font>(
                key,
                FontBindings {
                    params: &FontUniformParams {
                        transform,
                        color1,
                        color2,
                    },
                    glyph,
                },
                vertices,
            ),
            RenderProgramWithArguments::FontBorder {
                vertices,
                glyph,
                transform,
                distances,
                color,
            } => self.run_impl::<FontBorder>(
                key,
                FontBorderBindings {
                    params: &FontBorderUniformParams {
                        transform,
                        // [Vec2; 8] -> [Vec4; 4]
                        dist: bytemuck::cast(distances),
                        color,
                    },
                    glyph,
                },
                vertices,
            ),

            RenderProgramWithArguments::Layer {
                output_kind,
                fragment_shader,
                vertices,
                texture,
                transform,
                color_multiplier,
                fragment_shader_param,
            } => self.run_impl::<Layer>(
                key,
                LayerBindings {
                    params: &LayerUniformParams {
                        transform,
                        color: color_multiplier,
                        fragment_param: fragment_shader_param,
                        output_type: output_kind as u32,
                        fragment_operation: fragment_shader as u32,
                    },
                    texture,
                },
                vertices,
            ),
            RenderProgramWithArguments::Mask {
                fragment_shader,
                vertices,
                texture,
                mask,
                transform,
                color_multiplier,
                fragment_shader_param,
                minmax,
            } => self.run_impl::<Mask>(
                key,
                MaskBindings {
                    params: &MaskUniformParams {
                        transform,
                        color: color_multiplier,
                        fragment_param: fragment_shader_param,
                        minmax: minmax.extend(0.0).extend(0.0),
                        fragment_operation: fragment_shader as u32,
                    },
                    texture,
                    mask,
                },
                vertices,
            ),
            RenderProgramWithArguments::Movie {
                vertices,
                texture_luma,
                texture_chroma,
                transform,
                color_bias,
                color_transform,
                color,
                split,
            } => self.run_impl::<Movie>(
                key,
                MovieBindings {
                    params: &MovieUniformParams {
                        transform,
                        color_bias,
                        color_transform,
                        color,
                        split,
                    },
                    luma: texture_luma,
                    chroma: texture_chroma,
                },
                vertices,
            ),

            RenderProgramWithArguments::MovieAlpha {
                vertices,
                texture_luma,
                texture_chroma,
                transform,
                color_bias,
                color_transform,
                color,
                split,
            } => self.run_impl::<MovieAlpha>(
                key,
                MovieAlphaBindings {
                    params: &MovieUniformParams {
                        transform,
                        color_bias,
                        color_transform,
                        color,
                        split,
                    },
                    luma: texture_luma,
                    chroma: texture_chroma,
                },
                vertices,
            ),

            RenderProgramWithArguments::WiperDefault {
                vertices,
                texture_source,
                texture_target,
                transform,
                alpha,
            } => self.run_impl::<WiperDefault>(
                key,
                WiperDefaultBindings {
                    params: &WiperDefaultUniformParams {
                        transform,
                        alpha: vec4(alpha, 0.0, 0.0, 0.0),
                    },
                    source: texture_source,
                    target: texture_target,
                },
                vertices,
            ),

            RenderProgramWithArguments::WiperWhirl {
                vertices,
                texture_source,
                texture_target,
                transform,
                params,
            } => self.run_impl::<WiperWhirl>(
                key,
                WiperWhirlBindings {
                    // reuses the default wiper's uniform layout; `alpha` carries all four whirl parameters
                    params: &WiperDefaultUniformParams {
                        transform,
                        alpha: params,
                    },
                    source: texture_source,
                    target: texture_target,
                },
                vertices,
            ),

            RenderProgramWithArguments::WiperMask {
                vertices,
                texture_source,
                texture_target,
                texture_mask,
                transform,
                minmax,
            } => self.run_impl::<WiperMask>(
                key,
                WiperMaskBindings {
                    params: &WiperMaskUniformParams {
                        transform,
                        minmax: minmax.extend(0.0).extend(0.0),
                    },
                    source: texture_source,
                    target: texture_target,
                    mask: texture_mask,
                },
                vertices,
            ),

            RenderProgramWithArguments::WiperGlass {
                vertices,
                texture_source,
                transform,
                params,
            } => self.run_impl::<WiperGlass>(
                key,
                WiperGlassBindings {
                    // reuses the default wiper's uniform layout; `alpha` carries (alpha, flash, 0, 0)
                    params: &WiperDefaultUniformParams {
                        transform,
                        alpha: params,
                    },
                    source: texture_source,
                },
                vertices,
            ),

            RenderProgramWithArguments::Dissolve {
                vertices,
                texture,
                mask,
                transform,
            } => self.run_impl::<Dissolve>(
                key,
                DissolveBindings {
                    params: &SpriteUniformParams { transform },
                    source: texture,
                    mask,
                },
                vertices,
            ),

            RenderProgramWithArguments::Blur {
                vertices,
                texture,
                transform,
                offsets,
                weights,
            } => self.run_impl::<Blur>(
                key,
                BlurBindings {
                    params: &BlurUniformParams {
                        transform,
                        offsets,
                        weights,
                    },
                    source: texture,
                },
                vertices,
            ),

            RenderProgramWithArguments::Ripple {
                vertices,
                texture,
                transform,
                params,
            } => self.run_impl::<Ripple>(
                key,
                RippleBindings {
                    // reuses the default wiper's uniform layout; `alpha` carries the ripple parameters
                    params: &WiperDefaultUniformParams {
                        transform,
                        alpha: params,
                    },
                    source: texture,
                },
                vertices,
            ),
            RenderProgramWithArguments::TapEffect {
                vertices,
                scene,
                transform,
                params,
            } => self.run_impl::<TapEffect>(
                key,
                TapEffectBindings {
                    params: &EffectUniformParams {
                        transform,
                        params: [params, glam::Vec4::ZERO],
                    },
                    scene,
                },
                vertices,
            ),
            RenderProgramWithArguments::Mosaic {
                vertices,
                texture,
                transform,
                params,
            } => self.run_impl::<Mosaic>(
                key,
                MosaicBindings {
                    params: &EffectUniformParams { transform, params },
                    source: texture,
                },
                vertices,
            ),
            RenderProgramWithArguments::Raster {
                vertices,
                texture,
                transform,
                params,
            } => self.run_impl::<Raster>(
                key,
                RasterBindings {
                    params: &EffectUniformParams { transform, params },
                    source: texture,
                },
                vertices,
            ),
            RenderProgramWithArguments::Button {
                vertices,
                texture,
                transform,
                flash1,
                flash2,
            } => self.run_impl::<Button>(
                key,
                ButtonBindings {
                    params: &EffectUniformParams {
                        transform,
                        params: [flash1, flash2],
                    },
                    source: texture,
                },
                vertices,
            ),
            _ => todo!(),
        }
    }

    /// Limits drawing to a rect of the target, in its pixels (x, y, width, height); `None` lifts the limit, given
    /// the target's size. With a viewport, the rect is within the viewport, as the drawing is: the scissor itself is
    /// in the attachment's pixels, so it is moved and scaled to match.
    pub fn set_scissor(&mut self, rect: Option<(u32, u32, u32, u32)>, target_size: (u32, u32)) {
        let (x, y, width, height) = rect.unwrap_or((0, 0, target_size.0, target_size.1));
        let (x, y, width, height) = match self.viewport {
            Some((vx, vy, vw, vh)) => {
                let (sx, sy) = (vw / target_size.0 as f32, vh / target_size.1 as f32);
                let (x0, y0) = ((vx + x as f32 * sx).round(), (vy + y as f32 * sy).round());
                let (x1, y1) = (
                    (vx + (x + width) as f32 * sx).round(),
                    (vy + (y + height) as f32 * sy).round(),
                );
                (x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32)
            }
            None => (x, y, width, height),
        };
        // a rect from a size that is not the target's yet (a screen drawn before it saw a resize) would be a fatal
        // validation error: it is kept inside the target, and is right again from the next frame
        let (tw, th) = self.target_size;
        let (x, y) = (x.min(tw), y.min(th));
        self.pass
            .set_scissor_rect(x, y, width.min(tw - x), height.min(th - y));
    }

    #[tracing::instrument(skip_all)]
    pub fn clear(&mut self, color: Option<UnormColor>, stencil: Option<u8>, depth: Option<f32>) {
        let z = match depth {
            Some(z) => z + z - 1.0,
            None => 1.0,
        };
        // draw a single full-screen triangle
        // https://stackoverflow.com/questions/2588875/whats-the-best-way-to-draw-a-fullscreen-quad-in-opengl-3-2
        let vertices = &[
            PosVertex {
                position: vec3(-1.0, -1.0, z),
            },
            PosVertex {
                position: vec3(3.0, -1.0, z),
            },
            PosVertex {
                position: vec3(-1.0, 3.0, z),
            },
        ];
        let color_param = match color {
            Some(color) => FloatColor4::from_unorm(color),
            None => FloatColor4::BLACK,
        };
        let stencil_param = stencil.unwrap_or(1);
        let stencil_operation = if stencil.is_some() {
            StencilOperation::Replace
        } else {
            StencilOperation::Keep
        };

        self.push_debug(&format!("clear[{:?}, {:?}, {:?}]", color, stencil, depth));
        self.run(
            RenderRequestBuilder::new()
                .color_blend_type(if color.is_some() {
                    ColorBlendType::Opaque
                } else {
                    ColorBlendType::NoColor
                })
                .depth_stencil(DepthStencilState {
                    depth: DepthState {
                        function: DepthFunction::Always,
                        write_enable: depth.is_some(),
                    },
                    stencil: StencilState {
                        pipeline: StencilPipelineState {
                            function: StencilFunction::Always,
                            stencil_fail_operation: stencil_operation,
                            depth_fail_operation: stencil_operation,
                            pass_operation: stencil_operation,
                            ..Default::default()
                        },
                        stencil_reference: stencil_param,
                    },
                })
                .cull_faces(CullFace::None)
                .build(
                    RenderProgramWithArguments::Clear {
                        vertices: VertexSource::VertexData { vertices },
                        color: color_param,
                    },
                    DrawPrimitive::Triangles,
                ),
        );
        self.pop_debug();
    }
}
