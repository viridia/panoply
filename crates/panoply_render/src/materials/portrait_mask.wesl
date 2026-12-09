//! A portrait image shown through a mask (`PortraitMaskMaterial`).
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0) var<uniform> mask_rect: vec4<f32>;
@group(1) @binding(1) var portrait_texture: texture_2d<f32>;
@group(1) @binding(2) var portrait_sampler: sampler;
@group(1) @binding(3) var mask_texture: texture_2d<f32>;
@group(1) @binding(4) var mask_sampler: sampler;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(portrait_texture, portrait_sampler, in.uv);
    if mask_rect.z <= 0.0 || mask_rect.w <= 0.0 {
        return color;
    }
    let mask_uv = (in.uv - mask_rect.xy) / mask_rect.zw;
    // Sampled in uniform control flow, then zeroed outside the mask's rectangle.
    let coverage = textureSample(mask_texture, mask_sampler, clamp(mask_uv, vec2(0.0), vec2(1.0))).a;
    let inside = all(mask_uv >= vec2(0.0)) && all(mask_uv <= vec2(1.0));
    return vec4(color.rgb, color.a * select(0.0, coverage, inside));
}
