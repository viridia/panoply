// Particles as camera-facing quads: six vertices an instance, their corners made here, each
// instance a particle of the storage buffer.

import bevy_render::view::View;

struct ParticleInstance {
    position: vec3<f32>,
    // Half-width, in meters.
    size: f32,
    color: vec4<f32>,
    // Radians, in the view's plane.
    rotation: f32,
};

@group(0) @binding(0) var<uniform> view: View;

@group(1) @binding(0) var<storage, read> particles: array<ParticleInstance>;
@group(1) @binding(1) var sprite: texture_2d<f32>;
@group(1) @binding(2) var sprite_sampler: sampler;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vertex(
    @builtin(vertex_index) vertex_index: u32,
    @builtin(instance_index) instance_index: u32,
) -> VertexOutput {
    var corners = array<vec2<f32>, 6>(
        vec2(-1.0, -1.0),
        vec2(1.0, -1.0),
        vec2(1.0, 1.0),
        vec2(-1.0, -1.0),
        vec2(1.0, 1.0),
        vec2(-1.0, 1.0),
    );
    let particle = particles[instance_index];
    let corner = corners[vertex_index];
    let c = cos(particle.rotation);
    let s = sin(particle.rotation);
    let offset = vec2(c * corner.x - s * corner.y, s * corner.x + c * corner.y) * particle.size;
    let center = view.view_from_world * vec4(particle.position, 1.0);

    var out: VertexOutput;
    out.clip_position = view.clip_from_view * vec4(center.xy + offset, center.zw);
    out.uv = vec2(corner.x * 0.5 + 0.5, 0.5 - corner.y * 0.5);
    out.color = particle.color;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(sprite, sprite_sampler, in.uv) * in.color;
}
