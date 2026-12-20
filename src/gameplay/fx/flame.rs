//! 炎シェーダー素材のブレス火球（honoo_layers.glb 版）。
//!
//! `炎.blend` からエクスポートした `honoo_layers.glb`（平面.001〜004 の
//! 4枚の変位済みクアッド、ノード相対Transform付き）をブレス火球の
//! 見た目として使う。各プレーンに位相のずれた `FlameMaterial` を
//! 割り当て、ノイズスクロール＋フレネル＋炎.blend のカラーパンプ
//! （honoo_ramp.json を正規化した3ストップ）で Blender の炎に近い
//! 発色を再現する。
//!
//! パーティクルシステムは glTF にエクスポートされないため、
//! `bevy_hanabi` の軽量な火の粉エミッタを別途子に付けて補う
//! （`fx::particles::spawn_flame_embers`）。

use bevy::asset::Asset;
use bevy::gltf::GltfAssetLabel;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Mesh3d, MeshVertexBufferLayoutRef};
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::gameplay::constants::{FLAME_NOISE_GLB_PATH, HONOO_LAYERS_GLB};

/// honoo_layers.glb の有効プレーン数（平面.001〜004）。
const FLAME_LAYER_COUNT: usize = 4;

/// 炎ビジュアル全体に掛けるスケール倍率。
/// 親（DragonFireBlast）の DRAGON_FIRE_SCALE と成長スケールはそのまま
/// 継承し、ここでは追加の膨張を掛けない（= 1.0 が基準）。
const FLAME_SCALE: f32 = 1.0;

/// デフォルトのディザープレースメント振幅（ローカル単位）。
/// Blender Displace (strength=1.0, mid_level=0.5) を
/// 「うねり」として再現するための値。板が大きく波打つ程度に取る。
const FLAME_DISPLACEMENT: f32 = 0.14;

/// デフォルトの alpha カットオフ位置（シルエットを絞る閾値）。
/// 高めに取って板の四角い輪郭が出ないようにする。
const FLAME_ALPHA_CUTOFF: f32 = 0.38;

/// honoo_ramp.json の3ストップをピーク値 0.0363 で正規化した色。
/// (pos=0.1591 暗赤, pos=0.2864 ピークの深紅, pos=1.0000 赤紫) に対応。
/// WGSL 側でもストップ位置は同じ定数を使う。
fn normalized_ramp_stops() -> (LinearRgba, LinearRgba, LinearRgba) {
    (
        LinearRgba::new(0.0201 / 0.0363, 0.0028 / 0.0363, 0.0030 / 0.0363, 1.0),
        LinearRgba::new(0.0363 / 0.0363, 0.0062 / 0.0363, 0.0064 / 0.0363, 1.0),
        LinearRgba::new(0.0118 / 0.0363, 0.0003 / 0.0363, 0.0047 / 0.0363, 1.0),
    )
}

/// 炎シェーダー用のカスタムマテリアル。
/// `params` = (time, scroll_speed, fresnel_power, ramp_gain)
/// `shape`  = (alpha_cutoff, displacement_amp, noise_scale, mid_level)
/// `stop_*` = honoo_ramp.json の正規化済み3ストップ色。
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct FlameMaterial {
    #[uniform(0)]
    pub params: Vec4,
    #[uniform(1)]
    pub stop0: LinearRgba,
    #[uniform(2)]
    pub stop1: LinearRgba,
    #[uniform(3)]
    pub stop2: LinearRgba,
    #[uniform(4)]
    pub shape: Vec4,
    #[texture(5)]
    #[sampler(6)]
    pub noise_tex: Handle<Image>,
}

impl Material for FlameMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/flame.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/flame.wgsl".into()
    }

    fn alpha_mode(&self) -> bevy::material::AlphaMode {
        bevy::material::AlphaMode::Blend
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // 炎は両面表示＋深度書き込みOFFで、重なった殻が
        // 互いにクリップせず柔らかく重なるようにする。
        descriptor.primitive.cull_mode = None;
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

/// 炎マテリアル一式。GLBシーンは spawn 時に AssetServer から
/// 都度ロードする（AssetServer がキャッシュするため重複しない）。
#[derive(Resource, Default)]
pub struct FlameAssets {
    /// レイヤー順の FlameMaterial ハンドル（FLAME_LAYER_COUNT 個）。
    pub materials: Vec<Handle<FlameMaterial>>,
}

/// 炎アセット（4層分のマテリアル）を初期化するシステム。
/// 起動直後から走らせてブレス発射までにロードを終わらせる。
pub fn setup_flame_assets(
    asset_server: Res<AssetServer>,
    mut flame_assets: ResMut<FlameAssets>,
    mut flame_mats: ResMut<Assets<FlameMaterial>>,
) {
    if !flame_assets.materials.is_empty() {
        return;
    }

    // ノイズテクスチャ: Repeat + Linear フィルタで継ぎ目を防ぐ。
    // マテリアルはハンドルだけ先に作り、テクスチャは非同期で解決される。
    let noise_handle: Handle<Image> = asset_server
        .load_builder()
        .with_settings(|settings: &mut bevy::image::ImageLoaderSettings| {
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                address_mode_w: ImageAddressMode::Repeat,
                mag_filter: ImageFilterMode::Linear,
                min_filter: ImageFilterMode::Linear,
                mipmap_filter: ImageFilterMode::Linear,
                ..ImageSamplerDescriptor::linear()
            });
        })
        .load(FLAME_NOISE_GLB_PATH);

    let (stop0, stop1, stop2) = normalized_ramp_stops();
    for i in 0..FLAME_LAYER_COUNT {
        // 層ごとに位相とスクロール速度をずらし、
        // 4枚の重なりが「生きた炎」に見えるようにする。
        let phase = i as f32 * 0.37;
        let scroll = 1.3 + 0.25 * (i as f32 % 2.0);
        let fresnel_power = 2.2 + 0.2 * i as f32;
        flame_assets.materials.push(flame_mats.add(FlameMaterial {
            params: Vec4::new(phase, scroll, fresnel_power, 1.8),
            stop0,
            stop1,
            stop2,
            shape: Vec4::new(
                FLAME_ALPHA_CUTOFF,
                FLAME_DISPLACEMENT * (1.0 + 0.15 * i as f32),
                2.0 + 0.5 * i as f32,
                0.5, // mid_level（Blender Displace と同じ基準値）
            ),
            noise_tex: noise_handle.clone(),
        }));
    }
    info!("[Flame] materials ready: {} layers", FLAME_LAYER_COUNT);
}

/// GLBシーンの4プレーンへ FlameMaterial を割り当てるためのマーカー。
/// `applied` は既にマテリアルを割り当てたプレーン数。
#[derive(Component)]
pub struct FlameVisual {
    applied: usize,
}

/// 炎ブラストの見た目を honoo_layers.glb のシーンで構成する。
/// `parent`（DragonFireBlast エンティティ）の子としてスポーンし、
/// プレーンの相対TransformはGLBのノードTransformがそのまま効く。
/// アセット未準備なら何もしない（ダメージ判定には影響しない）。
pub fn spawn_flame_blast_visual(
    commands: &mut Commands,
    asset_server: &AssetServer,
    flame_assets: &FlameAssets,
    parent: Entity,
) {
    if flame_assets.materials.len() < FLAME_LAYER_COUNT {
        return;
    }
    commands.spawn((
        WorldAssetRoot(
            asset_server.load(GltfAssetLabel::Scene(0).from_asset(HONOO_LAYERS_GLB)),
        ),
        FlameVisual { applied: 0 },
        // GLB のプレーンは水平（XZ平面・法線+Y）なので、そのままだと
        // 横から見たとき紙切れのような薄い板にしか見えない。
        // X軸まわりに -90° 回して垂直（飛翔方向±Zを向く板）にし、
        // ±0.5 のXZオフセットが上下の層ズレとして効くようにする。
        Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
            .with_scale(Vec3::splat(FLAME_SCALE)),
        ChildOf(parent),
    ));
}

/// FlameVisual 配下の Mesh3d 子孫へ順に FlameMaterial を割り当てる。
/// GLBシーンは非同期展開されるため、プレーンが現れるたびに
/// 未割当のものへ次の層マテリアルを適用する。
pub fn apply_flame_materials(
    mut commands: Commands,
    children_q: Query<&Children>,
    mesh_q: Query<&Mesh3d>,
    layer_q: Query<(), With<FlameLayer>>,
    mut visual_q: Query<(Entity, &mut FlameVisual)>,
    flame_assets: Res<FlameAssets>,
) {
    if flame_assets.materials.is_empty() {
        return;
    }

    for (root, mut visual) in &mut visual_q {
        // 子孫を走査し、メッシュを持つエンティティを収集する。
        let mut meshes = Vec::new();
        collect_mesh_descendants(root, &children_q, &mesh_q, &mut meshes);
        if meshes.is_empty() {
            continue;
        }

        // 既に FlameLayer が付いた個体を数え、残りへ順に割り当てる。
        let mut done = 0usize;
        let mut pending = Vec::new();
        for entity in meshes {
            if layer_q.get(entity).is_ok() {
                done += 1;
            } else {
                pending.push(entity);
            }
        }
        for (k, entity) in pending.iter().enumerate() {
            let index = (done + k) % flame_assets.materials.len();
            commands.entity(*entity).insert((
                MeshMaterial3d::<FlameMaterial>(flame_assets.materials[index].clone()),
                FlameLayer,
            ));
        }
        visual.applied = done + pending.len();

        // 全プレーンに行き渡ったらマーカーを外して走査を止める。
        if pending.is_empty() && done >= FLAME_LAYER_COUNT {
            commands.entity(root).remove::<FlameVisual>();
        }
    }
}

/// FlameLayer 割当済みプレーンのマーカー。
#[derive(Component)]
pub(crate) struct FlameLayer;

/// `root` の子孫のうち Mesh3d を持つエンティティを `out` に集める。
fn collect_mesh_descendants(
    root: Entity,
    children_q: &Query<&Children>,
    mesh_q: &Query<&Mesh3d>,
    out: &mut Vec<Entity>,
) {
    let Ok(children) = children_q.get(root) else {
        return;
    };
    for child in children.iter() {
        if mesh_q.contains(child) {
            out.push(child);
        }
        collect_mesh_descendants(child, children_q, mesh_q, out);
    }
}

/// 全 FlameMaterial の time パラメータを進める。
/// マテリアルは全ブラストで共有するため、時間はグローバルに進める。
pub fn update_flame_time(
    time: Res<Time>,
    mut flame_mats: ResMut<Assets<FlameMaterial>>,
    flame_assets: Res<FlameAssets>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
) {
    // ポーズ中は炎の時間も止める（Time<Virtual>は止めない方式のため個別対応）。
    if pause_menu.open {
        return;
    }
    let dt = time.delta_secs();
    for handle in &flame_assets.materials {
        if let Some(mut mat) = flame_mats.get_mut(handle) {
            mat.params.x += dt;
        }
    }
}
