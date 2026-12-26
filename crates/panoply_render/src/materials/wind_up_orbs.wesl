//! A row of glass orbs, some lit (`WindUpOrbsMaterial`).
//!
//! Each orb is a disc within a line of ink. Its glass runs from a deep color at the upper right to a
//! pale one at the lower left, as light entering by the highlight gathers on the far side. The last
//! orb's glow is laid down first, so that it is behind them all.
//!
//! Lengths are logical pixels, y down, from the node's top left. Within an orb they are shares of its
//! radius, from its center.
import bevy_render::color_operations::srgb_to_linear;
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct WindUpOrbs {
    orbs: array<vec4<f32>, 8>,
    dark_deep: vec4<f32>,
    dark_pale: vec4<f32>,
    lit_deep: vec4<f32>,
    lit_pale: vec4<f32>,
    last_deep: vec4<f32>,
    last_pale: vec4<f32>,
    glow: vec4<f32>,
    ink: vec4<f32>,
    size: vec2<f32>,
    count: u32,
    radius: f32,
    contour: f32,
    glow_width: f32,
}

@group(1) @binding(0) var<uniform> row: WindUpOrbs;

/// Where the glass is palest and where it is deepest.
const PALE_AT: vec2<f32> = vec2(-0.44, 0.69);
const DEEP_AT: vec2<f32> = vec2(0.41, -0.55);

/// The highlight and the gathered light, both ellipses, and the way their long axes run.
const SHINE_AT: vec2<f32> = vec2(0.33, -0.47);
const SHINE_AXES: vec2<f32> = vec2(0.52, 0.25);
const GATHERED_AT: vec2<f32> = vec2(-0.27, 0.37);
const GATHERED_AXES: vec2<f32> = vec2(0.61, 0.29);
const LONG_AXIS: vec2<f32> = vec2(0.887, 0.461);

const SHINE: vec3<f32> = vec3(0.875, 0.894, 0.906);
const SHINE_OPACITY: f32 = 0.76;
/// How much of the highlight an unlit orb keeps.
const DARK_SHINE: f32 = 0.45;
/// What a flash turns the glass toward.
const FLASH: vec3<f32> = vec3(1.0, 0.98, 0.93);

/// How much of a pixel is inside an edge it is `distance` from, negative inside. `scale` is the
/// physical pixels in a logical one.
fn coverage(distance: f32, scale: f32) -> f32 {
    return saturate(0.5 - distance * scale);
}

/// `color`, sRGB, at `alpha` laid over `under`, which is linear and premultiplied, as the result is.
fn over(under: vec4<f32>, color: vec3<f32>, alpha: f32) -> vec4<f32> {
    return vec4(srgb_to_linear(color) * alpha, alpha) + under * (1.0 - alpha);
}

/// 0 at the middle of an ellipse, 1 at its edge.
fn ellipse(q: vec2<f32>, center: vec2<f32>, axes: vec2<f32>) -> f32 {
    let d = q - center;
    return length(vec2(dot(d, LONG_AXIS), dot(d, vec2(-LONG_AXIS.y, LONG_AXIS.x))) / axes);
}

/// The glass's color, in sRGB, at `q` in an orb.
fn glass_at(q: vec2<f32>, deep: vec3<f32>, pale: vec3<f32>, light: f32) -> vec3<f32> {
    let axis = DEEP_AT - PALE_AT;
    var glass = mix(pale, deep, saturate(dot(q - PALE_AT, axis) / dot(axis, axis)));
    glass = mix(glass, pale, saturate(1.0 - ellipse(q, GATHERED_AT, GATHERED_AXES)));
    glass = mix(glass, FLASH, saturate(light - 1.0));
    let shine = saturate((1.0 - ellipse(q, SHINE_AT, SHINE_AXES)) / 0.63);
    return mix(glass, SHINE, shine * SHINE_OPACITY * mix(DARK_SHINE, 1.0, saturate(light)));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let scale = in.size.x / row.size.x;
    let p = in.uv * row.size;
    var color = vec4(0.0);

    let last = row.count - 1u;
    if row.orbs[last].z > 0.0 {
        let past = length(p - row.orbs[last].xy) - row.radius - row.contour;
        let halo = 1.0 - smoothstep(0.0, 1.0, past / max(row.glow_width, 0.01));
        color = over(color, row.glow.rgb, saturate(row.glow.a * halo));
    }

    for (var i = 0u; i < row.count; i++) {
        let orb = row.orbs[i];
        let offset = p - orb.xy;
        let distance = length(offset) - row.radius;
        var deep = row.dark_deep.rgb;
        var pale = row.dark_pale.rgb;
        if orb.z > 0.0 {
            deep = select(row.lit_deep.rgb, row.last_deep.rgb, i == last);
            pale = select(row.lit_pale.rgb, row.last_pale.rgb, i == last);
        }
        color = over(color, row.ink.rgb, coverage(distance - row.contour, scale));
        let glass = glass_at(offset / row.radius, deep, pale, orb.z);
        color = over(color, glass, coverage(distance, scale));
    }
    // UI materials blend by a straight alpha.
    return vec4(color.rgb / max(color.a, 1e-4), color.a);
}
