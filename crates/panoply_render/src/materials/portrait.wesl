// A portrait's shading (`PortraitMaterial`): each directional light lights a soft-edged band of
// its wrapped N·L, the rest is the ambient light times a shade tint, and a rim is added along the
// silhouette. On hair, the key light's band also carries a band of shine across the strands, cut
// at the same edge. No shadows: a portrait's lights cast none.
import bevy_pbr::render::{
    mesh_bindings::mesh,
    mesh_view_bindings as view_bindings,
    forward_io::{FragmentOutput, VertexOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, main_pass_post_lighting_processing},
};

const FRAC_1_PI: f32 = 0.31830988;
// Hair's primary lobe (hair.wesl): its sharpness, its shift along the strand, how far its color
// goes toward white, and how much it fades on light hair, by luminance.
const SHINE_SHININESS: f32 = 70.0;
const SHINE_SHIFT: f32 = 0.1;
const SHINE_WHITENESS: f32 = 0.5;
const LIGHT_HAIR_FADE: f32 = 0.8;

struct PortraitIndices {
    material: u32,
}

struct Portrait {
    shade: vec4<f32>,
    rim: vec4<f32>,
    // wrap, threshold, softness, rim power
    ramp: vec4<f32>,
    // shine strength, 0 on all but hair; the rest unused
    shine: vec4<f32>,
}

@if(BINDLESS) {
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<storage> portrait_indices: array<PortraitIndices>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<storage> portraits: array<Portrait>;
}
@else {
@group(constants::MATERIAL_BIND_GROUP) @binding(50) var<uniform> portrait: Portrait;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    @if(BINDLESS)
    let slot = mesh[in.instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
    @if(BINDLESS)
    let style = portraits[portrait_indices[slot].material];
    @else
    let style = portrait;

    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
            pbr_input.material.flags,
            pbr_input.material.alpha_cutoff,
            pbr_input.material.base_color,
        );
    let base = pbr_input.material.base_color.rgb;
    let N = pbr_input.N;
    let V = pbr_input.V;
    let wrap = style.ramp.x;
    let threshold = style.ramp.y;
    let softness = style.ramp.z;
    let rim_power = style.ramp.w;

    var strength = style.shine.x;
    var strand = vec3<f32>(0.0);
    @if(VERTEX_TANGENTS) {
        strand = normalize(in.world_tangent.xyz + N * SHINE_SHIFT);
    }
    @else {
        strength = 0.0;
    }
    let luminance = saturate(dot(base, vec3<f32>(0.2126, 0.7152, 0.0722)));
    let shine_color = mix(base, vec3<f32>(1.0), SHINE_WHITENESS) * strength
        * (1.0 - LIGHT_HAIR_FADE * luminance);

    var light = view_bindings::lights.ambient_color.rgb * style.shade.rgb;
    // Only the brightest light, the key, shines: a band from each light would cross the others.
    var key_color = vec3<f32>(0.0);
    var key_L = vec3<f32>(0.0, 1.0, 0.0);
    var key_band = 0.0;
    for(var i: u32 = 0u; i < view_bindings::lights.n_directional_lights; i = i + 1u) {
        let directional = &view_bindings::lights.directional_lights[i];
        let L = (*directional).direction_to_light;
        let wrapped = (dot(N, L) + wrap) / (1.0 + wrap);
        let band = smoothstep(threshold - softness, threshold + softness, wrapped);
        let color = (*directional).color.rgb;
        light += color * band * FRAC_1_PI;
        if dot(color, vec3<f32>(1.0)) > dot(key_color, vec3<f32>(1.0)) {
            key_color = color;
            key_L = L;
            key_band = band;
        }
    }
    var shine = vec3<f32>(0.0);
    if strength > 0.0 {
        // Kajiya-Kay: bright where the half vector is perpendicular to the strand.
        let TdotH = dot(strand, normalize(key_L + V));
        let lobe = pow(sqrt(max(1.0 - TdotH * TdotH, 0.0)), SHINE_SHININESS);
        let cut = smoothstep(threshold - softness, threshold + softness, lobe);
        shine = key_color * cut * key_band;
    }
    let rim = pow(1.0 - saturate(dot(N, V)), rim_power);

    var out: FragmentOutput;
    out.color = vec4<f32>(
            (base * light + shine_color * shine) * view_bindings::view.exposure
                + style.rim.rgb * rim,
            pbr_input.material.base_color.a,
        );
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
