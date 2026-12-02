use pi_render::rhi::{buffer::Buffer, device::RenderDevice};

mod alpha;
mod area_mask;
mod bloom_dual;
mod blur_bokeh;
mod blur_direct;
mod blur_dual;
mod blur_gauss;
mod blur_radial;
mod clip_sdf;
mod color_balance;
mod color_effect;
mod color_filter;
mod color_scale;
mod copy;
mod filter_brightness;
mod filter_sobel;
mod horizon_glitch;
mod hsb;
mod image_mask;
mod radial_wave;
mod vignette;

pub use alpha::*;
pub use area_mask::*;
pub use bloom_dual::*;
pub use blur_bokeh::*;
pub use blur_direct::*;
pub use blur_dual::*;
pub use blur_gauss::*;
pub use blur_radial::*;
pub use clip_sdf::*;
pub use color_balance::*;
pub use color_effect::*;
pub use color_filter::*;
pub use color_scale::*;
pub use copy::*;
pub use filter_brightness::*;
pub use filter_sobel::*;
pub use horizon_glitch::*;
pub use hsb::*;
pub use image_mask::*;
pub use radial_wave::*;
pub use vignette::*;

pub trait TEffectForBuffer {
    fn buffer(
        &self,
        delta_time: u64,
        geo_matrix: &[f32],
        tex_matrix: (f32, f32, f32, f32),
        alpha: f32,
        depth: f32,
        device: &RenderDevice,
        queue: &pi_render::rhi::RenderQueue,
        src_size: (u32, u32),
        dst_size: (u32, u32),
        src_premultiplied: bool,
        dst_premultiply: bool,
    ) -> &Buffer;
}
