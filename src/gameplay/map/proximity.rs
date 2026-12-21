//! 近接コリジョンマップ(`MapColliderScene`)配下のメッシュへ
//! trimesh/convex コライダーを自動バインドするシステム。

use super::colliders::{
    build_mesh_collider, collider_triangle_count, is_floor, is_moving_platform_collider,
    transform_vertices_to_root,
};
use super::*;
use crate::CullingTimer;
use crate::gameplay::mesh::mesh_to_trimesh;
use crate::gameplay::player::ground_stick::IslandKillPlane;

fn transform_to_ancestor(
    entity: Entity,
    ancestor: Entity,
    entity_transform: &Transform,
    parents: &Query<(&Transform, &ChildOf)>,
) -> Option<Mat4> {
    let mut transform = Mat4::from_scale_rotation_translation(
        entity_transform.scale,
        entity_transform.rotation,
        entity_transform.translation,
    );
    let mut current = entity;

    loop {
        let (_, child_of) = parents.get(current).ok()?;
        current = child_of.parent();
        if current == ancestor {
            return Some(transform);
        }

        let (parent_transform, _) = parents.get(current).ok()?;
        let parent = Mat4::from_scale_rotation_translation(
            parent_transform.scale,
            parent_transform.rotation,
            parent_transform.translation,
        );
        transform = parent * transform;
    }
}

pub(in crate::gameplay) fn manage_map_proximity_colliders(
    mut commands: Commands,
    _time: Res<Time>,
    _culling_timer: ResMut<CullingTimer>,
    meshes: Res<Assets<Mesh>>,
    collider_scene: Res<MapColliderScene>,
    mut untracked_mesh_query: Query<
        (Entity, &Mesh3d, &Transform, Option<&Name>),
        (
            Without<MapChunkCulling>,
            Without<Collider>,
            Without<MapColliderSourceProcessed>,
        ),
    >,
    parent_query: Query<(&Transform, &ChildOf)>,
    ancestor_names: Query<&Name>,
    // 浮島（床メッシュ）の最下面Yを集計して落下判定のキルプレーンにする。
    mut island_kill_plane: ResMut<IslandKillPlane>,
) {
    for (entity, mesh3d, transform, name) in untracked_mesh_query.iter_mut() {
        let mut current = entity;
        let mut belongs_to_collision_map = false;
        // 名前に grass_card / _noColider / _noCollider を含むノードは
        // 子孫メッシュも含めて当たり判定を生成しない。
        // Mesh3d エンティティの Name は「メッシュ名.マテリアル名」なので、
        // Blender のオブジェクト名を持つ祖先ノードまで遡って判定する。
        let mut collider_disabled_by_name = false;

        loop {
            if current == collider_scene.0 {
                belongs_to_collision_map = true;
                break;
            }

            if let Ok(ancestor_name) = ancestor_names.get(current) {
                let lower_name = ancestor_name.as_str().to_ascii_lowercase();
                if lower_name.contains("grass_card")
                    || lower_name.contains("nocolider")
                    || lower_name.contains("nocollider")
                {
                    collider_disabled_by_name = true;
                    break;
                }
            }

            let Ok((_, child_of)) = parent_query.get(current) else {
                break;
            };

            current = child_of.parent();
        }

        if collider_disabled_by_name {
            commands.entity(entity).insert(MapColliderSourceProcessed);
            continue;
        }

        if !belongs_to_collision_map {
            // 衝突マップ配下でないメッシュ（プレイヤー・小物・スカイドーム等）は
            // 祖先を辿っても永遠に対象にならないため、処理済みとしてマークして
            // 毎フレームの祖先走査と名前の小文字化を打ち切る。
            commands.entity(entity).insert(MapColliderSourceProcessed);
            continue;
        }

        let Some(entity_to_root) =
            transform_to_ancestor(entity, collider_scene.0, transform, &parent_query)
        else {
            warn!("[Map collider] Could not resolve transform hierarchy for {entity:?}");
            continue;
        };

        let Some(name) = name else {
            continue;
        };

        let Some(mesh) = meshes.get(&mesh3d.0) else {
            continue;
        };

        let Some((mut vertices, indices, _, _)) = mesh_to_trimesh(mesh) else {
            continue;
        };

        if is_moving_platform_collider(name) {
            let Some(collider) = Collider::convex_hull(vertices) else {
                error!("[Map collider] Failed to create solid elevator collider for {name}");
                commands.entity(entity).insert(MapColliderSourceProcessed);
                continue;
            };
            commands.entity(entity).insert(collider);
            info!(
                "[Map collider] Bound solid elevator collider to moving source node={entity:?} triangles={}",
                indices.len()
            );
            continue;
        }

        // メッシュと衝突シーンルートの間の全トランスフォームを頂点に
        // ベイクする。GLTFノードはメッシュのトランスフォームを祖先に置くことがある。
        transform_vertices_to_root(&mut vertices, entity_to_root);
        let triangle_count = indices.len();
        let bounds = vertices.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(minimum, maximum), vertex| (minimum.min(*vertex), maximum.max(*vertex)),
        );
        let Some((collider, flipped_floor_winding, removed_floor_triangles)) =
            build_mesh_collider(name, vertices, indices)
        else {
            commands.entity(entity).insert(MapColliderSourceProcessed);
            continue;
        };

        commands.entity(entity).insert(MapColliderSourceProcessed);
        let collider_name = Name::new(name.as_str().to_owned());
        let gizmo_triangles = collider_triangle_count(&collider);
        commands.spawn((
            collider,
            RigidBody::Static,
            Transform::IDENTITY,
            GlobalTransform::default(),
            ChildOf(collider_scene.0),
            collider_name,
            MapColliderGizmo {
                triangles: gizmo_triangles,
            },
            // LODシステムが距離に応じて collider_color/aabb_color を
            // 更新する。初期状態は全て非表示。
            DebugRender::none(),
        ));
        let floor = is_floor(name);
        if floor {
            // 浮島の最下面Yを更新する（全床メッシュの最小値がキルプレーン）。
            // メッシュの全頂点（下面を含む）の root 空間Yの最小値。
            let bottom = bounds.0.y;
            island_kill_plane.0 = Some(
                island_kill_plane
                    .0
                    .map_or(bottom, |current| current.min(bottom)),
            );
        }
        if floor {
            debug!(
                "[Map collider] Ready floor={name} source_triangles={triangle_count} retained={} removed_internal_or_downward={removed_floor_triangles} local_y=[{:.3},{:.3}] winding_flipped={flipped_floor_winding}",
                triangle_count - removed_floor_triangles,
                bounds.0.y,
                bounds.1.y
            );
        }
    }
}
