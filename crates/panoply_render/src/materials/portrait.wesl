// A portrait's shading (`PortraitMaterial`): each directional light lights a soft-edged band of
// its wrapped N·L, the rest is the ambient light times a shade tint, and a rim is added along the
// silhouette. No shadows: a portrait's lights cast none.
import bevy_pbr::render::{
    mesh_bindings::mesh,
    mesh_view_bindings as view_bindings,
    forward_io::{FragmentOutput, VertexOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, main_pass_post_lighting_processing},
};

const FRAC_1_PI: f32 = 0.31830988;

struct PortraitIndices {
    material: u32,
}

struct Portrait {
    shade: vec4<f32>,
    rim: vec4<f32>,
    // wrap, threshold, softness, rim power
    ramp: vec4<f32>,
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

    var light = view_bindings::lights.ambient_color.rgb * style.shade.rgb;
    for(var i: u32 = 0u; i < view_bindings::lights.n_directional_lights; i = i + 1u) {
        let directional = &view_bindings::lights.directional_lights[i];
        let wrapped = (dot(N, (*directional).direction_to_light) + wrap) / (1.0 + wrap);
        let band = smoothstep(threshold - softness, threshold + softness, wrapped);
        light += (*directional).color.rgb * band * FRAC_1_PI;
    }
    let rim = pow(1.0 - saturate(dot(N, V)), rim_power);

    var out: FragmentOutput;
    out.color = vec4<f32>(
            base * light * view_bindings::view.exposure + style.rim.rgb * rim,
            pbr_input.material.base_color.a,
        );
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
