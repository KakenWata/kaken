// Stylized shockwave / ice-nova hero shader (ShockwaveMaterial).
// Designed for the polar dome produced by
// `vfx::meshes::shockwave_dome_mesh` (also usable on any mesh whose
// UV encodes polar coordinates: u = angle 0..1, v = radius 0..1).
//
// uniforms (binding 0): shock_params = (progress, time, intensity, ring_width)
// uniforms (binding 1..3): hdr_core_color / hdr_edge_color / dissolve_edge_color (HDR)
// uniforms (binding 4): shock_shape = (fracture_scale, fresnel_power, dissolve_amount, fill_glow)

#import bevy_pbr::{
    mesh_functions,
    mesh_view_bindings::view,
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    view_transformations::position_world_to_clip,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> shock_params: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> hdr_core_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> hdr_edge_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> dissolve_edge_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<uniform> shock_shape: vec4<f32>;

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
    var q = p;
    for (var i = 0; i < 4; i++) {
        if (i >= octaves) { break; }
        sum += vnoise(q) * amp;
        q = q * 2.03 + vec2<f32>(11.3, 7.1);
        amp *= 0.5;
    }
    return sum;
}

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(in.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local, vec4<f32>(in.position, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    out.uv = in.uv;
#ifdef VERTEX_NORMALS
    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        in.normal, in.instance_index);
#endif
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let theta = in.uv.x * 6.2831853;
    let r = in.uv.y;                       // 0 = center, 1 = outer rim
    let t = shock_params.y;
    let prog = shock_params.x;             // 0..1 expansion progress
    let width = max(shock_params.w, 0.005);

    // Expanding ring position in UV-radius space.
    let ring = clamp(prog, 0.0, 1.0);
    let band = exp(-pow((r - ring) / width, 2.0));

    // Radial fracture spokes: angular frequency warped by noise.
    let warp = (fbm(vec2<f32>(theta * 2.0, r * 7.0 - t * 2.5), 3) - 0.5) * 2.4;
    let spoke = pow(
        abs(sin((theta + warp) * shock_shape.x * 3.14159265)), 6.0);

    // Fresnel rim glow on the dome surface.
    var ndv = 0.5;
#ifdef VERTEX_NORMALS
    let n = normalize(in.world_normal);
    let vdir = normalize(view.world_position - in.world_position.xyz);
    ndv = clamp(abs(dot(n, vdir)), 0.0, 1.0);
#endif
    let fres = pow(1.0 - ndv, shock_shape.y);

    // Dissolve: outer edge crumbles with noise as the wave expands.
    let dn = fbm(vec2<f32>(theta * shock_shape.x * 0.9, r * 11.0 - t * 3.0), 3);
    let dissolve = step(dn, mix(0.92, 0.12, prog) * (1.0 - shock_shape.z * 0.4));

    // Fading with expansion; inner fill glow dies out early.
    let fade = pow(1.0 - prog, 0.65);
    let inner = exp(-r * 3.5) * (1.0 - prog) * shock_shape.w;

    let energy = band * (0.35 + 0.65 * spoke) + inner * 0.6 + fres * band * 0.8;
    let alpha = clamp(energy * fade * dissolve, 0.0, 1.0);
    if (alpha < 0.004) {
        var out: FragmentOutput;
        out.color = vec4<f32>(0.0);
        return out;
    }

    // Color: white-hot crest -> ice cyan body -> violet dissolve rim.
    let crest = smoothstep(0.55, 1.0, band * (0.5 + 0.5 * spoke));
    var color = mix(hdr_edge_color.rgb, hdr_core_color.rgb, crest);
    color = mix(color, dissolve_edge_color.rgb,
                smoothstep(0.75, 1.0, r + dn * 0.15) * 0.8);
    color += hdr_core_color.rgb * fres * band * 0.6;
    color *= shock_params.z;

    var out: FragmentOutput;
    out.color = vec4<f32>(color, alpha);
    return out;
}
