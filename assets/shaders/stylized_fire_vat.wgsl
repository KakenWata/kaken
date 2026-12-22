// Stylized Blender-fire hero shader (BlenderFireMaterial).
// Reconstructs animated Blender fire with two interchangeable paths:
//
//   mode 0 (procedural): domain-warped FBM vertex displacement +
//       multi-stop ColorRamp fragment shading. Zero texture dependency.
//   mode 1 (VAT): per-vertex position offsets reconstructed on the GPU
//       from a position/normal texture pair baked by
//       `tools/export_vat_or_frames.py`, with smooth frame interpolation.
//
// VAT UV contract (mode 1): mesh uv.x must encode the vertex index as
//   u = (vertex_index + 0.5) / vertex_count  (unique per vertex),
//   and vat_params = (vertex_count, frame_count, pos_amplitude, normal_weight).
//   The VAT position texture stores offsets normalized to [-1, 1] in RGB
//   (decoded as (tex * 2 - 1) * pos_amplitude) applied along the vertex
//   normal. The normal texture stores normals as (n * 0.5 + 0.5).
//
// uniforms (binding 0):  fire_params = (time, mode, intensity, playback_speed)
// uniforms (binding 1):  fire_shape  = (noise_scale, warp_amount, ramp_softness, emission_gain)
// uniforms (binding 2):  fire_extra  = (procedural_amp, fresnel_power, alpha_cutoff, spare)
// uniforms (binding 3):  vat_params  = (vertex_count, frame_count, pos_amplitude, normal_weight)
// uniforms (binding 4):  ramp_pos    = stop positions (x0..x3)
// uniforms (binding 5..8): stop0..stop3 HDR colors (LinearRgba, may exceed 1.0)
// bindings 9..12: vat_pos texture/sampler, vat_nrm texture/sampler (mode 1)

#import bevy_pbr::{
    mesh_functions,
    mesh_view_bindings::view,
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    view_transformations::position_world_to_clip,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> fire_params: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> fire_shape: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> fire_extra: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> vat_params: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<uniform> ramp_pos: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var<uniform> stop0_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var<uniform> stop1_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var<uniform> stop2_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var<uniform> stop3_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(9) var vat_pos_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(10) var vat_pos_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(11) var vat_nrm_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(12) var vat_nrm_sampler: sampler;

fn hash13(p: vec3<f32>) -> f32 {
    var p3 = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    p3 += dot(p3, p3.yxz + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn vnoise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let n000 = hash13(i);
    let n100 = hash13(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash13(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash13(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash13(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash13(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash13(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash13(i + vec3<f32>(1.0, 1.0, 1.0));
    let x00 = mix(n000, n100, u.x);
    let x10 = mix(n010, n110, u.x);
    let x01 = mix(n001, n101, u.x);
    let x11 = mix(n011, n111, u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z);
}

fn vnoise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm3(p: vec3<f32>, octaves: i32) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var q = p;
    for (var i = 0; i < 4; i++) {
        if (i >= octaves) { break; }
        sum += vnoise3(q) * amp;
        q = q * 2.03 + vec3<f32>(11.3, 7.1, 5.9);
        amp *= 0.5;
    }
    return sum;
}

fn fbm2(p: vec2<f32>, octaves: i32) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var q = p;
    for (var i = 0; i < 4; i++) {
        if (i >= octaves) { break; }
        sum += vnoise2(q) * amp;
        q = q * 2.03 + vec2<f32>(7.7, 3.1);
        amp *= 0.5;
    }
    return sum;
}

// Sample VAT position offset for one frame index. Returns xyz offset in
// [-1,1] space (before pos_amplitude scaling).
fn vat_sample(frame: f32, u: f32) -> vec4<f32> {
    let vcoord = (frame + 0.5) / vat_params.y;
    return textureSampleLevel(vat_pos_tex, vat_pos_sampler,
                              vec2<f32>(u, vcoord), 0.0);
}

fn vat_sample_nrm(frame: f32, u: f32) -> vec4<f32> {
    let vcoord = (frame + 0.5) / vat_params.y;
    return textureSampleLevel(vat_nrm_tex, vat_nrm_sampler,
                              vec2<f32>(u, vcoord), 0.0);
}

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    var vertex = in;
    let world_from_local = mesh_functions::get_world_from_local(in.instance_index);
    let t = fire_params.x;

#ifdef VERTEX_NORMALS
    if (fire_params.y < 0.5) {
        // --- Mode 0: procedural domain-warped FBM displacement ---
        let p = in.position * fire_shape.x;
        let q = vec3<f32>(
            fbm3(p + vec3<f32>(0.0, 0.0, -t * 0.55), 3),
            fbm3(p + vec3<f32>(5.2, 1.3, -t * 0.45), 3),
            fbm3(p + vec3<f32>(1.3, 4.1, -t * 0.35), 3));
        let w = fbm3(p + q * fire_shape.y * 2.4
                          + vec3<f32>(0.0, -t * 0.7, 0.0), 4);
        vertex.position += vertex.normal * ((w - 0.5) * fire_extra.x);
    } else {
        // --- Mode 1: VAT reconstruction with frame interpolation ---
        // Full 3-axis offset decoded from the baked position texture.
        let u = clamp(in.uv.x, 0.0, 1.0);
        let ft = t * vat_params.w;
        let fcount = max(vat_params.y, 1.0);
        let f0 = floor(ft);
        let f1 = min(f0 + 1.0, fcount - 1.0);
        let fr = clamp(ft - f0, 0.0, 1.0);
        let off = mix(vat_sample(f0, u).rgb, vat_sample(f1, u).rgb, fr)
            * 2.0 - vec3<f32>(1.0);
        vertex.position += off * vat_params.z;
    }

    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        vertex.normal, in.instance_index);
#endif

#ifdef VERTEX_POSITIONS
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local, vec4<f32>(vertex.position, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
#endif
#ifdef VERTEX_UVS_A
    out.uv = vertex.uv;
#endif
    return out;
}

// 4-stop ColorRamp with configurable stop positions (Blender parity).
fn color_ramp(t: f32) -> vec3<f32> {
    let x0 = ramp_pos.x;
    let x1 = ramp_pos.y;
    let x2 = ramp_pos.z;
    let x3 = ramp_pos.w;
    if (t <= x0) { return stop0_color.rgb; }
    if (t <= x1) {
        return mix(stop0_color.rgb, stop1_color.rgb,
                   (t - x0) / max(x1 - x0, 1e-4));
    }
    if (t <= x2) {
        return mix(stop1_color.rgb, stop2_color.rgb,
                   (t - x1) / max(x2 - x1, 1e-4));
    }
    if (t <= x3) {
        return mix(stop2_color.rgb, stop3_color.rgb,
                   (t - x2) / max(x3 - x2, 1e-4));
    }
    return stop3_color.rgb;
}

@fragment
fn fragment(
    @builtin(front_facing) is_front: bool,
    in: VertexOutput,
) -> FragmentOutput {
    var normal = normalize(in.world_normal);
    if !is_front {
        normal = -normal;
    }
    let view_dir = normalize(view.world_position - in.world_position.xyz);
    let ndv = clamp(abs(dot(normal, view_dir)), 0.0, 1.0);
    let fresnel = pow(1.0 - ndv, fire_extra.y);

    // Pseudo-UV fallback for meshes without usable UVs.
    var uv = in.uv;
    if all(uv == vec2<f32>(0.0)) {
        uv = in.world_position.xz * 0.6 + in.world_position.yy * 0.3;
    }

    let t = fire_params.x;
    // Rising, domain-warped noise field (Mapping/Noise node equivalent).
    let warp = fbm2(uv * fire_shape.x * 0.5 + vec2<f32>(t * 0.11, -t * 0.23), 3);
    let n = fbm2(
        uv * fire_shape.x + vec2<f32>(0.0, -t * fire_shape.x * 0.35)
            + vec2<f32>(warp, -warp) * fire_shape.y * 2.0, 4);

    // Flicker: layered sines + hash jitter for organic emission.
    let flicker = 0.82
        + 0.10 * sin(t * 11.7)
        + 0.06 * sin(t * 23.3 + 1.7)
        + 0.04 * (hash21(vec2<f32>(floor(t * 24.0), 3.7)) - 0.5);

    var heat = clamp(n * 0.9 + fresnel * 0.35, 0.0, 1.0);
    // VAT mode adds subtle normal-based shading from the baked normals.
    if (fire_params.y > 0.5 && fire_params.y < 1.5) {
        let ft = t * vat_params.w;
        let f0 = floor(ft);
        let f1 = min(f0 + 1.0, vat_params.y - 1.0);
        let fr = clamp(ft - f0, 0.0, 1.0);
        let u = clamp(in.uv.x, 0.0, 1.0);
        let nrm = mix(vat_sample_nrm(f0, u).rgb, vat_sample_nrm(f1, u).rgb, fr);
        let bent = normalize(nrm * 2.0 - vec3<f32>(1.0));
        let vat_light = clamp(dot(bent, vec3<f32>(0.4, 0.8, 0.6)), 0.0, 1.0);
        heat = clamp(heat * (0.75 + 0.5 * vat_light), 0.0, 1.0);
    }

    let ramp_t = clamp(heat * (1.0 + fire_shape.z * 0.2), 0.0, 1.0);
    var color = color_ramp(ramp_t) * fire_shape.w * fire_params.z * flicker;

    // White-hot core where heat saturates (Blender emission peak).
    let core = smoothstep(0.72, 1.0, heat);
    color = mix(color, vec3<f32>(1.3, 0.85, 0.45) * fire_params.z * flicker,
                core * 0.8);

    // Hard-ish alpha cutoff matching Blender's clip threshold.
    let cutoff = fire_extra.z;
    let alpha = smoothstep(cutoff - 0.06, cutoff + 0.10,
                           heat * 0.7 + n * 0.3);
    if (alpha < 0.004) {
        var out0: FragmentOutput;
        out0.color = vec4<f32>(0.0);
        return out0;
    }

    var out: FragmentOutput;
    out.color = vec4<f32>(color, alpha);
    return out;
}
