use std::{ops::Range, sync::Arc};

use pi_assets::mgr::AssetMgr;
use pi_map::smallvecmap::SmallVecMap;

use pi_render::{
    asset::{TAssetKeyU64, ASSET_SIZE_FOR_UNKOWN},
    components::view::target_alloc::{SafeAtlasAllocator, TargetType},
    renderer::{
        draw_obj::{DrawBindGroup, DrawBindGroups, DrawObj},
        pipeline::DepthStencilState,
    },
    rhi::{
        asset::RenderRes,
        bind_group::BindGroup,
        device::RenderDevice,
        pipeline::RenderPipeline,
        sampler::{EAddressMode, EAnisotropyClamp, EFilterMode, SamplerDesc},
        RenderQueue,
    },
};
use pi_share::Share;

use crate::{effect::*, material::tools::load_shader, temprory_render_target::PostprocessTexture};

use super::{
    base::{KeyPostprocessPipeline, TImageEffect},
    ImageEffectResource,
};

pub struct EffectBlurGauss {}
impl EffectBlurGauss {
    pub fn ready(
        param: &BlurGaussRenderer,
        resources: &super::base::SingleImageEffectResource,
        device: &RenderDevice,
        queue: &pi_render::rhi::RenderQueue,
        delta_time: u64,
        dst_size: (u32, u32),
        geo_matrix: &[f32],
        // tex_matrix: (f32, f32, f32, f32),
        alpha: f32,
        depth: f32,
        source: &PostprocessTexture,
        // target: Option<PostprocessTexture>,
        _safeatlas: &SafeAtlasAllocator,
        _target_type: TargetType,
        pipelines: &Share<AssetMgr<RenderRes<RenderPipeline>>>,
        color_state: wgpu::ColorTargetState,
        depth_stencil: Option<DepthStencilState>,
        src_premultiplied: bool,
        dst_premultiply: bool,
    ) -> Option<DrawObj> {
        if let Some(resource) = resources.get(&String::from(Self::KEY)) {
            let bind_group = Self::bind_group(
                device,
                queue,
                param,
                &resource,
                delta_time,
                dst_size,
                geo_matrix,
                source.get_tilloff(),
                alpha,
                depth,
                source,
                false,
                src_premultiplied,
                dst_premultiply,
            );

            // let target = Self::get_target(target, &source, dst_size, safeatlas, target_type);
            // log::info!(">>>>>>>>>> {:?}: {:?} >> {:?}", Self::KEY, source.get_rect(), target.get_rect());

            let mut bindgroups = DrawBindGroups::default();
            bindgroups.insert_group(0, DrawBindGroup::Arc(Arc::new(bind_group)));

            let key_pipeline = KeyPostprocessPipeline {
                key: String::from(Self::KEY),
                depth_stencil,
                color_state,
            };
            let key_pipeline_u64 = key_pipeline.asset_u64();
            let pipeline = if let Some(pipeline) = pipelines.get(&key_pipeline_u64) {
                pipeline
            } else {
                let pipeline_layout =
                    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some(Self::KEY),
                        bind_group_layouts: &[&resource.bindgroup_layout.value()],
                        push_constant_ranges: &[],
                    });
                let pipeline =
                    Self::pipeline(device, &resource.shader, &pipeline_layout, &key_pipeline);
                pipelines
                    .insert(
                        key_pipeline_u64,
                        RenderRes::new(pipeline, ASSET_SIZE_FOR_UNKOWN),
                    )
                    .unwrap()
            };

            let mut draw = DrawObj {
                pipeline: Some(pipeline),
                bindgroups,
                vertices: SmallVecMap::default(),
                instances: Range { start: 0, end: 1 },
                vertex: resources.quad.value_range(),
                indices: None,
            };
            draw.vertices.insert(0, resources.quad.clone());
            Some(draw)
        } else {
            None
        }
    }
}
impl TImageEffect for EffectBlurGauss {
    const SAMPLER_DESC: SamplerDesc = SamplerDesc {
        address_mode_u: EAddressMode::ClampToEdge,
        address_mode_v: EAddressMode::ClampToEdge,
        address_mode_w: EAddressMode::ClampToEdge,
        mag_filter: EFilterMode::Linear,
        min_filter: EFilterMode::Linear,
        mipmap_filter: EFilterMode::Nearest,
        compare: None,
        anisotropy_clamp: EAnisotropyClamp::None,
        border_color: None,
    };
    const KEY: &'static str = "EffectBlurGauss";

    fn shader(device: &RenderDevice) -> crate::material::tools::Shader {
        load_shader(
            device,
            include_str!("../shaders/blur_gauss.vert"),
            include_str!("../shaders/blur_gauss.frag"),
            "blur_gauss",
            "blur_gauss",
        )
    }

    fn bind_group<P: TEffectForBuffer>(
        device: &RenderDevice,
        queue: &RenderQueue,
        param: &P,
        resource: &ImageEffectResource,
        delta_time: u64,
        dst_size: (u32, u32),
        geo_matrix: &[f32],
        tex_matrix: (f32, f32, f32, f32),
        alpha: f32,
        depth: f32,
        source: &PostprocessTexture,
        force_nearest_filter: bool,
        src_premultiplied: bool,
        dst_premultiply: bool,
    ) -> BindGroup {
        let param_buffer = param.buffer(
            delta_time,
            geo_matrix,
            tex_matrix,
            alpha,
            depth,
            device,
            queue,
            (source.width(), source.height()),
            dst_size,
            src_premultiplied,
            dst_premultiply,
        );
        let sampler = if force_nearest_filter {
            &resource.sampler_nearest.0
        } else {
            &resource.sampler.0
        };
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(Self::KEY),
            layout: &resource.bindgroup_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &param_buffer,
                        offset: 0,
                        size: None,
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(source.view()),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        bind_group
    }

    fn pipeline(
        device: &RenderDevice,
        shader: &crate::material::tools::Shader,
        pipeline_layout: &wgpu::PipelineLayout,
        key_pipeline: &KeyPostprocessPipeline,
    ) -> RenderPipeline {
        let base_attributes = vec![wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: 0,
            shader_location: 0,
        }];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(Self::KEY),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader.vs_module,
                entry_point: Some("main"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: 8,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &base_attributes,
                }],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                ..Default::default()
            },
            depth_stencil: key_pipeline.depth_stencil(),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader.fs_module,
                entry_point: Some("main"),
                targets: &[key_pipeline.color_state()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            multiview: None,
            cache: None,
        })
    }
}
