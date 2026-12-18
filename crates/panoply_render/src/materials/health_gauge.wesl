//! A round glass vessel of liquid in three layers of waves, set in a border (`HealthGaugeMaterial`).
//!
//! Each layer's surface is a long sine and a shorter one beside it, sliding sideways by the time.
//! A pixel is in a layer where it is below that surface, over a pixel's width measured across the
//! surface's slope; the layers are laid far to front, each darker with depth. Mixed in sRGB, as the
//! screen's colors are, and turned to linear at the end.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;
import bevy_render::{
    globals::Globals,
    color_operations::{linear_to_srgb, srgb_to_linear},
};

struct HealthGauge {
    empty: vec4<f32>,
    far_color: vec4<f32>,
    middle_color: vec4<f32>,
    front_color: vec4<f32>,
    far_wave: vec4<f32>,
    middle_wave: vec4<f32>,
    front_wave: vec4<f32>,
    gradients: vec3<f32>,
    metal: vec4<f32>,
    lean: f32,
    shading: f32,
    glass_radius: f32,
}

@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> gauge: HealthGauge;
@group(1) @binding(1) var border_texture: texture_2d<f32>;
@group(1) @binding(2) var border_sampler: sampler;

const TAU: f32 = 6.2831855;

/// The border's blue where its metal is lightest, which the metal's color is set to.
const METAL_LIGHT: f32 = 199.0 / 255.0;

/// The surface's height at `x`, and its slope there. `offset` keeps the layers' waves apart.
fn surface(wave: vec4<f32>, offset: f32, x: f32) -> vec2<f32> {
    let phase = TAU * wave.w * globals.time + offset;
    let a = wave.z * x + phase;
    let b = 1.7 * wave.z * x + 0.6 * phase + 1.3;
    let height = wave.x + gauge.lean * x + wave.y * (0.75 * sin(a) + 0.25 * sin(b));
    let slope = gauge.lean + wave.y * wave.z * (0.75 * cos(a) + 0.425 * cos(b));
    return vec2(height, slope);
}

/// `under` with the layer of `color` laid over it where `p` is below the layer's surface. `pixel`
/// is one screen pixel in the glass's units.
fn layer(
    under: vec3<f32>,
    color: vec3<f32>,
    wave: vec4<f32>,
    offset: f32,
    gradient: f32,
    p: vec2<f32>,
    pixel: f32,
) -> vec3<f32> {
    let s = surface(wave, offset, p.x);
    let below = s.x - p.y;
    let cover = saturate(below / (pixel * sqrt(1.0 + s.y * s.y)) + 0.5);
    let deep = mix(color, color * 0.25, gradient * saturate(below / 1.6));
    return mix(under, deep, cover);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    // Sampled in uniform control flow, before anything depends on the pixel.
    let border = textureSample(border_texture, border_sampler, in.uv);
    let p = (in.uv - 0.5) * vec2(1.0, -1.0) / gauge.glass_radius;
    let pixel = 1.0 / (gauge.glass_radius * in.size.x);
    let r = length(p);

    var c = gauge.empty.rgb;
    c = layer(c, gauge.far_color.rgb, gauge.far_wave, 0.0, gauge.gradients.x, p, pixel);
    c = layer(c, gauge.middle_color.rgb, gauge.middle_wave, 2.0, gauge.gradients.y, p, pixel);
    c = layer(c, gauge.front_color.rgb, gauge.front_wave, 4.0, gauge.gradients.z, p, pixel);
    c *= 1.0 - gauge.shading * smoothstep(0.5, 1.0, length(p - vec2(0.0, -0.12)));
    // A little past the glass, under the border, so no gap shows between them.
    let liquid = saturate((1.05 - r) / pixel + 0.5);

    let metal = gauge.metal.rgb * min(linear_to_srgb(border.rgb).b / METAL_LIGHT, 1.0);
    let alpha = border.a + liquid * (1.0 - border.a);
    let color = (metal * border.a + c * liquid * (1.0 - border.a)) / max(alpha, 1e-4);
    // UI materials blend by a straight alpha.
    return vec4(srgb_to_linear(color), alpha);
}
