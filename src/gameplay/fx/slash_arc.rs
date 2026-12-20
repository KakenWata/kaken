//! 近接攻撃（左クリックの剣振り）に合わせて `swordEffect.png` の
//! 円弧スラッシュをビルボード表示する。
//!
//! `SwordAttack` が付いた剣エンティティを監視し、攻撃ゾーンの中心に
//! カメラ向きの半透明クアッドを1枚追従させる。フェードとスケールは
//! 攻撃タイマーの進行度（`SwordAttack::timer`）に連動する。
//!
//! テクスチャは円弧が画像中央からずれているため、メッシュのUVで
//! 円弧が収まる領域だけを切り出している（`UV_WINDOW` 参照）。

use bevy::mesh::Indices;
use bevy::prelude::*;
use bevy::render::render_resource::PrimitiveTopology;

use crate::gameplay::constants::{GREAT_SWORD_ATTACK_ANIMS, SWORD_SLASH_ARC_FX};
use crate::gameplay::player::attack::{
    SwordAttack, sword_attack_offset, sword_attack_zone,
};
use crate::gameplay::player::weapon::HeldSword;
use crate::gameplay::{GameplayEntity, PauseMenuState, Player};

/// 円弧スラッシュのクアッド一辺（メートル）。
const SLASH_ARC_SIZE: f32 = 2.6;

/// `swordEffect.png`（1800x1800）内で円弧が占めるUV窓。
/// 画像をピクセル解析した結果、アルファ重心は (631,1031) ≒ uv(0.35,0.57)、
/// 半径は約560px ≒ 0.31uv。窓はその周囲を少し余裕を持って切り出す。
/// 左右非対称に見える場合はここの値を調整する。
const UV_WINDOW_MIN: Vec2 = Vec2::new(0.005, 0.225);
const UV_WINDOW_MAX: Vec2 = Vec2::new(0.705, 0.925);

/// 円弧クアッドの追従元となる剣攻撃エンティティと、フェード用マテリアル。
#[derive(Component)]
pub struct SlashArcFx {
    pub sword: Entity,
    pub material: Handle<StandardMaterial>,
}

/// 円弧クアッド用の共有アセット（初回使用時に遅延構築）。
/// マテリアルは複製の元になるテンプレート値として保持する
/// （フェード用に攻撃ごとへ `materials.add(template.clone())` する）。
#[derive(Resource, Default)]
pub(crate) struct SlashArcAssets {
    mesh: Option<Handle<Mesh>>,
    material_template: Option<StandardMaterial>,
}

/// UV窓を適用したXY平面クアッド（法線 +Z、手前が +Z 向き）。
fn slash_arc_mesh() -> Mesh {
    let h = SLASH_ARC_SIZE * 0.5;
    // 頂点順: 左下, 右下, 右上, 左上（v=0 が画像上端になるよう v は反転）。
    let positions = [
        Vec3::new(-h, -h, 0.0),
        Vec3::new(h, -h, 0.0),
        Vec3::new(h, h, 0.0),
        Vec3::new(-h, h, 0.0),
    ];
    let normals = [Vec3::Z; 4];
    let uvs = [
        [UV_WINDOW_MIN.x, UV_WINDOW_MAX.y],
        [UV_WINDOW_MAX.x, UV_WINDOW_MAX.y],
        [UV_WINDOW_MAX.x, UV_WINDOW_MIN.y],
        [UV_WINDOW_MIN.x, UV_WINDOW_MIN.y],
    ];
    let indices = [0u32, 1, 2, 0, 2, 3];

    Mesh::new(
        PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions.to_vec())
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals.to_vec())
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs.to_vec())
    .with_inserted_indices(Indices::U32(indices.to_vec()))
}

fn slash_arc_material(asset_server: &AssetServer) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(asset_server.load(crate::gameplay::SWORD_EFFECT_TEXTURE)),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    }
}

/// 攻撃中の剣に対応する円弧クアッドを生成・追従・消去する。
pub fn sync_slash_arcs(
    mut commands: Commands,
    pause_menu: Res<PauseMenuState>,
    asset_server: Res<AssetServer>,
    mut slash_assets: ResMut<SlashArcAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    attacks: Query<(Entity, &SwordAttack, &HeldSword, &GlobalTransform)>,
    players: Query<
        &Transform,
        (
            With<Player>,
            Without<SwordAttack>,
            Without<HeldSword>,
            Without<SlashArcFx>,
        ),
    >,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut arcs: Query<(Entity, &SlashArcFx, &mut Transform)>,
) {
    // ポーズメニュー中はゲームワールドと共に凍結する（[B3]）。
    if pause_menu.open || !SWORD_SLASH_ARC_FX {
        return;
    }

    // 初回だけ共有メッシュ/マテリアルを構築する。
    if slash_assets.mesh.is_none() {
        slash_assets.mesh = Some(meshes.add(slash_arc_mesh()));
    }
    if slash_assets.material_template.is_none() {
        slash_assets.material_template = Some(slash_arc_material(&asset_server));
    }
    let (Some(mesh), Some(base_material)) = (
        slash_assets.mesh.clone(),
        slash_assets.material_template.clone(),
    ) else {
        return;
    };

    let Some(camera) = cameras.iter().next() else {
        return;
    };
    let cam_pos = camera.translation();
    let cam_rot = camera.rotation();

    // 攻撃ごとのゾーン中心を計算（update_sword_attacks と同じ式）。
    // 第3要素は見た目の進行度：アニメーション攻撃ではヒットウィンドウ内の
    // 0..1 に正規化し、円弧が溜め・戻りで出ないようにする。
    let mut zone_centers: Vec<(Entity, Vec3, f32)> = Vec::new();
    for (entity, attack, held, sword_global) in &attacks {
        let Ok(player_transform) = players.get(held.player) else {
            continue;
        };
        let progress = attack.timer.fraction();
        if GREAT_SWORD_ATTACK_ANIMS {
            let Some((center, _)) =
                sword_attack_zone(attack, sword_global.translation(), player_transform)
            else {
                continue;
            };
            let (start, end) = attack.clip.hit_window();
            let window_t = ((progress - start) / (end - start)).clamp(0.0, 1.0);
            zone_centers.push((entity, center, window_t));
        } else {
            let local_offset = sword_attack_offset(progress);
            let center = player_transform.translation + player_transform.rotation * local_offset;
            zone_centers.push((entity, center, progress));
        }
    }

    // 既存アークを更新。攻撃が終わった剣のアークは消す。
    for (arc_entity, arc, mut transform) in &mut arcs {
        let Some((_, center, progress)) = zone_centers
            .iter()
            .find(|(sword, _, _)| *sword == arc.sword)
        else {
            commands.entity(arc_entity).despawn();
            continue;
        };

        // プレイヤーや剣にめり込まないよう、カメラ側へ少し浮かせる。
        let to_cam = (cam_pos - *center).normalize_or_zero();
        transform.translation = *center + to_cam * 0.45;
        // クアッドの +Z がカメラを向くようカメラの回転をそのまま使う。
        transform.rotation = cam_rot;
        // 振り始めに合わせて少し膨らませる。
        let scale = SLASH_ARC_SIZE * (0.9 + 0.25 * progress);
        transform.scale = Vec3::splat(scale / SLASH_ARC_SIZE);

        // フェードアウト（終盤で消える）。攻撃ごとに複製した
        // マテリアルのアルファだけを書き換える。
        if let Some(mut material) = materials.get_mut(&arc.material) {
            let t = 1.0 - progress;
            let alpha = (t * t * (3.0 - 2.0 * t)).clamp(0.0, 1.0) * 0.95;
            material.base_color = Color::srgba(1.0, 1.0, 1.0, alpha);
        }
    }

    // 新しい攻撃にアークを追従させる。
    for (sword, center, _) in &zone_centers {
        let already = arcs.iter().any(|(_, arc, _)| arc.sword == *sword);
        if already {
            continue;
        }
        let material = materials.add(base_material.clone());
        commands.spawn((
            GameplayEntity,
            SlashArcFx {
                sword: *sword,
                material: material.clone(),
            },
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material),
            Transform::from_translation(*center),
            GlobalTransform::default(),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UV窓がテクスチャ範囲内に収まり、円弧の存在領域をカバーすること。
    #[test]
    fn uv_window_is_inside_texture_and_covers_arc() {
        assert!(UV_WINDOW_MIN.x >= 0.0 && UV_WINDOW_MIN.y >= 0.0);
        assert!(UV_WINDOW_MAX.x <= 1.0 && UV_WINDOW_MAX.y <= 1.0);
        assert!(UV_WINDOW_MIN.x < UV_WINDOW_MAX.x);
        assert!(UV_WINDOW_MIN.y < UV_WINDOW_MAX.y);
        // 円弧のUV重心 (0.35, 0.57) が窓の中央付近にあること。
        let center = (UV_WINDOW_MIN + UV_WINDOW_MAX) * 0.5;
        assert!((center.x - 0.35).abs() < 0.15);
        assert!((center.y - 0.57).abs() < 0.15);
    }

    /// クアッドメッシュが位置・法線・UV・インデックスを持つこと。
    #[test]
    fn slash_arc_mesh_is_valid() {
        let mesh = slash_arc_mesh();
        assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_POSITION));
        assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_NORMAL));
        assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_UV_0));
        assert!(mesh.indices().is_some());
    }

    /// players/arcs の Transform クエリが disjoint であること。
    /// 以前は read/write が競合して B0001 で起動時に落ちていた。
    #[test]
    fn sync_slash_arcs_queries_are_disjoint() {
        use bevy::asset::{AssetApp, AssetPlugin};

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .init_resource::<PauseMenuState>()
            .init_resource::<SlashArcAssets>()
            .add_systems(Update, sync_slash_arcs);

        app.update();
    }
}
