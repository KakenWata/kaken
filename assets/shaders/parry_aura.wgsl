// Parry aura energy-shell shader (ParryAuraMaterial).
//
// プレイヤーのスキンドメッシュを複製した「外殻」メッシュに適用する。
// キャラクター本体のマテリアルは一切変更しない。
//
// 頂点: バインドポーズ空間で法線方向へ膨張させてから skin_model で
//       骨格変形するため、アニメーションへ完全追従しつつ表面から
//       浮いた殻になる（Z-fighting 回避）。
// フラグメント: Fresnel リム + 3D ノイズの流動パターン + HDR
//       オレンジ/金。AlphaMode::Add（premultiplied blend）のため
//       alpha=0 で純加算となり、背後のキャラクターを暗くしない。
//
// uniforms (binding 0): aura_params = (intensity, time, inflate, noise_scale)
// uniforms (binding 1): hdr_core_color  = 白熱コア色（HDR）
// uniforms (binding 2): hdr_edge_color  = 橙エッジ色（HDR）
// uniforms (binding 3): aura_shape = (fresnel_power, flow_speed,
//                                    noise_amount, vertical_fade)

#import bevy_pbr::{
    mesh_functions,
    mesh_view_bindings::view,
    skinning,
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    view_transformations::position_world_to_clip,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> aura_params: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> hdr_core_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> hdr_edge_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> aura_shape: vec4<f32>;

fn hash33(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn vnoise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let n000 = hash33(i);
    let n100 = hash33(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash33(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash33(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash33(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash33(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash33(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash33(i + vec3<f32>(1.0, 1.0, 1.0));
    let x00 = mix(n000, n100, u.x);
    let x10 = mix(n010, n110, u.x);
    let x01 = mix(n001, n101, u.x);
    let x11 = mix(n011, n111, u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z);
}

fn fbm3(p: vec3<f32>, octaves: i32) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var q = p;
    for (var i = 0; i < 4; i++) {
        if (i >= octaves) { break; }
        sum += vnoise3(q) * amp;
        q = q * 2.07 + vec3<f32>(13.7, 5.1, 9.3);
        amp *= 0.5;
    }
    return sum;
}

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;

    var position = in.position;
    var normal = vec3<f32>(0.0, 1.0, 0.0);
#ifdef VERTEX_NORMALS
    normal = in.normal;
#endif
    // バインドポーズ空間で外側へ膨張。スキニング前にずらすことで
    // 変形後も一様な肉厚の殻になる。
    position += normal * aura_params.z;

    var world_from_local: mat4x4<f32>;
#ifdef SKINNED
    world_from_local = skinning::skin_model(
        in.joint_indices, in.joint_weights, in.instance_index);
#else
    world_from_local = mesh_functions::get_world_from_local(in.instance_index);
#endif

    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local, vec4<f32>(position, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
#ifdef VERTEX_NORMALS
#ifdef SKINNED
    out.world_normal = skinning::skin_normals(world_from_local, normal);
#else
    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        normal, in.instance_index);
#endif
#endif
#ifdef VERTEX_UVS_A
    out.uv = in.uv;
#endif
#ifdef VERTEX_COLORS
    out.color = in.color;
#endif
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    var out: FragmentOutput;

    var n = vec3<f32>(0.0, 1.0, 0.0);
#ifdef VERTEX_NORMALS
    n = normalize(in.world_normal);
#endif
    let vdir = normalize(view.world_position - in.world_position.xyz);
    // 両面描画のため abs でリムを取る（背面シルエットも発光させる）。
    let ndv = clamp(abs(dot(n, vdir)), 0.0, 1.0);
    let fres = pow(1.0 - ndv, aura_shape.x);

    // 世界座標ベースの流動ノイズ（メッシュ UV に依存しない）。
    let flow_t = aura_params.y * aura_shape.y;
    let np = in.world_position.xyz * aura_params.w
        + vec3<f32>(0.0, flow_t * 0.7, -flow_t * 0.4);
    let nse = fbm3(np, 3);
    let flow = 0.55 + 0.45 * nse;

    // リムを主役に、ノイズで揺らぐ内側の淡い発光＋ごく薄い体内グローで
    // シルエット全体がエネルギーに包まれていることを読めるようにする。
    var energy = fres * flow + nse * fres * fres * aura_shape.z + nse * 0.10;
    // 頭頂→足元でわずかに減衰させ、下半身のべたつきを抑える。
    energy *= mix(1.0, aura_shape.w, clamp(in.world_position.y, 0.0, 1.0));
    energy *= aura_params.x;
    if (energy < 0.004) {
        out.color = vec4<f32>(0.0);
        return out;
    }

    // 白熱コア→橙エッジのグラデーション。リムが強いほど白に寄せる。
    let core_mix = clamp(fres * (0.6 + 0.4 * nse), 0.0, 1.0);
    var color = mix(hdr_edge_color.rgb, hdr_core_color.rgb, core_mix);
    color *= energy;

    // Add (premultiplied): alpha=0 で純加算。背後のキャラを暗くしない。
    // KAKEN_AURA_DEBUG 時は AlphaMode::Blend で alpha=energy の
    // 不透明度合成になり、発色確認が容易になる。
    out.color = vec4<f32>(color, clamp(energy, 0.0, 1.0));
    return out;
}
