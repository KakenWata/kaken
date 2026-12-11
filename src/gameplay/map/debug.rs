//! マップ関連のデバッグ表示。
//!
//! - `update_map_collider_gizmo_lod`: Collider Debug の距離/ポリゴン数LOD
//! - `update_terrain_debug_colors`: 地形メッシュへのパステルカラーランダム着色

use super::*;
use crate::menu::settings::GameSettings;
use rand::random;

/// カメラからこの距離より遠いマップコライダーは gizmo を描かない。
const COLLIDER_GIZMO_CULL_DISTANCE: f32 = 30.0;
/// ワイヤーフレームを描く最大距離。これより遠いコライダーは
/// AABB ボックスだけにする。遠距離でも全エッジの線分生成コストは
/// 変わらないので、距離で切ることが重要。
const COLLIDER_GIZMO_WIREFRAME_DISTANCE: f32 = 18.0;
/// この三角形数を超えるコライダーは近くてもワイヤーフレームではなく
/// AABB のワイヤーフレームだけを描く。
const COLLIDER_GIZMO_MAX_WIREFRAME_TRIS: u32 = 2000;
const COLLIDER_GIZMO_WIREFRAME_COLOR: Color = Color::srgb(0.3, 0.9, 0.5);
const COLLIDER_GIZMO_AABB_COLOR: Color = Color::srgba(0.3, 0.9, 0.5, 0.35);

/// Collider Debug ON の間、マップコライダーの PhysicsGizmos 描画を
/// 距離・ポリゴン数で削減する。DebugRender の色フィールドを直接
/// 更新するのでコンポーネントの付け外しは不要。
pub(in crate::gameplay) fn update_map_collider_gizmo_lod(
    settings: Res<GameSettings>,
    camera: Query<&GlobalTransform, With<Camera3d>>,
    mut colliders: Query<(&ColliderAabb, &MapColliderGizmo, &mut DebugRender)>,
) {
    if !settings.show_collider_debug {
        return;
    }
    let Ok(camera) = camera.single() else {
        return;
    };
    let cam_pos = camera.translation();

    for (aabb, gizmo, mut debug_render) in &mut colliders {
        // AABB 上のカメラに最も近い点までの距離でカリング判定する。
        let closest = Vec3::new(
            cam_pos.x.clamp(aabb.min.x, aabb.max.x),
            cam_pos.y.clamp(aabb.min.y, aabb.max.y),
            cam_pos.z.clamp(aabb.min.z, aabb.max.z),
        );
        let distance = cam_pos.distance(closest);

        let (collider_color, aabb_color) = if distance > COLLIDER_GIZMO_CULL_DISTANCE {
            (None, None)
        } else if distance > COLLIDER_GIZMO_WIREFRAME_DISTANCE
            || gizmo.triangles > COLLIDER_GIZMO_MAX_WIREFRAME_TRIS
        {
            (None, Some(COLLIDER_GIZMO_AABB_COLOR))
        } else {
            (Some(COLLIDER_GIZMO_WIREFRAME_COLOR), None)
        };

        if debug_render.collider_color != collider_color {
            debug_render.collider_color = collider_color;
        }
        if debug_render.aabb_color != aabb_color {
            debug_render.aabb_color = aabb_color;
        }
    }
}

fn is_under_map_root(entity: Entity, root: Entity, parents: &Query<&ChildOf>) -> bool {
    let mut current = entity;
    loop {
        if current == root {
            return current != entity;
        }

        let Ok(parent) = parents.get(current) else {
            return false;
        };
        current = parent.parent();
    }
}

pub(super) fn pastel_color(hue: f32) -> Color {
    Color::hsl(hue, 0.38, 0.82)
}

fn random_pastel_color() -> Color {
    pastel_color(random::<f32>() * 360.0)
}

pub(in crate::gameplay) fn update_terrain_debug_colors(
    settings: Res<GameSettings>,
    map_roots: Query<Entity, With<MapSceneRoot>>,
    parents: Query<&ChildOf>,
    mut meshes: Query<(
        Entity,
        &MeshMaterial3d<StandardMaterial>,
        Option<&OriginalTerrainMaterial>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
    mut colors_applied: Local<bool>,
) {
    let Ok(map_root) = map_roots.single() else {
        // マーカーはエンティティと共に消えるため、マップルートが無ければ
        // 色付けされたままのものは残っていない。
        *colors_applied = false;
        return;
    };

    // 機能がオフで色付けも残っていない場合、マップルート配下の
    // 全メッシュマテリアルを毎フレーム走査するのをスキップする。
    if !settings.show_terrain_colors && !*colors_applied {
        return;
    }

    let mut any_applied = false;
    for (entity, material_handle, original_material) in &mut meshes {
        if !is_under_map_root(entity, map_root, &parents) {
            continue;
        }

        if settings.show_terrain_colors {
            if original_material.is_some() {
                any_applied = true;
                continue;
            }

            let Some(mut material) = materials.get(&material_handle.0).cloned() else {
                continue;
            };
            material.base_color = random_pastel_color();
            let original_handle = material_handle.0.clone();
            commands.entity(entity).insert((
                OriginalTerrainMaterial(original_handle),
                MeshMaterial3d(materials.add(material)),
            ));
            any_applied = true;
        } else if let Some(original_material) = original_material {
            commands
                .entity(entity)
                .insert(MeshMaterial3d(original_material.0.clone()));
            commands.entity(entity).remove::<OriginalTerrainMaterial>();
        }
    }

    *colors_applied = any_applied;
}
