import bevy_pbr::render::{
    mesh_view_bindings as view_bindings,
    forward_io::{FragmentOutput, VertexOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{
        alpha_discard,
        apply_pbr_lighting,
        calculate_F0,
        main_pass_post_lighting_processing
    }
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var matcap_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101)
var matcap_sampler: sampler;

// How bright the matcap is against the flat ambient reflection it replaces.
const MATCAP_STRENGTH: f32 = 3.0;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
            pbr_input.material.flags,
            pbr_input.material.alpha_cutoff,
            pbr_input.material.base_color,
        );

    // Bevy's ambient term is scaled by the diffuse occlusion; zeroing it leaves the direct lights,
    // and the matcap below takes the ambient's place, occluded the same way.
    let occlusion = pbr_input.diffuse_occlusion;
    pbr_input.diffuse_occlusion = vec3<f32>(0.0);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);

    // The normal in a frame facing the view ray rather than the camera's axis, so the sphere does
    // not stretch toward the edges of a perspective view.
    let view_from_world = view_bindings::view.view_from_world;
    let N = normalize((view_from_world * vec4<f32>(pbr_input.N, 0.0)).xyz);
    let V = normalize((view_from_world * vec4<f32>(pbr_input.V, 0.0)).xyz);
    let x = normalize(vec3<f32>(V.z, 0.0, -V.x));
    let y = cross(V, x);
    let uv = vec2<f32>(dot(x, N), -dot(y, N)) * 0.495 + 0.5;
    let reflection = textureSample(matcap_texture, matcap_sampler, uv).rgb;

    // As Bevy splits it: the metallic share reflects (here the matcap, tinted by the base color as
    // F0 is), the rest is diffuse.
    let base = pbr_input.material.base_color.rgb;
    let metallic = pbr_input.material.metallic;
    let F0 = calculate_F0(base, metallic, pbr_input.material.reflectance);
    let diffuse = base * (1.0 - metallic);
    let ambient =
        (F0 * reflection * MATCAP_STRENGTH + diffuse) * view_bindings::lights.ambient_color.rgb
        * occlusion;
    out.color = vec4<f32>(out.color.rgb + ambient * view_bindings::view.exposure, out.color.a);

    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
