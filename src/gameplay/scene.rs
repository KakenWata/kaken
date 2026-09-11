use super::*;
use crate::CullingTimer;
use bevy::gltf::GltfAssetLabel;
use bevy::render::render_resource::Face;
use bevy_third_person_camera::ThirdPersonCameraTarget;
#[derive(Component)]
pub struct MapSceneRoot;

#[derive(Resource)]
pub struct MapColliderScene(Entity);

#[derive(Component)]
pub struct MapChunkCulling;

#[derive(Component)]
pub struct MapColliderRoot;

fn mesh_to_trimesh(mesh: &Mesh) -> Option<(Vec<Vec3>, Vec<[u32; 3]>, Vec3, Vec3)> {
    println!(
        "POSITION {:?}",
        mesh.attribute(Mesh::ATTRIBUTE_POSITION).is_some()
    );
    println!("INDEX {:?}", mesh.indices().is_some());
    let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?;
    let positions = match positions {
        bevy::render::mesh::VertexAttributeValues::Float32x3(positions) => positions
            .iter()
            .map(|[x, y, z]| Vec3::new(*x, *y, *z))
            .collect::<Vec<_>>(),
        _ => return None,
    };

    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    for pos in &positions {
        min = min.min(*pos);
        max = max.max(*pos);
    }
    let center = (min + max) * 0.5;
    let half_extents = (max - min) * 0.5;

    let indices = match mesh.indices() {
        Some(bevy::render::mesh::Indices::U16(indices)) => indices
            .chunks(3)
            .filter_map(|chunk| {
                if chunk.len() == 3 {
                    Some([chunk[0] as u32, chunk[1] as u32, chunk[2] as u32])
                } else {
                    None
                }
            })
            .collect::<Vec<_>>(),

        Some(bevy::render::mesh::Indices::U32(indices)) => indices
            .chunks(3)
            .filter_map(|chunk| {
                if chunk.len() == 3 {
                    Some([chunk[0], chunk[1], chunk[2]])
                } else {
                    None
                }
            })
            .collect::<Vec<_>>(),

        None => {
            println!("INDEX");

            (0..positions.len())
                .step_by(3)
                .filter_map(|i| {
                    if i + 2 < positions.len() {
                        Some([i as u32, (i + 1) as u32, (i + 2) as u32])
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        }
    };
    if positions.is_empty() || indices.is_empty() {
        return None;
    }

    Some((positions, indices, center, half_extents))
}

pub fn setup_game(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    pause_menu.open = false;

    // Map
    commands.spawn((
        GameplayEntity,
        WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(MAP_GLB))),
        Transform::IDENTITY,
    ));

    // MapCollider
    let collider_entity = commands
        .spawn((
            GameplayEntity,
            WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(MAP_COL_GLB))),
            Visibility::Hidden,
            Transform::IDENTITY,
            MapColliderRoot,
        ))
        .id();
    commands.insert_resource(MapColliderScene(collider_entity));

    // Dragon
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

    commands.spawn((
        GameplayEntity,
        Dragon,
        WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(DRAGON_GLTF))),
        Transform::from_xyz(-3.0, 10.0, 5.0).with_scale(Vec3::splat(0.5)),
        RigidBody::Static,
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

    // Lights
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.6, 0.7, 1.0),
        brightness: 100.0,
        ..default()
    });
    commands.insert_resource(ClearColor(Color::srgb(0.5, 0.7, 1.0)));

    commands.spawn((
        GameplayEntity,
        DirectionalLight {
            illuminance: 10000.0,
            ..default()
        },
        Transform::from_xyz(5.0, 8.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Player animation graph (walk)
    let mut player_graph = AnimationGraph::new();
    let player_walk_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_GLB)),
        1.0,
        player_graph.root,
    );
    let player_graph_handle = AnimationGraphHandle(graphs.add(player_graph));
    commands.insert_resource(PlayerAnimations {
        graph: player_graph_handle.clone(),
        node: player_walk_node,
    });
    // ---------------------------------------------------------------------------
    // Player Spawn (Solo)
    // ---------------------------------------------------------------------------

    let player_entity = commands
        .spawn((
            GameplayEntity,
            Player,
            LocalPlayer,
            ThirdPersonCameraTarget,
            LookAngles {
                yaw: 0.0,
                pitch: 0.0,
            },
            Transform::from_xyz(0.0, 5.5, 5.0).looking_at(Vec3::new(0.0, 0.5, 0.0), Vec3::Y),
            RigidBody::Dynamic,
            Collider::cuboid(0.3, 0.6, 0.3),
        ))
        .insert((
            SweptCcd::default(),
            LockedAxes::ROTATION_LOCKED,
            LinearVelocity::ZERO,
            AngularVelocity::ZERO,
            super::character::Character::new(
                100,
                100,
                100,
                100,
                2,
                Vec3::new(0.0, 0.0, 0.0),
                super::character::damage::Team::Player,
            ),
        ))
        .id();
    // // Player (solo only)
    // let player_entity = commands
    //     .spawn((
    //         GameplayEntity,
    //         Player,
    //         LocalPlayer,
    //         LookAngles {
    //             yaw: 0.0,
    //             pitch: INITIAL_PITCH,
    //         },
    //         Transform::from_xyz(0.0, PLAYER_HEIGHT + 5.0 + 0.5, 5.0)
    //             .looking_at(Vec3::new(0.0, 0.5, 0.0), Vec3::Y),
    //         RigidBody::Dynamic,
    //         Collider::cuboid(0.3, 0.6, 0.3),
    //         SweptCcd::default(),
    //         LockedAxes::ROTATION_LOCKED,
    //         LinearVelocity::ZERO,
    //         AngularVelocity::ZERO,
    //         super::character::Character::new(
    //             100,
    //             100,
    //             100,
    //             100,
    //             2,
    //             Vec3::new(0.0, 0.0, 0.0),
    //             super::character::damage::Team::Player,
    //         ),
    //     ))
    //     .id();

    // Wrap the player model in a child entity with 180-degree Y rotation.
    commands.entity(player_entity).with_child((
        GameplayEntity,
        WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(PLAYER_GLB))),
        player_graph_handle,
        Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
    ));

    // Camera is spawned by GameCameraPlugin
}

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

        if !name.as_str().starts_with("geometry") {
            continue;
        }
        println!("FOUND {:?}", name);
        println!("{} pos={:?}", name.as_str(), transform.translation());
        let Some(mesh) = meshes.get(&mesh3d.0) else {
            continue;
        };
        println!("aaa");
        let Some((vertices, indices, _, _)) = mesh_to_trimesh(mesh) else {
            continue;
        };
        println!(
            "{} vertices={} triangles={}",
            name.as_str(),
            vertices.len(),
            indices.len()
        );
        let vertices = vertices
            .iter()
            .map(|v| transform.transform_point(*v))
            .collect::<Vec<_>>();
        let collider = if is_floor(name) {
            println!("FLOOR {:?}", name);
            Collider::trimesh(vertices, indices)
        } else {
            println!("CONVEX {:?}", name);
            match Collider::convex_hull(vertices) {
                Some(c) => c,
                None => {
                    println!("FAILED CONVEX {:?}", name);
                    continue;
                }
            }
        };

        println!("CREATE COLLIDER {:?}", name);
        commands
            .entity(entity)
            .insert(collider)
            .insert(RigidBody::Static);
    }
}
