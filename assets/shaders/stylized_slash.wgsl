// Stylized sword-slash hero shader (SlashMaterial).
// Designed for the curved crescent ribbon produced by
// `vfx::meshes::slash_ribbon_mesh`.
//
// UV contract: u = 0..1 along the arc (0 = swing tail, 1 = tip),
//             v = 0..1 across the band thickness (0.5 = center line).
//
// uniforms (binding 0): slash_params = (progress, time, noise_scale, noise_speed)
// uniforms (binding 1..3): hdr_core_color / hdr_edge_color / dissolve_edge_color (HDR, may exceed 1.0)
// uniforms (binding 4): slash_shape = (edge_softness, streak_freq, dissolve_depth, intensity)
//
// All noise is procedural (hash value noise + FBM). No texture dependency.

#import bevy_pbr::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    view_transformations::position_world_to_clip,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> slash_params: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> hdr_core_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> hdr_edge_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> dissolve_edge_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<uniform> slash_shape: vec4<f32>;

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

fn fbm(p: vec2<f32>, octaves: i32) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var freq = 1.0;
    var q = p;
    for (var i = 0; i < 4; i++) {
        if (i >= octaves) { break; }
        sum += vnoise(q) * amp;
        q = q * 2.03 + vec2<f32>(17.7, 9.2);
        amp *= 0.5;
        freq *= 2.0;
    }
    return sum;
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
    let u = in.uv.x;
    let v = in.uv.y;
    let t = slash_params.y;
    let head = slash_params.x;              // 0..1 sweep progress
    let nscale = slash_params.z;            // noise_scale
    let nspeed = slash_params.w;            // noise_speed

    // Distance from band center (0 = center line, 1 = either edge).
    let d = abs(v - 0.5) * 2.0;

    // Directional streak noise scrolling along the arc (u axis).
    let streak = fbm(
        vec2<f32>(u * slash_shape.y * nscale - t * nspeed * 2.2,
                  v * 6.5 * nscale), 4);
    // Fine grain used for edge erosion.
    let fine = vnoise(
        vec2<f32>(u * 46.0 * nscale - t * nspeed * 3.1,
                  v * 34.0 * nscale + t * 0.7));

    // --- Sweep reveal: pixels with u > head are still invisible. ---
    // Thin transition band forms the leading edge of the slash.
    let reveal = 1.0 - smoothstep(head - 0.015, head + 0.01, u);
    let head_band = exp(-abs(u - head) * 26.0);

    // --- Edge erosion dissolve: the tail (small u) crumbles away ---
    // trail = 0 at the leading head, grows toward the tail.
    let trail = max(head - u, 0.0);
    let dissolve_depth = max(slash_shape.z, 0.001);
    // Normalized position inside the eroding zone (0 near head, 1 deep tail).
    let erode_t = clamp(trail / (head * dissolve_depth + 0.0001), 0.0, 1.0);
    // Hard cutout: survival threshold drops as erosion advances.
    let survive = step(fine * 0.75 + streak * 0.25, mix(0.96, 0.04, erode_t));

    // --- Band edge mask (crisp stylized edge). ---
    let softness = clamp(slash_shape.x, 0.005, 0.5);
    let edge_mask = smoothstep(1.0, 1.0 - softness, d);

    let alpha = reveal * edge_mask * survive * (0.45 + 0.55 * streak);
    if (alpha < 0.004) {
        var out: FragmentOutput;
        out.color = vec4<f32>(0.0);
        return out;
    }

    // --- HDR color ramp: white-hot core -> ice cyan -> sapphire/violet rim ---
    let core = (1.0 - smoothstep(0.0, 0.55, d)) * (0.55 + 0.45 * streak);
    let rim = smoothstep(0.45, 0.95, d);
    var color = mix(hdr_edge_color.rgb, hdr_core_color.rgb, clamp(core, 0.0, 1.0));
    color = mix(color, dissolve_edge_color.rgb, rim * 0.9);
    // Hot filaments along bright streaks + leading edge lip.
    color += hdr_core_color.rgb *
        (head_band * 1.4 + smoothstep(0.78, 1.0, streak) * 0.4);
    color *= slash_shape.w;

    var out: FragmentOutput;
    out.color = vec4<f32>(color, alpha);
    return out;
}
