use super::mesh::mesh_to_trimesh;
use super::*;
use crate::CullingTimer;
use crate::gameplay::constants::PLAYER_COLLIDER_HALF_HEIGHT;
use crate::menu::settings::GameSettings;
use rand::random;

const TERRAIN_RECOVERY_MAX_DISTANCE: f32 = 12.0;
const TERRAIN_RECOVERY_CLEARANCE: f32 = 0.02;

#[derive(Component)]
pub struct MapSceneRoot;

#[derive(Component)]
pub(super) struct OriginalTerrainMaterial(Handle<StandardMaterial>);

#[derive(Resource)]
pub struct MapColliderScene(pub Entity);

#[derive(Component)]
pub struct MapChunkCulling;

#[derive(Component)]
pub struct MapColliderRoot;

#[derive(Component)]
pub(super) struct MapColliderSourceProcessed;

pub(super) fn is_floor(name: &Name) -> bool {
    let n = name.as_str();
    // grass_cardは当たり判定を無効化
    if n.contains("grass_card") {
        return false;
    }
    // goalは当たり判定を無効化
    if n == "goal" {
        return false;
    }
    n.contains("geometry_520")
        || n.contains("geometry_521")
        || n.starts_with("Landscape")
        || n.starts_with("平面")
        || n.contains("ground")
        || n == "円柱.001"
}

fn is_moving_platform_collider(name: &Name) -> bool {
    name.as_str() == "elevator"
}

fn transform_vertices_to_root(vertices: &mut [Vec3], transform: Mat4) {
    for vertex in vertices {
        *vertex = transform.transform_point3(*vertex);
    }
}

fn orient_floor_trimesh_up(vertices: &[Vec3], indices: &mut Vec<[u32; 3]>) -> (bool, usize) {
    let mut faces = indices
        .iter()
        .filter_map(|triangle| {
            let a = *vertices.get(triangle[0] as usize)?;
            let b = *vertices.get(triangle[1] as usize)?;
            let c = *vertices.get(triangle[2] as usize)?;
            let normal = (b - a).cross(c - a);
            normal
                .is_finite()
                .then_some(((a.y + b.y + c.y) / 3.0, normal.y))
        })
        .collect::<Vec<_>>();
    if faces.is_empty() {
        return (false, indices.len());
    }

    faces.sort_by(|left, right| right.0.total_cmp(&left.0));
    let top_face_count = faces.len().div_ceil(10);
    let top_surface_orientation = faces
        .iter()
        .take(top_face_count)
        .map(|(_, normal_y)| normal_y)
        .sum::<f32>();
    let flipped = top_surface_orientation < 0.0;
    if flipped {
        for triangle in indices.iter_mut() {
            triangle.swap(1, 2);
        }
    }

    let triangle_count = indices.len();

    indices.retain(|triangle| {
        let [a, b, c] = triangle.map(|index| vertices[index as usize]);
        let normal = (b - a).cross(c - a);

        if !normal.is_finite() {
            return false;
        }

        let normal_length = normal.length();

        if normal_length <= f32::EPSILON {
            return false;
        }

        let normal_y = normal.y / normal_length;

        normal_y >= -0.05
    });

    (flipped, triangle_count - indices.len())
}

fn terrain_recovery_target(player_position: Vec3, floor_y: f32, half_height: f32) -> Option<f32> {
    let player_feet_y = player_position.y - half_height;
    let penetration = floor_y - player_feet_y;

    if penetration <= TERRAIN_RECOVERY_CLEARANCE || penetration > TERRAIN_RECOVERY_MAX_DISTANCE {
        return None;
    }

    Some(floor_y + half_height + TERRAIN_RECOVERY_CLEARANCE)
}

fn build_mesh_collider(
    name: &Name,
    vertices: Vec<Vec3>,
    mut indices: Vec<[u32; 3]>,
) -> Option<(Collider, bool, usize)> {
    let (flipped_winding, removed_triangles) = if is_floor(name) {
        orient_floor_trimesh_up(&vertices, &mut indices)
    } else {
        (false, 0)
    };

    let collider_result = if is_floor(name) {
        Collider::try_trimesh_with_config(vertices, indices, TrimeshFlags::FIX_INTERNAL_EDGES)
    } else {
        Collider::try_trimesh(vertices, indices)
    };

    match collider_result {
        Ok(collider) => Some((collider, flipped_winding, removed_triangles)),
        Err(error) => {
            error!("[Map collider] Failed to create mesh collider {name}: {error:?}");
            None
        }
    }
}

/// How often the embedded-player terrain recovery raycast runs, in fixed
/// ticks. `1` checks every tick (original behavior); higher values trade a
/// small recovery delay for fewer raycasts on slow machines.
const TERRAIN_RECOVERY_INTERVAL_TICKS: u32 = 4;

pub(super) fn recover_players_inside_terrain(
    mut players: ParamSet<(
        Query<
            (
                Entity,
                &mut Position,
                &mut Transform,
                &mut LinearVelocity,
                Option<&super::scene::PlayerColliderInitialized>,
            ),
            With<Player>,
        >,
        SpatialQuery,
    )>,
    names: Query<&Name>,
    mut recovery_tick: Local<u32>,
) {
    *recovery_tick = recovery_tick.wrapping_add(1);
    if *recovery_tick % TERRAIN_RECOVERY_INTERVAL_TICKS != 0 {
        return;
    }

    let player_positions = players
        .p0()
        .iter()
        .map(|(entity, position, _, velocity, collider_info)| {
            (
                entity,
                position.0,
                velocity.y,
                collider_info.map(|info| info.half_height),
            )
        })
        .collect::<Vec<_>>();
    let mut recoveries = Vec::new();

    for (entity, player_position, vertical_velocity, collider_half_height) in player_positions {
        let half_height = collider_half_height.unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let feet = player_position - Vec3::Y * half_height;
        let ray_origin = feet + Vec3::Y * TERRAIN_RECOVERY_CLEARANCE;
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        let hit = ray_debug::cast_ray_predicate(
            &players.p1(),
            ray_origin,
            Dir3::Y,
            TERRAIN_RECOVERY_MAX_DISTANCE,
            true,
            &filter,
            &|collider| names.get(collider).is_ok_and(is_floor),
        );

        if let Some(hit) = hit {
            let floor_y = ray_origin.y + hit.distance;
            if let Some(recovery_y) = terrain_recovery_target(player_position, floor_y, half_height)
            {
                warn!(
                    "[Map collider] Recovered embedded player={entity:?} from y={:.3} to y={recovery_y:.3} half_height={half_height:.3}",
                    player_position.y
                );
                recoveries.push((entity, recovery_y, vertical_velocity.max(0.0)));
            }
        }
    }

    for (entity, recovery_y, vertical_velocity) in recoveries {
        if let Ok((_, mut position, mut transform, mut velocity, _)) = players.p0().get_mut(entity)
        {
            position.0.y = recovery_y;
            transform.translation.y = recovery_y;
            velocity.y = vertical_velocity;
        }
    }
}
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

fn pastel_color(hue: f32) -> Color {
    Color::hsl(hue, 0.38, 0.82)
}

fn random_pastel_color() -> Color {
    pastel_color(random::<f32>() * 360.0)
}

pub(super) fn update_terrain_debug_colors(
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
        // Markers die with their entities, so a missing map root means nothing
        // can still be tinted.
        *colors_applied = false;
        return;
    };

    // When the feature is off and nothing was tinted, skip the per-frame scan
    // of every mesh material under the map root.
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

pub(super) fn manage_map_proximity_colliders(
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
) {
    for (entity, mesh3d, transform, name) in untracked_mesh_query.iter_mut() {
        let mut current = entity;
        let mut belongs_to_collision_map = false;

        loop {
            if current == collider_scene.0 {
                belongs_to_collision_map = true;
                break;
            }

            let Ok((_, child_of)) = parent_query.get(current) else {
                break;
            };

            current = child_of.parent();
        }

        if !belongs_to_collision_map {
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

        // grass_cardは当たり判定を生成しない
        if name.as_str().to_ascii_lowercase().contains("grass_card") {
            commands.entity(entity).insert(MapColliderSourceProcessed);
            continue;
        }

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

        // Bake every transform between the mesh and collision-scene root into
        // vertices. GLTF nodes may place the mesh transform on an ancestor.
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
        commands.spawn((
            collider,
            RigidBody::Static,
            Transform::IDENTITY,
            GlobalTransform::default(),
            ChildOf(collider_scene.0),
            collider_name,
        ));
        if is_floor(name) {
            info!(
                "[Map collider] Ready floor={name} source_triangles={triangle_count} retained={} removed_internal_or_downward={removed_floor_triangles} local_y=[{:.3},{:.3}] winding_flipped={flipped_floor_winding}",
                triangle_count - removed_floor_triangles,
                bounds.0.y,
                bounds.1.y
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::{AssetApp, AssetPlugin};

    #[test]
    fn random_pastel_colors_are_soft_and_hue_distinct() {
        let color_a = pastel_color(0.0);
        let color_b = pastel_color(180.0);

        assert_ne!(color_a, color_b);
        assert_eq!(color_a, Color::hsl(0.0, 0.38, 0.82));
    }

    #[test]
    fn terrain_meshes_use_triangle_colliders_instead_of_convex_hulls() {
        assert!(is_floor(&Name::new("Landscape.004")));
        assert!(is_floor(&Name::new("Landscape.010")));
        assert!(is_floor(&Name::new("geometry_520")));
        assert!(is_floor(&Name::new("geometry_521")));
        assert!(!is_floor(&Name::new("building_wall")));
    }

    #[test]
    fn elevator_collider_stays_on_the_source_node_for_platform_reparenting() {
        assert!(is_moving_platform_collider(&Name::new("elevator")));
        assert!(!is_moving_platform_collider(&Name::new(
            "MapCollider/elevator"
        )));
        assert!(!is_moving_platform_collider(&Name::new("goal")));
    }

    #[test]
    fn elevator_convex_collider_stops_a_rider_approaching_from_below() {
        let vertices = vec![
            Vec3::new(-1.0, -1.0, -1.0),
            Vec3::new(1.0, -1.0, -1.0),
            Vec3::new(1.0, 1.0, -1.0),
            Vec3::new(-1.0, 1.0, -1.0),
            Vec3::new(-1.0, -1.0, 1.0),
            Vec3::new(1.0, -1.0, 1.0),
            Vec3::new(1.0, 1.0, 1.0),
            Vec3::new(-1.0, 1.0, 1.0),
        ];
        let collider = Collider::convex_hull(vertices).expect("elevator platform should be solid");

        let hit = collider
            .cast_ray(
                Vec3::ZERO,
                Quat::IDENTITY,
                Vec3::new(0.0, -2.0, 0.0),
                Vec3::Y,
                3.0,
                true,
            )
            .expect("solid elevator collider should stop an upward approach");

        assert!((hit.0 - 1.0).abs() < 0.001);
    }

    #[test]
    fn mirrored_floor_collider_matches_surface_and_casts_upward_ray() {
        let source_vertices = [
            Vec3::new(-1.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
        ];
        let mut indices = vec![[0, 1, 2]];
        let parent_transform =
            Transform::from_xyz(0.0, -8.5, 0.0).with_scale(Vec3::new(-2.0, -3.0, -4.0));
        let mesh_transform = Transform::IDENTITY;
        let transform = Mat4::from_scale_rotation_translation(
            parent_transform.scale,
            parent_transform.rotation,
            parent_transform.translation,
        ) * Mat4::from_scale_rotation_translation(
            mesh_transform.scale,
            mesh_transform.rotation,
            mesh_transform.translation,
        );
        let mut vertices = source_vertices;

        transform_vertices_to_root(&mut vertices, transform);
        let (flipped, removed) = orient_floor_trimesh_up(&vertices, &mut indices);
        assert!(flipped);
        assert_eq!(removed, 0);
        let [a, b, c] = indices[0].map(|index| vertices[index as usize]);
        assert!((b - a).cross(c - a).y > 0.0);
        for (source, baked) in source_vertices.into_iter().zip(vertices) {
            assert_eq!(baked, transform.transform_point3(source));
        }

        let collider = Collider::try_trimesh(vertices.to_vec(), indices.to_vec())
            .expect("mirrored floor mesh should create a collider");

        let hit = collider
            .cast_ray(
                Vec3::ZERO,
                Quat::IDENTITY,
                Vec3::new(0.0, -7.5, 0.0),
                Vec3::NEG_Y,
                2.0,
                true,
            )
            .expect("downward ray should hit the mirrored floor");

        assert!(hit.1.y > 0.5);
        assert!((hit.0 - 1.0).abs() < 0.001);
    }

    #[test]
    fn gate_arch_mesh_collider_keeps_the_opening_passable() {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut add_box = |min: Vec3, max: Vec3| {
            let first = vertices.len() as u32;
            vertices.extend([
                Vec3::new(min.x, min.y, min.z),
                Vec3::new(max.x, min.y, min.z),
                Vec3::new(max.x, max.y, min.z),
                Vec3::new(min.x, max.y, min.z),
                Vec3::new(min.x, min.y, max.z),
                Vec3::new(max.x, min.y, max.z),
                Vec3::new(max.x, max.y, max.z),
                Vec3::new(min.x, max.y, max.z),
            ]);
            indices.extend(
                [
                    [0, 2, 1],
                    [0, 3, 2],
                    [4, 5, 6],
                    [4, 6, 7],
                    [0, 4, 7],
                    [0, 7, 3],
                    [1, 2, 6],
                    [1, 6, 5],
                    [0, 1, 5],
                    [0, 5, 4],
                    [3, 7, 6],
                    [3, 6, 2],
                ]
                .map(|triangle| triangle.map(|index| index + first)),
            );
        };

        add_box(Vec3::new(-1.0, 0.0, -0.1), Vec3::new(-0.56, 2.0, 0.1));
        add_box(Vec3::new(0.56, 0.0, -0.1), Vec3::new(1.0, 2.0, 0.1));
        add_box(Vec3::new(-0.55, 1.61, -0.1), Vec3::new(0.55, 2.0, 0.1));
        drop(add_box);

        let ray_origin = Vec3::new(0.0, 1.0, -1.0);
        let mesh_collider = build_mesh_collider(&Name::new("GateArch"), vertices.clone(), indices)
            .expect("gate arch triangle mesh should build")
            .0;
        assert!(
            mesh_collider
                .cast_ray(Vec3::ZERO, Quat::IDENTITY, ray_origin, Vec3::Z, 2.0, true,)
                .is_none(),
            "triangle mesh should leave the gate opening clear"
        );

        let convex_hull =
            Collider::convex_hull(vertices).expect("gate geometry should form a convex hull");
        assert!(
            convex_hull
                .cast_ray(Vec3::ZERO, Quat::IDENTITY, ray_origin, Vec3::Z, 2.0, true,)
                .is_some(),
            "convex hull would incorrectly block the gate opening"
        );
    }

    #[test]
    fn floor_collider_can_find_surface_from_beneath() {
        let vertices = vec![
            Vec3::new(-1.0, -8.5, -1.0),
            Vec3::new(1.0, -8.5, -1.0),
            Vec3::new(1.0, -8.5, 1.0),
            Vec3::new(-1.0, -8.5, 1.0),
        ];
        let mut indices = vec![[0, 1, 2], [0, 2, 3]];
        let (flipped, removed) = orient_floor_trimesh_up(&vertices, &mut indices);
        assert!(flipped);
        assert_eq!(removed, 0);

        let collider =
            Collider::try_trimesh(vertices, indices).expect("top surface should be collidable");
        let hit = collider
            .cast_ray(
                Vec3::ZERO,
                Quat::IDENTITY,
                Vec3::new(0.0, -12.5, 0.0),
                Vec3::Y,
                10.0,
                true,
            )
            .expect("an embedded player should be able to find the surface overhead");

        assert!((hit.0 - 4.0).abs() < 0.001);
    }

    #[test]
    fn floor_collider_discards_the_underside_of_a_closed_terrain_mesh() {
        let vertices = vec![
            Vec3::new(-1.0, 0.0, -1.0),
            Vec3::new(1.0, 0.0, -1.0),
            Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(-1.0, 0.0, 1.0),
            Vec3::new(-1.0, -1.0, -1.0),
            Vec3::new(1.0, -1.0, -1.0),
            Vec3::new(1.0, -1.0, 1.0),
            Vec3::new(-1.0, -1.0, 1.0),
        ];
        let mut indices = vec![[0, 1, 2], [0, 2, 3], [4, 6, 5], [4, 7, 6]];

        let (flipped, removed) = orient_floor_trimesh_up(&vertices, &mut indices);

        assert!(flipped);
        assert_eq!(removed, 2);
        assert_eq!(indices.len(), 2);
        for triangle in &indices {
            let [a, b, c] = triangle.map(|index| vertices[index as usize]);
            assert!((b - a).cross(c - a).y > 0.0);
            assert_eq!(a.y, 0.0);
            assert_eq!(b.y, 0.0);
            assert_eq!(c.y, 0.0);
        }

        let collider =
            Collider::try_trimesh(vertices, indices).expect("top surface should be collidable");
        let hit = collider
            .cast_ray(
                Vec3::ZERO,
                Quat::IDENTITY,
                Vec3::new(0.0, 1.0, 0.0),
                Vec3::NEG_Y,
                2.0,
                true,
            )
            .expect("top surface should be ray castable");
        assert!((hit.0 - 1.0).abs() < 0.001);
    }

    #[test]
    fn embedded_player_recovery_moves_player_above_surface() {
        let half_height = PLAYER_COLLIDER_HALF_HEIGHT;

        let player_position = Vec3::new(0.0, -12.43, 0.0);
        let recovery_y = terrain_recovery_target(player_position, -8.54, half_height).unwrap();

        assert!((recovery_y - (-8.22)).abs() < 0.001);

        assert_eq!(
            terrain_recovery_target(Vec3::new(0.0, -8.2, 0.0), -8.54, half_height),
            None
        );

        assert_eq!(
            terrain_recovery_target(Vec3::new(0.0, -30.0, 0.0), -8.54, half_height),
            None
        );
    }

    #[test]
    fn terrain_debug_colors_are_per_mesh_and_restore_original_materials() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .init_asset::<StandardMaterial>();

        let original_material = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::srgb(0.2, 0.3, 0.4),
                ..default()
            });
        let root = app.world_mut().spawn(MapSceneRoot).id();
        let first = app
            .world_mut()
            .spawn((ChildOf(root), MeshMaterial3d(original_material.clone())))
            .id();
        let second = app
            .world_mut()
            .spawn((ChildOf(root), MeshMaterial3d(original_material.clone())))
            .id();
        let outside_map = app
            .world_mut()
            .spawn(MeshMaterial3d(original_material.clone()))
            .id();
        app.insert_resource(GameSettings {
            show_terrain_colors: true,
            ..default()
        })
        .add_systems(Update, update_terrain_debug_colors);

        app.update();

        let first_debug_material = app
            .world()
            .get::<MeshMaterial3d<StandardMaterial>>(first)
            .unwrap()
            .0
            .clone();
        let second_debug_material = app
            .world()
            .get::<MeshMaterial3d<StandardMaterial>>(second)
            .unwrap()
            .0
            .clone();
        assert_ne!(first_debug_material, original_material);
        assert_ne!(second_debug_material, original_material);
        assert_ne!(first_debug_material, second_debug_material);
        assert!(app.world().get::<OriginalTerrainMaterial>(first).is_some());
        assert_eq!(
            app.world()
                .get::<MeshMaterial3d<StandardMaterial>>(outside_map)
                .unwrap()
                .0,
            original_material
        );
        assert_eq!(
            app.world()
                .resource::<Assets<StandardMaterial>>()
                .get(&original_material)
                .unwrap()
                .base_color,
            Color::srgb(0.2, 0.3, 0.4)
        );

        app.world_mut()
            .resource_mut::<GameSettings>()
            .show_terrain_colors = false;
        app.update();

        for entity in [first, second] {
            assert_eq!(
                app.world()
                    .get::<MeshMaterial3d<StandardMaterial>>(entity)
                    .unwrap()
                    .0,
                original_material
            );
            assert!(app.world().get::<OriginalTerrainMaterial>(entity).is_none());
        }
    }
}
