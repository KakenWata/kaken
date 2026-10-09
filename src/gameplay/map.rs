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
    untracked_mesh_query: Query<
        (
            Entity,
            &Mesh3d,
            &GlobalTransform,
            Option<&Name>,
            Option<&ChildOf>,
        ),
        (Added<Mesh3d>, Without<MapChunkCulling>),
    >,
    _name_query: Query<&Name>,
    _parent_query: Query<&ChildOf>,
    _root_query: Query<&MapColliderRoot>,
    _map_mesh_query: Query<(Entity, &GlobalTransform, &mut MapChunkCulling)>,
    _player_query: Query<&GlobalTransform, With<Player>>,
) {
    for (entity, mesh3d, transform, name, _child) in untracked_mesh_query.iter() {
        let Some(name) = name else {
            continue;
        };

        // if !name.as_str().starts_with("geometry") {
        //     continue;
        // }
        let Some(mesh) = meshes.get(&mesh3d.0) else {
            continue;
        };
        let Some((vertices, indices, _, _)) = mesh_to_trimesh(mesh) else {
            continue;
        };
        let vertices = vertices
            .iter()
            .map(|v| transform.transform_point(*v))
            .collect::<Vec<_>>();
        let collider = if is_floor(name) {
            Collider::trimesh(vertices, indices)
        } else {
            match Collider::convex_hull(vertices) {
                Some(c) => c,
                None => {
                    continue;
                }
            }
        };
        commands
            .entity(entity)
            .insert(collider)
            .insert(RigidBody::Static);
    }
}
