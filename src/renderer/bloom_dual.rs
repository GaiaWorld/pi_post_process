use pi_assets::mgr::AssetMgr;
use pi_render::{
    components::view::target_alloc::{SafeAtlasAllocator, TargetType},
    renderer::pipeline::DepthStencilState,
    rhi::{asset::RenderRes, device::RenderDevice, pipeline::RenderPipeline, RenderQueue},
};
use pi_share::Share;

use crate::{
    effect::*,
    image_effect::*,
    material::{
        blend::{get_blend_state, EBlend},
        create_default_target, create_target, FORMAT,
    },
    temprory_render_target::PostprocessTexture,
    SimpleRenderExtendsData, IDENTITY_MATRIX,
};

// const ERROR_NOT_GET_FILTER_BRIGHNESS_USED_RT_ID: &str = "NOT_GET_FILTER_BRIGHNESS_USED_RT_ID";
// const ERROR_NOT_GET_RT_BY_FILTER_BRIGHNESS_USED_ID: &str = "NOT_GET_RT_BY_FILTER_BRIGHNESS_USED_ID";

pub fn bloom_dual_render(
    bloom_dual: &BloomDualRenderer,
    renderdevice: &RenderDevice,
    queue: &RenderQueue,
    // encoder: &mut wgpu::CommandEncoder,
    matrix: &[f32],
    _: SimpleRenderExtendsData,
    safeatlas: &SafeAtlasAllocator,
    source: PostprocessTexture,
    draws: &mut Vec<PostProcessDraw>,
    resources: &SingleImageEffectResource,
    pipelines: &Share<AssetMgr<RenderRes<RenderPipeline>>>,
    depth_stencil: Option<DepthStencilState>,
    target_type: TargetType,
    target_format: wgpu::TextureFormat,
    src_premultiplied: bool,
    dst_premultiply: bool,
) -> PostprocessTexture {
    let color_state: wgpu::ColorTargetState = create_default_target(target_format);
    let color_state_for_add: wgpu::ColorTargetState =
        create_target(FORMAT, get_blend_state(EBlend::Add), wgpu::ColorWrites::ALL);

    let from_w = source.use_w();
    let from_h = source.use_h();
    let mut to_w = from_w;
    let mut to_h = from_h;

    let filterresult = EffectBlurDual::get_target(
        None,
        &source,
        (to_w, to_h),
        safeatlas,
        target_type,
        target_format,
        false,
    );
    let draw = EffectFilterBrightness::ready(
        &bloom_dual.brightness_filter,
        resources,
        renderdevice,
        queue,
        0,
        (to_w, to_h),
        &IDENTITY_MATRIX,
        1.,
        0.,
        &source,
        safeatlas,
        target_type,
        pipelines,
        color_state.clone(),
        None,
        false,
        src_premultiplied,
        false,
    )
    .unwrap();
    // log::warn!("Filter: {:?}", (source.get_rect(),  filterresult.get_rect()));
    let draw = PostProcessDraw::Temp(filterresult.get_rect(), draw, filterresult.view.clone());
    // draw.draw(Some(encoder), None);
    draws.push(draw);

    let mut realiter = 0;
    let mut temptargets = vec![];
    let mut tempsource = filterresult.clone();
    temptargets.push(filterresult);
    for idx in 0..bloom_dual.iteration {
        if to_w / 2 >= 2 && to_h / 2 >= 2 {
            to_w = to_w / 2;
            to_h = to_h / 2;
            realiter += 1;

            let result = EffectBlurDual::get_target(
                None,
                &tempsource,
                (to_w, to_h),
                safeatlas,
                target_type,
                target_format,
                false,
            );
            // log::warn!("Down: {:?}", (tempsource.get_rect(),  result.get_rect()));
            let draw = EffectBlurDual::ready(
                bloom_dual.blur_duals.downs.get(idx).unwrap(),
                resources,
                renderdevice,
                queue,
                0,
                (to_w, to_h),
                matrix,
                1.,
                0.,
                tempsource,
                safeatlas,
                target_type,
                pipelines,
                color_state.clone(),
                None,
                false,
                false,
            )
            .unwrap();

            tempsource = result.clone();

            let draw = PostProcessDraw::Temp(result.get_rect(), draw, result.view.clone());
            // draw.draw(Some(encoder), None);
            draws.push(draw);
            temptargets.push(result);
        }
    }

    // let blur_dual = BlurDual { radius: bloom_dual.radius, iteration: bloom_dual.iteration, intensity: bloom_dual.intensity, simplified_up: false };

    if realiter > 0 {
        let mut temptarget;
        tempsource = temptargets.pop().unwrap();
        for idx in 0..realiter {
            to_w = to_w * 2;
            to_h = to_w * 2;

            temptarget = temptargets.pop();

            let result = EffectBlurDual::get_target(
                temptarget,
                &tempsource,
                (to_w, to_h),
                safeatlas,
                target_type,
                target_format,
                false,
            );
            // log::warn!("Up: {:?}", (tempsource.get_rect(),  result.get_rect()));
            let draw = EffectBlurDual::ready(
                bloom_dual.blur_duals.ups.get(idx).unwrap(),
                resources,
                renderdevice,
                queue,
                0,
                (to_w, to_h),
                matrix,
                1.,
                0.,
                tempsource,
                safeatlas,
                target_type,
                pipelines,
                color_state_for_add.clone(),
                None,
                false,
                false,
            )
            .unwrap();

            let draw = PostProcessDraw::Temp(result.get_rect(), draw, result.view.clone());
            tempsource = result;
            // draw.draw(Some(encoder), None);
            draws.push(draw);
        }
    }

    if realiter == 0 {
        return source;
    } else {
        match &source.view {
            pi_render::renderer::texture::ETextureViewUsage::SRT(_) => {
                // let mut copyparam = CopyIntensity::default();
                // copyparam.intensity = bloom_dual.intensity;
                let dst_size = (source.use_w(), source.use_h());
                let result = EffectCopy::get_target(
                    Some(source),
                    &tempsource,
                    dst_size,
                    safeatlas,
                    target_type,
                    target_format,
                    false,
                );
                let draw = EffectCopy::ready(
                    &bloom_dual.copy_intensity,
                    resources,
                    renderdevice,
                    queue,
                    0,
                    dst_size,
                    &IDENTITY_MATRIX,
                    1.,
                    0.,
                    &tempsource,
                    safeatlas,
                    target_type,
                    pipelines,
                    color_state_for_add.clone(),
                    depth_stencil,
                    false,
                    false,
                    false,
                )
                .unwrap();
                // log::warn!("End: {:?}", (tempsource.get_rect(),  result.get_rect()));
                let draw = PostProcessDraw::Temp(result.get_rect(), draw, result.view.clone());
                draws.push(draw);
                return result;
            }
            _ => {
                let dst_size = (source.use_w(), source.use_h());
                let result = EffectCopy::get_target(
                    None,
                    &tempsource,
                    dst_size,
                    safeatlas,
                    target_type,
                    target_format,
                    false,
                );
                let draw = EffectCopy::ready(
                    &bloom_dual.copy,
                    resources,
                    renderdevice,
                    queue,
                    0,
                    dst_size,
                    &IDENTITY_MATRIX,
                    1.,
                    0.,
                    &source,
                    safeatlas,
                    target_type,
                    pipelines,
                    color_state.clone(),
                    None,
                    false,
                    false,
                    false,
                )
                .unwrap();
                // log::warn!("End 0: {:?}", (source.get_rect(),  result.get_rect()));
                let draw = PostProcessDraw::Temp(result.get_rect(), draw, result.view.clone());
                // draw.draw(Some(encoder), None);
                draws.push(draw);

                let draw = EffectCopy::ready(
                    &bloom_dual.copy_intensity,
                    resources,
                    renderdevice,
                    queue,
                    0,
                    dst_size,
                    &IDENTITY_MATRIX,
                    1.,
                    0.,
                    &tempsource,
                    safeatlas,
                    target_type,
                    pipelines,
                    color_state_for_add.clone(),
                    depth_stencil,
                    true,
                    false,
                    dst_premultiply,
                )
                .unwrap();
                // log::warn!("End 1: {:?}", (tempsource.get_rect(),  result.get_rect()));
                let draw = PostProcessDraw::Temp(result.get_rect(), draw, result.view.clone());
                // draws.push(draw);
                draws.push(draw);

                return result;
            }
        };
    };
}
