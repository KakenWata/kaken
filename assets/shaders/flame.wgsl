// 炎シェーダー（FlameMaterial 用、頂点＋フラグメント両方）。
// honoo_layers.glb（炎.blend の平面.001〜004）に適用し、
// 2枚のスクロールノイズ＋フレネル＋honoo_ramp.json の3ストップ
// カラーパンプで Blender の炎に近い発色を再現する。
//
// params = (time, scroll_speed, fresnel_power, ramp_gain)
// stop0..2 = 正規化済みランプ色（ストップ位置 0.1591 / 0.2864 / 1.0）
// shape    = (alpha_cutoff, displacement_amp, noise_scale, mid_level)

#import bevy_pbr::{
    mesh_functions,
    mesh_view_bindings::view,
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    view_transformations::position_world_to_clip,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> flame_params: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> stop0_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> stop1_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> stop2_color: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<uniform> flame_shape: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var noise_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var noise_sampler: sampler;

// ランプのストップ位置（honoo_ramp.json と同じ値）。
const RAMP_P0: f32 = 0.1591;
const RAMP_P1: f32 = 0.2864;
const RAMP_P2: f32 = 1.0;

fn noise_sample(uv: vec2<f32>, lod: f32) -> f32 {
    return textureSampleLevel(noise_tex, noise_sampler, uv, lod).r;
}

// 3ストップのグラデーション。範囲外は端の色でクランプする。
fn ramp(t: f32) -> vec3<f32> {
    if (t <= RAMP_P0) {
        return stop0_color.rgb;
    }
    if (t <= RAMP_P1) {
        return mix(stop0_color.rgb, stop1_color.rgb,
                   (t - RAMP_P0) / (RAMP_P1 - RAMP_P0));
    }
    return mix(stop1_color.rgb, stop2_color.rgb,
               clamp((t - RAMP_P1) / (RAMP_P2 - RAMP_P1), 0.0, 1.0));
}

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    var vertex = in;

    let world_from_local = mesh_functions::get_world_from_local(in.instance_index);

#ifdef VERTEX_NORMALS
    // Blender Displace 相当のうねり。mid_level を中心に
    // ノイズで法線方向へ小さく変位させる（両側に振れる）。
    var disp_uv = in.position.xz;
#ifdef VERTEX_UVS_A
    disp_uv = in.uv;
#endif
    let t = flame_params.x * flame_params.y;
    let n = noise_sample(
        disp_uv * flame_shape.z + vec2<f32>(0.0, -t), 0.0);
    let disp = (n - flame_shape.w) * flame_shape.y;
    vertex.position += vertex.normal * disp;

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
#ifdef VERTEX_UVS_B
    out.uv_b = vertex.uv_b;
#endif
#ifdef VERTEX_TANGENTS
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(
        world_from_local, vertex.tangent, in.instance_index);
#endif
#ifdef VERTEX_COLORS
    out.color = vertex.color;
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = in.instance_index;
#endif

    return out;
}

@fragment
fn fragment(
    @builtin(front_facing) is_front: bool,
    in: VertexOutput,
) -> FragmentOutput {
    // 法線は両面表示なので裏面では反転させる。
    var normal = normalize(in.world_normal);
    if !is_front {
        normal = -normal;
    }

    let view_dir = normalize(view.world_position - in.world_position.xyz);
    let ndv = clamp(abs(dot(normal, view_dir)), 0.0, 1.0);
    let fresnel = pow(1.0 - ndv, flame_params.z);

    // UVが欠けている場合はワールド座標由来の疑似UVにフォールバック。
    var uv = in.uv;
    if all(uv == vec2<f32>(0.0)) {
        uv = in.world_position.xz * 0.5 + in.world_position.yy * 0.25;
    }

    // 2系統のスクロールノイズ（上昇気流＋斜めドリフト）。
    let t = flame_params.x * flame_params.y;
    let n1 = noise_sample(uv * vec2<f32>(2.0, 3.0) + vec2<f32>(0.0, -t), 0.0);
    let n2 = noise_sample(uv * vec2<f32>(3.5, 2.5) + vec2<f32>(t * 0.6, -t * 1.4), 0.0);
    let noise = clamp(n1 * 0.65 + n2 * 0.35, 0.0, 1.0);

    // ノイズ＋フレネルを熱量(0..1)に変換し、ランプ位置へマップする。
    // ノイズを主成分にして形を炎らしくし、フレネルは縁の補助に留める
    // （フレネルを強く効かせると板のシルエット全体が発光して
    // 「白い布」のような見た目になる）。
    let heat = clamp(noise * 0.85 + fresnel * 0.30, 0.0, 1.0);
    let ramp_t = clamp(heat * 1.15, 0.0, 1.0);
    var color = ramp(ramp_t) * flame_params.w;

    // 高温核：熱量が高い領域を白黄へ寄せる。
    // Blender 側は白い Emission が核になっているため、
    // 暗赤ランプだけでは「燃えている」熱さが出ない。
    let core_mix = smoothstep(0.55, 0.95, heat);
    color = mix(color, vec3<f32>(1.15, 0.70, 0.30) * flame_params.w * 0.8, core_mix * 0.85);

    // アルファは主にノイズで形作り、alpha_cutoff で
    // シルエットを炎の舌状に絞る。フレネルの縁発光は弱めにする。
    let alpha = smoothstep(flame_shape.x, flame_shape.x + 0.30, heat)
        * (0.30 + 0.70 * noise)
        * (0.35 + 0.65 * fresnel);

    var out: FragmentOutput;
    out.color = vec4<f32>(color, alpha);
    return out;
}
