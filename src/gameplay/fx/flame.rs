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

use bevy::animation::AnimationPlayer;
use bevy::animation::graph::{AnimationGraph, AnimationGraphHandle, AnimationNodeIndex};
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

use crate::gameplay::constants::{
    DRAGON_FIRE_BAKED_GLB, FLAME_FLIPBOOK_TEXTURE, FLAME_NOISE_GLB_PATH, FLAME_PACKED_TEXTURE,
    FLAME_VOLUME_ATLAS, HONOO_LAYERS_GLB,
};

/// honoo_layers.glb の有効プレーン数（平面.001〜004）。
const FLAME_LAYER_COUNT: usize = 4;
const HYBRID_FLAME_CARD_GROUPS: usize = 12;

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
        LinearRgba::new(1.0, 0.0062 / 0.0363, 0.0064 / 0.0363, 1.0),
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

/// Blenderから生成した比較用テクスチャを描画するマテリアル。
/// `params` = (time, method[0=flipbook,1=packed,2=volume], columns, rows)
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct FlameComparisonMaterial {
    #[uniform(0)]
    pub params: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub texture: Handle<Image>,
}

impl Material for FlameComparisonMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/flame_comparison.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/flame_comparison.wgsl".into()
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
    pub baked_animation_graph: Option<AnimationGraphHandle>,
    pub baked_animation_node: Option<AnimationNodeIndex>,
    pub comparison_materials: Vec<Handle<FlameComparisonMaterial>>,
}

fn load_comparison_texture(
    asset_server: &AssetServer,
    path: &'static str,
    is_srgb: bool,
) -> Handle<Image> {
    asset_server
        .load_builder()
        .with_settings(move |settings: &mut bevy::image::ImageLoaderSettings| {
            settings.is_srgb = is_srgb;
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::ClampToEdge,
                address_mode_v: ImageAddressMode::ClampToEdge,
                address_mode_w: ImageAddressMode::ClampToEdge,
                mag_filter: ImageFilterMode::Linear,
                min_filter: ImageFilterMode::Linear,
                mipmap_filter: ImageFilterMode::Linear,
                ..ImageSamplerDescriptor::linear()
            });
        })
        .load(path)
}

/// 炎アセット（既存4層とBlender比較方式）を初期化するシステム。
/// 起動直後から走らせてブレス発射までにロードを終わらせる。
pub fn setup_flame_assets(
    asset_server: Res<AssetServer>,
    mut flame_assets: ResMut<FlameAssets>,
    mut flame_mats: ResMut<Assets<FlameMaterial>>,
    mut comparison_mats: ResMut<Assets<FlameComparisonMaterial>>,
    mut animation_graphs: ResMut<Assets<AnimationGraph>>,
    settings: Option<Res<crate::menu::settings::GameSettings>>,
) {
    let baked_flame_selected = settings.as_deref().is_some_and(|settings| {
        settings.dragon_flame_method == crate::menu::settings::DragonFlameMethod::BakedGlb
    });
    if baked_flame_selected && flame_assets.baked_animation_graph.is_none() {
        let mut graph = AnimationGraph::new();
        let node = graph.add_clip(
            asset_server.load(GltfAssetLabel::Animation(0).from_asset(DRAGON_FIRE_BAKED_GLB)),
            1.0,
            graph.root,
        );
        flame_assets.baked_animation_graph =
            Some(AnimationGraphHandle(animation_graphs.add(graph)));
        flame_assets.baked_animation_node = Some(node);
    }

    if flame_assets.comparison_materials.is_empty() {
        let flipbook = load_comparison_texture(&asset_server, FLAME_FLIPBOOK_TEXTURE, true);
        let packed = load_comparison_texture(&asset_server, FLAME_PACKED_TEXTURE, false);
        let volume = load_comparison_texture(&asset_server, FLAME_VOLUME_ATLAS, false);
        flame_assets.comparison_materials = vec![
            comparison_mats.add(FlameComparisonMaterial {
                params: Vec4::new(0.0, 0.0, 8.0, 8.0),
                texture: flipbook,
            }),
            comparison_mats.add(FlameComparisonMaterial {
                params: Vec4::new(0.0, 1.0, 1.0, 1.0),
                texture: packed,
            }),
            comparison_mats.add(FlameComparisonMaterial {
                params: Vec4::new(0.0, 2.0, 8.0, 4.0),
                texture: volume,
            }),
        ];
    }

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
        WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(HONOO_LAYERS_GLB))),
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

/// 既存の炎レイヤーを複数の独立したカード群として放出する比較方式。
pub fn spawn_hybrid_flame_cards(
    commands: &mut Commands,
    asset_server: &AssetServer,
    flame_assets: &FlameAssets,
    parent: Entity,
) {
    if flame_assets.materials.len() < FLAME_LAYER_COUNT {
        return;
    }

    for index in 0..HYBRID_FLAME_CARD_GROUPS {
        let phase = index as f32 * 2.399_963_1;
        let radial = Vec3::new(phase.cos(), phase.sin(), 0.0);
        let speed = 0.8 + (index % 4) as f32 * 0.18;
        let velocity = Vec3::Z * speed + radial * (0.25 + (index % 3) as f32 * 0.12);
        let age = (index % 4) as f32 * 0.06;
        let lifetime = 0.95 + (index % 5) as f32 * 0.12;
        let rotation = Quat::from_rotation_arc(Vec3::Z, velocity.normalize())
            * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
            * Quat::from_rotation_z(phase);
        let scale = 0.55 + (index % 4) as f32 * 0.12;

        commands.spawn((
            WorldAssetRoot(
                asset_server.load(GltfAssetLabel::Scene(0).from_asset(HONOO_LAYERS_GLB)),
            ),
            FlameVisual { applied: 0 },
            FlameCard {
                elapsed: age,
                lifetime,
                velocity,
                angular_velocity: if index % 2 == 0 { 1.4 } else { -1.1 },
                base_scale: scale,
                phase,
            },
            Transform::from_translation(radial * 0.18 + Vec3::Z * age * 0.6)
                .with_rotation(rotation)
                .with_scale(Vec3::splat(scale * (1.0 - age / lifetime))),
            ChildOf(parent),
        ));
    }
}

/// Blender生成素材を比較する炎カードをスポーンする。
/// フリップブックとパックドテクスチャは交差する3枚、ボリュームは1枚で表示する。
pub fn spawn_comparison_flame_blast_visual(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    flame_assets: &FlameAssets,
    parent: Entity,
    method: crate::menu::settings::DragonFlameMethod,
) {
    let Some((material_index, plane_count)) = (match method {
        crate::menu::settings::DragonFlameMethod::Flipbook => Some((0, 3)),
        crate::menu::settings::DragonFlameMethod::PackedTexture => Some((1, 3)),
        crate::menu::settings::DragonFlameMethod::VolumeRaymarch => Some((2, 1)),
        _ => None,
    }) else {
        return;
    };
    let Some(material) = flame_assets.comparison_materials.get(material_index) else {
        return;
    };

    let mesh = meshes.add(Plane3d::default().mesh().size(2.4, 2.4));
    let plane_rotation = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    for index in 0..plane_count {
        let spin = std::f32::consts::PI * index as f32 / plane_count as f32;
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_rotation(plane_rotation * Quat::from_rotation_y(spin)),
            ChildOf(parent),
        ));
    }
}

#[derive(Component)]
pub(crate) struct FlameCard {
    elapsed: f32,
    lifetime: f32,
    velocity: Vec3,
    angular_velocity: f32,
    base_scale: f32,
    phase: f32,
}

/// ハイブリッド方式の炎カード群を移流・回転させ、寿命で消す。
pub fn update_flame_cards(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    mut cards: Query<(Entity, &mut Transform, &mut FlameCard)>,
) {
    if pause_menu.open {
        return;
    }
    let dt = time.delta_secs();

    for (entity, mut transform, mut card) in &mut cards {
        card.elapsed += dt;
        if card.elapsed >= card.lifetime {
            commands.entity(entity).despawn();
            continue;
        }

        let wind = Vec3::new(
            (card.elapsed * 2.1 + card.phase).sin(),
            (card.elapsed * 1.7 + card.phase * 0.7).cos(),
            0.0,
        ) * 0.35;
        card.velocity += wind * dt;
        card.velocity *= (1.0 - 0.4 * dt).max(0.0);
        transform.translation += card.velocity * dt;

        let direction = card.velocity.normalize_or_zero();
        if direction != Vec3::ZERO {
            transform.rotation = Quat::from_rotation_arc(Vec3::Z, direction)
                * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
                * Quat::from_rotation_z(card.phase + card.angular_velocity * card.elapsed);
        }

        let age = card.elapsed / card.lifetime;
        let growth = (card.elapsed / 0.12).clamp(0.0, 1.0);
        let fade = if age > 0.72 { (1.0 - age) / 0.28 } else { 1.0 };
        transform.scale = Vec3::splat(card.base_scale * growth * fade);
    }
}

/// ベイク済みGLBの炎を火炎ブラストの子としてスポーンする。
pub fn spawn_baked_flame_blast_visual(
    commands: &mut Commands,
    asset_server: &AssetServer,
    parent: Entity,
) {
    commands.spawn((
        WorldAssetRoot(
            asset_server.load(GltfAssetLabel::Scene(0).from_asset(DRAGON_FIRE_BAKED_GLB)),
        ),
        BakedFlameVisual,
        Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
        ChildOf(parent),
    ));
}

#[derive(Component)]
pub(crate) struct BakedFlameVisual;

/// ベイクGLBのシーン展開後、AnimationPlayerを持つノードで炎アニメーションを再生する。
pub fn play_baked_flame_animations(
    mut commands: Commands,
    children_q: Query<&Children>,
    visual_q: Query<Entity, With<BakedFlameVisual>>,
    mut animation_players: Query<(
        Entity,
        &mut AnimationPlayer,
        Option<&mut AnimationTransitions>,
        Option<&AnimationGraphHandle>,
    )>,
    flame_assets: Res<FlameAssets>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
) {
    let (Some(graph), Some(node)) = (
        flame_assets.baked_animation_graph.as_ref(),
        flame_assets.baked_animation_node,
    ) else {
        return;
    };

    for root in &visual_q {
        let mut entities = vec![root];
        collect_entity_descendants(root, &children_q, &mut entities);
        for entity in entities {
            let Ok((animation_entity, mut player, transitions, current_graph)) =
                animation_players.get_mut(entity)
            else {
                continue;
            };
            if current_graph.is_none_or(|current| current.0 != graph.0) {
                player.stop_all();
                commands
                    .entity(animation_entity)
                    .insert((graph.clone(), AnimationTransitions::default()));
                continue;
            }
            let Some(mut transitions) = transitions else {
                commands
                    .entity(animation_entity)
                    .insert(AnimationTransitions::default());
                continue;
            };
            if pause_menu.open {
                player.pause_all();
                continue;
            }
            player.resume_all();
            if transitions.get_main_animation() != Some(node) {
                transitions
                    .play(&mut player, node, std::time::Duration::ZERO)
                    .repeat();
            }
        }
    }
}

fn collect_entity_descendants(root: Entity, children_q: &Query<&Children>, out: &mut Vec<Entity>) {
    let Ok(children) = children_q.get(root) else {
        return;
    };
    for child in children.iter() {
        out.push(child);
        collect_entity_descendants(child, children_q, out);
    }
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
            if visual.applied == 0 {
                info!("[Flame] no mesh descendants under {:?} yet", root);
            }
            continue;
        }
        info!("[Flame] apply: root={:?} meshes={}", root, meshes.len());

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

/// Blender比較方式で共有するシェーダー時間を更新する。
pub fn update_flame_comparison_time(
    time: Res<Time>,
    mut comparison_mats: ResMut<Assets<FlameComparisonMaterial>>,
    flame_assets: Res<FlameAssets>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
) {
    if pause_menu.open {
        return;
    }
    let dt = time.delta_secs();
    for handle in &flame_assets.comparison_materials {
        if let Some(mut material) = comparison_mats.get_mut(handle) {
            material.params.x += dt;
        }
    }
}
