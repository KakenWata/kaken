// Stylized anime impact flare / star-burst hero shader (ImpactFlareMaterial).
// Designed for the polar disc produced by `vfx::meshes::flare_disc_mesh`
// (u = angle 0..1, v = radius 0..1). Snaps on in ~0.05s and decays fast;
// the CPU-side VfxAnimator drives `elapsed` and the entity scale.
//
// uniforms (binding 0): flare_params = (elapsed_seconds, intensity, spike_count, spare)
// uniforms (binding 1..3): hdr_core_color / hdr_edge_color / dissolve_edge_color (HDR)
// uniforms (binding 4): flare_shape = (spike_power, cross_sharpness, cross_length, core_size)

#import bevy_pbr::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    view_transformations::position_world_to_clip,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> flare_params: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> hdr_core_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> hdr_edge_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> dissolve_edge_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<uniform> flare_shape: vec4<f32>;

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    out.world_position = mesh_functions::mesh_position_local_to_world(
        mesh_functions::get_world_from_local(in.instance_index),
        vec4<f32>(in.position, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    out.uv = in.uv;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let age = flare_params.x;
    let intensity = flare_params.y;
    let spike_count = max(flare_params.z, 2.0);

    // Envelope: ~0.03s attack, exponential decay. Total life ~0.4s.
    let env = smoothstep(0.0, 0.03, age) * exp(-age * 7.5);
    if (env < 0.004) {
        var out0: FragmentOutput;
        out0.color = vec4<f32>(0.0);
        return out0;
    }

    // Polar coords, slowly rotating for life.
    let theta = in.uv.x * 6.2831853 + age * 0.6;
    let r = in.uv.y;

    // N-point star spikes: |cos(theta * N / 2)| has N maxima.
    let prof = pow(abs(cos(theta * spike_count * 0.5)), flare_shape.x);
    let spikes = prof * pow(1.0 - r, 0.9);

    // Cartesian cross streaks (+ flare) through the center.
    let p = (in.uv - vec2<f32>(0.5)) * 2.0;
    let pr = length(p);
    if (pr > 1.0) {
        var out1: FragmentOutput;
        out1.color = vec4<f32>(0.0);
        return out1;
    }
    let cross =
        exp(-abs(p.x) * flare_shape.y) * exp(-abs(p.y) * flare_shape.z) +
        exp(-abs(p.y) * flare_shape.y) * exp(-abs(p.x) * flare_shape.z);
    let cross_mask = cross * (1.0 - smoothstep(0.55, 1.0, pr));

    // Hot core.
    let core = 1.0 - smoothstep(0.0, flare_shape.w, pr);

    // Slight noise breakup so the flare is not a perfect vector shape.
    let breakup = 0.75 + 0.25 * vnoise(vec2<f32>(theta * 6.0, r * 9.0 - age * 4.0));

    let energy = (spikes * 1.6 + cross_mask * 1.2 + core * 2.2) * breakup * env;
    let alpha = clamp(energy, 0.0, 1.0);
    if (alpha < 0.004) {
        var out2: FragmentOutput;
        out2.color = vec4<f32>(0.0);
        return out2;
    }

    // Color: white-hot core -> ice cyan spikes -> violet outer dissolve.
    let t_core = clamp(core * env * 2.0, 0.0, 1.0);
    let t_edge = clamp(spikes + cross_mask, 0.0, 1.0);
    var color = mix(hdr_edge_color.rgb, hdr_core_color.rgb, t_core);
    color = mix(color, dissolve_edge_color.rgb,
                smoothstep(0.6, 1.0, pr) * 0.7);
    color += hdr_core_color.rgb * cross_mask * 0.8;
    color *= intensity;

    var out: FragmentOutput;
    out.color = vec4<f32>(color, alpha);
    return out;
}
