use super::*;
use bevy::ecs::relationship::Relationship;
use bevy::gltf::GltfAssetLabel;
use bevy::render::render_resource::Face;
use bevy_mesh::Indices;
use bevy_mesh::Mesh;
use bevy_mesh::VertexAttributeValues;
#[derive(Component)]
pub struct MapSceneRoot;

#[derive(Component)]
pub struct MapCollisionGenerated;

// fn is_descendant_of_map_scene(
//     entity: Entity,
//     parent_query: &Query<&ChildOf>,
//     root_query: &Query<&MapSceneRoot>,
// ) -> bool {
//     let mut current_entity = Some(entity);
//     while let Some(entity) = current_entity {
//         if root_query.contains(entity) {
//             return true;
//         }
//         current_entity = parent_query.get(entity).ok().map(|parent| parent.parent());
//     }
//     false
// }

fn mesh_to_trimesh(mesh: &Mesh) -> Option<(Vec<Vec3>, Vec<[u32; 3]>)> {
    let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?;
    let positions = match positions {
        VertexAttributeValues::Float32x3(positions) => positions
            .iter()
            .map(|[x, y, z]| Vec3::new(*x, *y, *z))
            .collect::<Vec<_>>(),
        _ => return None,
    };

    let indices = mesh.indices()?;
    let indices = match indices {
        Indices::U16(indices) => indices
            .chunks(3)
            .filter_map(|chunk| {
                if chunk.len() == 3 {
                    Some([chunk[0] as u32, chunk[1] as u32, chunk[2] as u32])
                } else {
                    None
                }
            })
            .collect::<Vec<_>>(),
        Indices::U32(indices) => indices
            .chunks(3)
            .filter_map(|chunk| {
                if chunk.len() == 3 {
                    Some([chunk[0], chunk[1], chunk[2]])
                } else {
                    None
                }
            })
            .collect::<Vec<_>>(),
    };

    if positions.is_empty() || indices.is_empty() {
        return None;
    }

    Some((positions, indices))
}

pub(super) fn setup_game(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    pause_menu.open = false;

    // Ground
    commands.spawn((
        GameplayEntity,
        Mesh3d(meshes.add(Cuboid::new(100.0, 0.1, 100.0))),
        Transform::from_xyz(0.0, 0.0, 0.0),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.3, 0.1, 0.3),
            perceptual_roughness: 0.9,
            ..default()
        })),
        RigidBody::Static,
        Collider::cuboid(100.0, 0.1, 100.0),
    ));

    // Cube
    commands.spawn((
        GameplayEntity,
        Mesh3d(meshes.add(Cuboid::new(1.0, 1.0, 1.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.8, 0.8, 0.8),
            metallic: 0.2,
            perceptual_roughness: 0.4,
            ..default()
        })),
        Transform::from_xyz(0.0, 0.0, 5.0),
        RigidBody::Dynamic,
        Collider::cuboid(0.5, 1.0, 0.5),
    ));

    // Map
    commands.spawn((
        GameplayEntity,
        SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(MAP_GLB))),
        Transform::from_xyz(1.2, 0.0, 5.0),
        MapSceneRoot,
    ));

    // Dragon animation setup
    let mut graph = AnimationGraph::new();
    let node = graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(DRAGON_GLTF)),
        1.0,
        graph.root,
    );
    let graph_handle = AnimationGraphHandle(graphs.add(graph));
    commands.insert_resource(DragonAnimations {
        graph: graph_handle,
        node,
    });

    // Dragon spawn (with physics like the cube)
    commands.spawn((
        GameplayEntity,
        Dragon,
        SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(DRAGON_GLTF))),
        Transform::from_xyz(-3.0, 0.5, 5.0).with_scale(Vec3::splat(0.5)),
        RigidBody::Dynamic,
        // Adjust collider size to match the model
        Collider::cuboid(2.0, 2.0, 2.0),
    ));

    // Sky
    let sky_texture: Handle<Image> = asset_server.load(SKY_PMREM_EXR);
    commands.spawn((
        GameplayEntity,
        Mesh3d(meshes.add(Sphere::new(800.0).mesh().uv(64, 32))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(sky_texture),
            unlit: true,
            cull_mode: Some(Face::Front),
            ..default()
        })),
        Transform::from_rotation(Quat::from_euler(
            EulerRot::XYZ,
            SKY_DOME_ROTATION.x,
            SKY_DOME_ROTATION.y,
            SKY_DOME_ROTATION.z,
        )),
    ));

    // Ambient light
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.6, 0.7, 1.0),
        brightness: 100.0,
        ..default()
    });

    // Clear color
    commands.insert_resource(ClearColor(Color::srgb(0.5, 0.7, 1.0)));

    // Directional light
    commands.spawn((
        GameplayEntity,
        DirectionalLight {
            illuminance: 10000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(5.0, 8.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Player
    commands.spawn((
        GameplayEntity,
        Player,
        LookAngles {
            yaw: 0.0,
            pitch: INITIAL_PITCH,
        },
        Transform::from_xyz(0.0, PLAYER_HEIGHT + 0.5, 5.0)
            .looking_at(Vec3::new(0.0, 0.5, 0.0), Vec3::Y),
        Mesh3d(meshes.add(Cuboid::new(1.0, 1.0, 1.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.2, 0.6, 1.0),
            ..default()
        })),
        RigidBody::Dynamic,
        Collider::cuboid(0.5, 1.0, 0.5),
        SweptCcd::default(),
        LockedAxes::ROTATION_LOCKED,
        LinearVelocity::ZERO,
        AngularVelocity::ZERO,
        Visibility::Visible,
        super::character::Character::new(100, 100, 100, 100, 1),
    ));

    // Third person camera
    commands.spawn((
        GameplayEntity,
        ThirdPersonCamera,
        Camera3d::default(),
        Transform::from_xyz(0.0, PLAYER_HEIGHT + 2.2, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn is_part_of_map(
    entity: Entity,
    parent_query: &Query<&ChildOf>,
    root_query: &Query<&MapSceneRoot>,
) -> bool {
    let mut current = entity;
    while let Ok(parent) = parent_query.get(current) {
        let parent_entity = parent.parent();
        if root_query.contains(parent_entity) {
            return true;
        }
        current = parent_entity;
    }
    false
}

pub(super) fn add_map_trimesh_colliders(
    mut commands: Commands,
    meshes: Res<Assets<Mesh>>,
    mesh_query: Query<(Entity, &Mesh3d), (Added<Mesh3d>, Without<MapCollisionGenerated>)>,
    parent_query: Query<&ChildOf>,
    root_query: Query<&MapSceneRoot>,
) {
    for (entity, mesh3d) in mesh_query.iter() {
        if !is_part_of_map(entity, &parent_query, &root_query) {
            continue;
        }

        if let Some(mesh) = meshes.get(&mesh3d.0) {
            if let Some((vertices, indices)) = mesh_to_trimesh(mesh) {
                let collider = Collider::trimesh(vertices, indices);

                commands
                    .entity(entity)
                    .insert(collider)
                    .insert(RigidBody::Static)
                    .insert(MapCollisionGenerated);
            }
        }
    }
}
