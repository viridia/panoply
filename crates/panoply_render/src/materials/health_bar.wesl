//! A bowed glass tube holding a liquid (`HealthBarMaterial`).
//!
//! Each pixel finds the nearest point on the tube's center line. Its distance from that point, less
//! the tube's radius there, is negative inside the tube, and fades to the ink contour and then to
//! nothing over a pixel each. How far along the line the point lies says which of liquid, loss and
//! empty glass the pixel is in; how far across the tube it is gives the shading and the highlight.
//!
//! Lengths are logical pixels, y down, from the middle of the line between the tube's ends.
import bevy_render::color_operations::srgb_to_linear;
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct HealthBar {
    liquid_left: vec4<f32>,
    liquid_middle: vec4<f32>,
    liquid_right: vec4<f32>,
    flash: vec4<f32>,
    loss: vec4<f32>,
    glass: vec4<f32>,
    ink: vec4<f32>,
    size: vec2<f32>,
    origin: vec2<f32>,
    width: f32,
    thickness: f32,
    bow: f32,
    swell: f32,
    blunt: f32,
    contour: f32,
    level: f32,
    loss_level: f32,
    lean: f32,
    shading: f32,
    highlight: f32,
    highlight_length: f32,
    highlight_fade: f32,
    highlight_gap: f32,
    highlight_gap_at: f32,
    opacity: f32,
}

@group(1) @binding(0) var<uniform> bar: HealthBar;

/// Warm light from above, and the highlight's color.
const LIGHT: vec3<f32> = vec3(1.0, 0.83, 0.65);
const SHINE: vec3<f32> = vec3(1.0);

/// The liquid's color, in sRGB, at `share` of the tube's width from its left end.
fn liquid_at(share: f32) -> vec3<f32> {
    let left = mix(bar.liquid_left.rgb, bar.liquid_middle.rgb, saturate(share * 2.0));
    return mix(left, bar.liquid_right.rgb, saturate(share * 2.0 - 1.0));
}

/// An sRGB `color` turned toward `tint` by its alpha, as light.
fn tinted(color: vec3<f32>, tint: vec4<f32>) -> vec3<f32> {
    return srgb_to_linear(mix(color, tint.rgb, tint.a));
}

/// The tube's radius where the center line is `x` from its middle.
fn radius_at(x: f32) -> f32 {
    let u = 2.0 * x / bar.width;
    return bar.thickness * 0.5 * (1.0 + bar.swell * u * u);
}

/// How much of a pixel is inside an edge it is `distance` from, negative inside. `scale` is the
/// physical pixels in a logical one.
fn coverage(distance: f32, scale: f32) -> f32 {
    return saturate(0.5 - distance * scale);
}

/// `color` at `alpha` laid over `under`, which is premultiplied, as the result is.
fn over(under: vec4<f32>, color: vec3<f32>, alpha: f32) -> vec4<f32> {
    return vec4(color * alpha, alpha) + under * (1.0 - alpha);
}

/// How much of a pixel `along` the tube and `across` it is below a surface at `level`, which leans.
fn below_surface(along: f32, across: f32, level: f32, lean: f32, scale: f32) -> f32 {
    if level <= 0.0 {
        return 0.0;
    }
    if level >= 1.0 {
        return 1.0;
    }
    return coverage(along - (level - 0.5) * bar.width - lean * across, scale);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let scale = in.size.x / bar.size.x;
    let p = in.uv * bar.size - bar.origin;

    // The center line is y = k x² - bow. Newton's steps toward the x where the line from it to the
    // pixel meets it at a right angle.
    let half_width = bar.width * 0.5;
    let k = bar.bow / (half_width * half_width);
    var x = p.x;
    for (var i = 0; i < 3; i++) {
        let below = k * x * x - bar.bow - p.y;
        let slope = 2.0 * k * x;
        let error = x - p.x + below * slope;
        x -= error / max(1.0 + slope * slope + 2.0 * k * below, 0.2);
    }
    // The line stops short of the bar's ends by the radius of the caps.
    let reach = max(half_width - radius_at(half_width), 0.0);
    x = clamp(x, -reach, reach);

    let tangent = normalize(vec2(1.0, 2.0 * k * x));
    let offset = p - vec2(x, k * x * x - bar.bow);
    let radius = radius_at(x);
    // How far past the end of the line the pixel is, which is nothing but within a cap.
    let beyond = dot(offset, tangent);
    let aside = dot(offset, vec2(-tangent.y, tangent.x));
    // A superellipse, which squares the caps' corners as its power rises above a circle's 2.
    let power = 2.0 + bar.blunt;
    let distance = pow(pow(abs(beyond), power) + pow(abs(aside), power), 1.0 / power) - radius;
    // The liquid fills the caps too.
    let along = x + beyond;
    // From -1 at the top of the tube to 1 at its foot.
    let across = aside / radius;

    // The gradient belongs to the tube, so the surface's color tells the level as its place does.
    let liquid = liquid_at(along / bar.width + 0.5);
    var inside = vec4(bar.glass.rgb * bar.glass.a, bar.glass.a);
    let lost = below_surface(along, across, bar.loss_level, 0.0, scale);
    inside = over(inside, tinted(liquid, bar.loss), lost);
    let filled = below_surface(along, across, bar.level, bar.lean, scale);
    inside = over(inside, tinted(liquid, bar.flash), filled);

    // Light on the upper half, shade toward the foot.
    inside = over(inside, LIGHT, bar.shading * 0.25 * saturate((-0.1 - across) / 0.9));
    inside = over(inside, vec3(0.0), bar.shading * 0.8 * saturate((across + 0.1) / 1.1));

    // A thin line halfway from the center line to the top, broken once by a gap with round ends, and
    // faded toward its own two ends.
    let shine_end = half_width * bar.highlight_length;
    let from_gap = abs(along - bar.highlight_gap_at * bar.width);
    let shine_past = max(0.5 * bar.highlight_gap * bar.width - from_gap, 0.0);
    let shine_radius = max(0.75, bar.thickness * 0.13) * 0.5;
    let shine = coverage(length(vec2(shine_past, (across + 0.5) * radius)) - shine_radius, scale);
    let shine_fade = saturate((shine_end - abs(along)) / max(bar.highlight_fade * bar.width, 1e-3));
    inside = over(inside, SHINE, bar.highlight * shine * shine_fade);

    let fill = coverage(distance, scale);
    let contour = coverage(distance - bar.contour, scale) - fill;
    let color = inside * fill + vec4(bar.ink.rgb, 1.0) * contour;
    // UI materials blend by a straight alpha.
    return vec4(color.rgb / max(color.a, 1e-4), color.a * bar.opacity);
}
