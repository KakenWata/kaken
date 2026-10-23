use super::mesh::mesh_to_trimesh;
use super::*;
use crate::CullingTimer;

#[derive(Component)]
pub struct MapSceneRoot;

#[derive(Resource)]
pub struct MapColliderScene(pub Entity);

#[derive(Component)]
pub struct MapChunkCulling;

#[derive(Component)]
pub struct MapColliderRoot;

fn is_floor(name: &Name) -> bool {
    let n = name.as_str();
    n.contains("geometry_520") || n.contains("geometry_521")
}
pub(super) fn manage_map_proximity_colliders(
    mut commands: Commands,
    _time: Res<Time>,
    _culling_timer: ResMut<CullingTimer>,
    meshes: Res<Assets<Mesh>>,
    collider_scene: Res<MapColliderScene>,
    untracked_mesh_query: Query<
        (Entity, &Mesh3d, Option<&Name>),
        (Without<MapChunkCulling>, Without<Collider>),
    >,
    parent_query: Query<&ChildOf>,
) {
    for (entity, mesh3d, name) in untracked_mesh_query.iter() {
        // Only process meshes under the collision map root.
        let mut current = entity;
        let mut belongs_to_collision_map = false;

        loop {
            if current == collider_scene.0 {
                belongs_to_collision_map = true;
                break;
            }

            let Ok(child_of) = parent_query.get(current) else {
                break;
            };

            current = child_of.parent();
        }

        if !belongs_to_collision_map {
            continue;
        }

        let Some(name) = name else {
            continue;
        };

        // Build a collider from the mesh geometry.
        let Some(mesh) = meshes.get(&mesh3d.0) else {
            continue;
        };

        let Some((vertices, indices, _, _)) = mesh_to_trimesh(mesh) else {
            continue;
        };

        let collider = if is_floor(name) {
            Collider::trimesh(vertices, indices)
        } else {
            let Some(collider) = Collider::convex_hull(vertices) else {
                continue;
            };

            collider
        };

        let mut entity_commands = commands.entity(entity);
        entity_commands.insert(collider);
        // The moving elevator platform collider is parented to a kinematic body in elevator.rs.
        if name.as_str() != "円柱.038_col_005" {
            entity_commands.insert(RigidBody::Static);
        }
    }
}
