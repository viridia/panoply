import bevy_core_pipeline::tonemapping::tone_mapping;
import bevy_pbr::render::{
    mesh_bindings::mesh,
    mesh_functions as mfns,
    mesh_view_bindings::globals,
    mesh_view_bindings::view,
    mesh_view_bindings::lights,
    mesh_view_types,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    pbr_types::{PbrInput, pbr_input_new},
    pbr_functions as fns,
    shadows,
};

// Feature toggles. These were `#define`s under naga_oil; WESL has no in-file defines, so they
// are constants, and the branches on them are folded at compile time.
const ENABLE_FRAGMENT_WAVES: bool = true;
const ENABLE_FRAGMENT_WAVES_2: bool = false;
const ENABLE_VERTEX_WAVES: bool = true;
const ENABLE_FOAM: bool = true;

@group(constants::MATERIAL_BIND_GROUP) @binding(1)
var<uniform> surface: WaterSurface;

@group(constants::MATERIAL_BIND_GROUP) @binding(2)
var waves: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3)
var waves_sampler: sampler;

@group(constants::MATERIAL_BIND_GROUP) @binding(4)
var foam: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5)
var foam_sampler: sampler;

// Each field is documented on `WaterSurface` in `water_material.rs`.
struct WaterSurface {
    water_color: vec4<f32>,
    sky_horizon: vec4<f32>,
    sky_zenith: vec4<f32>,
    opacity: f32,
    sky_strength: f32,
    ripple_strength: f32,
    ripple_scale: f32,
    ripple_speed: f32,
    glint_brightness: f32,
    glint_size: f32,
    foam_width: f32,
}

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) depth_motion: vec3<f32>,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) depth: f32,
    // Which way the water flows along world x and z, 0 to 1 long.
    @location(3) current: vec2<f32>,
};

struct WaveAccum {
  amplitude: f32,
  tangent: vec2<f32>,
}

const PI: f32 = 3.14159;

fn add_wave(
    freq: f32,
    strength: f32,
    direction: vec2<f32>,
    position: vec2<f32>,
    out: ptr<function, WaveAccum>,
) {
    let phase = freq * globals.time;
    let wavelength = length(direction);
    let l = 1. / (wavelength * wavelength);
    let angle = (phase / wavelength + dot(direction, position) * l) * PI * 2.;
    (*out).amplitude += cos(angle) * strength;
    (*out).tangent += direction * l * sin(angle) * strength * PI * 2.;
}

@vertex
fn vertex(vertex: Vertex, @builtin(instance_index) instance_index: u32) -> VertexOutput {
    var out: VertexOutput;
    var position = vertex.position;
    var normal = vertex.normal;
    var wposition = mfns::mesh_position_local_to_world(
        mfns::get_world_from_local(instance_index),
        vec4<f32>(vertex.position, 1.0)
    );
    let uv = wposition.xz;

    var wave: WaveAccum;
    // freq, wavelength, strength, position, direction
    if ENABLE_VERTEX_WAVES {
        add_wave(1., .05, vec2(5.0, 5.0), uv, &wave);
        add_wave(1.5, .05, vec2(3.0, 7.0), uv, &wave);
        add_wave(2.7, .05, vec2(0.0, 10.3), uv, &wave);
        add_wave(2.3, .05, vec2(7.5, 3.0), uv, &wave);
    }

    position.y += wave.amplitude;
    normal = normalize(vec3(wave.tangent.x * 0.5, 1.0, wave.tangent.y * 0.5));
    position.x -= normal.x * 0.7;
    position.y += 0.1;
    position.z -= normal.z * 0.7;

    out.world_position = mfns::mesh_position_local_to_world(
        mfns::get_world_from_local(instance_index),
        vec4<f32>(position, 1.0)
    );
    out.position = mfns::mesh_position_local_to_clip(
        mfns::get_world_from_local(instance_index),
        vec4<f32>(position, 1.0)
    );

    out.world_normal = mfns::mesh_normal_local_to_world(normal, instance_index);
    out.depth = vertex.depth_motion.x;
    out.current = vertex.depth_motion.yz;
    return out;
}

struct FragmentWaveGenerator {
    // Texture repeats per metre.
    freq: f32,
    strength: f32,
    // Unit vector the layer travels along.
    direction: vec2<f32>,
}

const LONGEST_WAVE_FREQ: f32 = 0.11;

// How strong the layers that go across or against the strongest current stay, where in still water
// every layer is 1. Without them the ripples would slide along as a sheet.
const CHOP_IN_CURRENT: f32 = 0.15;

// Each band of sizes travels four ways, a quarter turn apart, so that still water drifts nowhere;
// the bands are turned from each other, so that no direction shows as a grid.
const FRAGMENT_WAVES = array(
    FragmentWaveGenerator(0.11, 0.06, vec2(0.985, 0.174)),
    FragmentWaveGenerator(0.12, 0.06, vec2(-0.174, 0.985)),
    FragmentWaveGenerator(0.13, 0.06, vec2(-0.985, -0.174)),
    FragmentWaveGenerator(0.14, 0.06, vec2(0.174, -0.985)),

    FragmentWaveGenerator(0.21, 0.03, vec2(0.766, 0.643)),
    FragmentWaveGenerator(0.22, 0.03, vec2(-0.643, 0.766)),
    FragmentWaveGenerator(0.23, 0.03, vec2(-0.766, -0.643)),
    FragmentWaveGenerator(0.24, 0.03, vec2(0.643, -0.766)),

    FragmentWaveGenerator(0.51, 0.03, vec2(0.342, 0.940)),
    FragmentWaveGenerator(0.52, 0.03, vec2(-0.940, 0.342)),
    FragmentWaveGenerator(0.53, 0.03, vec2(-0.342, -0.940)),
    FragmentWaveGenerator(0.54, 0.03, vec2(0.940, -0.342)),
);

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let uv = vec2<f32>(mesh.world_position.xz);
    let water_depth = mesh.world_position.y + mesh.depth;
    var normal = mesh.world_normal;
    var chop = vec3<f32>(0.);

    if ENABLE_FRAGMENT_WAVES {
        var slope = vec2<f32>(0.);
        var strength_squared = 0.0;
        // A current strengthens the layers that travel its way and weakens the rest. Moving the
        // layers along it instead would stretch them where it meets still water.
        let chop_strength = max(1.0 - length(mesh.current), CHOP_IN_CURRENT);
        for (var i = 0u; i < 12u; i++) {
            let direction = FRAGMENT_WAVES[i].direction;
            let frequency = FRAGMENT_WAVES[i].freq;
            let strength = FRAGMENT_WAVES[i].strength
                * (chop_strength + max(dot(direction, mesh.current), 0.0));
            // As on deep water, a wave's speed goes with the square root of its length. Layers at
            // one speed would slide along together as a sheet.
            let speed = surface.ripple_speed * sqrt(LONGEST_WAVE_FREQ / frequency);

            // The texture is turned to face along `direction`, so the slopes read from it must be
            // turned back; otherwise bumps become swirls.
            let m = mat2x2(direction.x, direction.y, -direction.y, direction.x);
            let p: vec2<f32> = (uv * m - vec2(speed * globals.time, 0.))
                * frequency / surface.ripple_scale;
            let d = textureSample(waves, waves_sampler, p).xy * 2.0 - 1.0;
            slope += m * d * strength;
            strength_squared += strength * strength;
        }
        // Layers that do not line up add as the root of their squares. Dividing by the plain sum
        // would flatten the ripples as layers are added.
        slope *= surface.ripple_strength / sqrt(strength_squared);
        normal = normalize(normal + vec3f(slope.x, 0.0, slope.y));
    }

    if ENABLE_FRAGMENT_WAVES_2 {
        // var d = 1. - min(1., length(uv) / 16.);
        // var motion = vec2(0., 0.);
        var iter: f32 = 0.1;
        var frequency = 2.;
        var weight = .1;
        var speed = 1.0;
        for (var i = 0; i < 12; i++) {
            let s = sin(iter);
            let c = cos(iter);
            let direction = vec2(c, s);
            let phi = dot(uv, direction) * frequency + speed * globals.time;
            let s1 = sin(phi);
            chop.x += direction.x * s1 * 0.01;
            chop.z += direction.y * s1 * 0.01;
            frequency *= 1.123;
            speed *= 1.07;
            // weight *= 0.82;
            iter += 1232.399963;
        }
        normal = normalize(normal + chop);
    }

    let view_vector = normalize(view.world_position - mesh.world_position.xyz);
    // Reflection grows as the view flattens against each ripple, which is what makes ripples
    // visible away from the sun's glint. Real water (Schlick's curve) reflects far less at 45
    // degrees and rises more sharply.
    let facing = clamp(dot(view_vector, normal), 0.0, 1.0);
    let sky_weight = clamp(0.04 + surface.sky_strength * pow(1.0 - facing, 2.), 0.0, 1.0);
    let elevation = reflect(-view_vector, normal).y;
    let reflected_sky = mix(
        surface.sky_horizon.rgb,
        surface.sky_zenith.rgb,
        smoothstep(0.2, 1.0, elevation));
    var color = vec4(mix(surface.water_color.rgb, reflected_sky, sky_weight), 1.0);

    if ENABLE_FOAM {
        let n1 = textureSample(foam, foam_sampler, uv * 0.15 + globals.time * vec2(0.02, 0.02)).g;
        let n2 = textureSample(foam, foam_sampler, uv * 0.15 + globals.time * vec2(-0.01, 0.03)).g;
        let n3 = textureSample(foam, foam_sampler, uv * 0.15 + globals.time * vec2(0.03, -0.02)).g;
        var foam_level = 0.8 - pow(max(water_depth / surface.foam_width + 0.3, 0.0), 0.6) + (n1 + n2 + n3) * 0.3; // + (n1 + n2 + n3 + n4 + n5);
        foam_level = smoothstep(.3, .9, foam_level);

        color = mix(color, vec4(.8, .9, 1., 0.6), foam_level);
    }

    let view_z = dot(vec4<f32>(
        view.view_from_world[0].z,
        view.view_from_world[1].z,
        view.view_from_world[2].z,
        view.view_from_world[3].z
    ), mesh.world_position);

    let V = fns::calculate_view(mesh.world_position, false);
    // Widened by how much the normal varies across the pixel, and dimmed to match, so that distant
    // ripples blur the glint instead of sparkling.
    let normal_dx = dpdx(normal);
    let normal_dy = dpdy(normal);
    let glint_size2 = surface.glint_size * surface.glint_size;
    let glint_wide2 = glint_size2
        + min(0.25 * (dot(normal_dx, normal_dx) + dot(normal_dy, normal_dy)), 0.02);
    let n_directional_lights = lights.n_directional_lights;
    for (var i: u32 = 0u; i < n_directional_lights; i = i + 1u) {
        // check if this light should be skipped, which occurs if this light does not intersect with the view
        // note point and spot lights aren't skippable, as the relevant lights are filtered in `assign_lights_to_clusters`
        // Bevy no longer uploads a `skip` flag; lights outside the view's render layers are
        // filtered out before they reach the shader.
        let light = &lights.directional_lights[i];

        var shadow: f32 = 1.0;
        if ((lights.directional_lights[i].flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
            shadow = shadows::fetch_directional_shadow(i, mesh.world_position, normal, view_z, mesh.position.xy);
        }

        let L = (*light).direction_to_light.xyz;
        let H = normalize(L + V);
        let glint = surface.glint_brightness * (glint_size2 / glint_wide2)
            * glint_lobe(dot(normal, H), glint_wide2);
        color += vec4f((*light).color.rgb * view.exposure * glint * shadow, 0.0);
    }

    // var pbr_input: PbrInput = pbr_input_new();
    // pbr_input.material.base_color = color;
    // pbr_input.material.perceptual_roughness = 0.9;
    // pbr_input.material.metallic = 0.;
    // pbr_input.material.clearcoat = 0.2;
    // pbr_input.material.clearcoat_perceptual_roughness = 0.1;
    // pbr_input.frag_coord = mesh.position;
    // pbr_input.world_position = mesh.world_position;
    // pbr_input.world_normal = normal;
    // pbr_input.N = normalize(pbr_input.world_normal);
    // pbr_input.clearcoat_N = pbr_input.N;
    // pbr_input.V = fns::calculate_view(mesh.world_position, pbr_input.is_orthographic);
    // pbr_input.flags |= MESH_FLAGS_SHADOW_RECEIVER_BIT;
    // pbr_input.is_orthographic = false;

    // color = fns::apply_pbr_lighting(pbr_input);

    // The sky's reflection hides the ground too.
    color.a = mix(surface.opacity, 1.0, sky_weight) * clamp(water_depth * 40. + 6.1, 0., 1.);
    return tone_mapping(color, view.color_grading);
}

// The shape of a GGX highlight, scaled to 1 at its center. `size2` is its width in radians, squared.
fn glint_lobe(n_dot_h: f32, size2: f32) -> f32 {
    let d = size2 / (1.0 - n_dot_h * n_dot_h * (1.0 - size2));
    return d * d;
}
