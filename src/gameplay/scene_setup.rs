use super::*;
use crate::CullingTimer;
use bevy::camera::visibility::Visibility::Visible;
use bevy::gltf::GltfAssetLabel;
use bevy::render::render_resource::Face;
use bevy_mesh::Indices;
use bevy_mesh::Mesh;
use bevy_mesh::VertexAttributeValues;
#[derive(Component)]
pub struct MapSceneRoot;
#[derive(Resource)]
pub struct MapColliderScene(Entity);
#[derive(Component)]
pub struct MapChunkCulling {
    pub local_center: Vec3,
    pub local_half_extents: Vec3,
    pub is_active: bool,
}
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
        VertexAttributeValues::Float32x3(positions) => positions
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

    // let indices = mesh.indices()?;
    // let indices = match indices {
    //     Indices::U16(indices) => indices
    //         .chunks(3)
    //         .filter_map(|chunk| {
    //             if chunk.len() == 3 {
    //                 Some([chunk[0] as u32, chunk[1] as u32, chunk[2] as u32])
    //             } else {
    //                 None
    //             }
    //         })
    //         .collect::<Vec<_>>(),
    //     Indices::U32(indices) => indices
    //         .chunks(3)
    //         .filter_map(|chunk| {
    //             if chunk.len() == 3 {
    //                 Some([chunk[0], chunk[1], chunk[2]])
    //             } else {
    //                 None
    //             }
    //         })
    //         .collect::<Vec<_>>(),
    // };
    let indices = match mesh.indices() {
        Some(Indices::U16(indices)) => indices
            .chunks(3)
            .filter_map(|chunk| {
                if chunk.len() == 3 {
                    Some([chunk[0] as u32, chunk[1] as u32, chunk[2] as u32])
                } else {
                    None
                }
            })
            .collect::<Vec<_>>(),

        Some(Indices::U32(indices)) => indices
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
            println!("INDEXなし → 頂点順から生成");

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

pub(super) fn setup_game(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    pause_menu.open = false;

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
    let bundle = (
        GameplayEntity,
        SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(MAP_GLB))),
        // Transform::from_xyz(1.2, 3.0, 5.0).with_scale(Vec3::splat(1.0)),
        Transform::IDENTITY,
        MapSceneRoot,
    );
    commands.spawn(bundle);

    // MapCollider
    let collider_entity = commands
        .spawn((
            GameplayEntity,
            SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(MAP_COL_GLB))),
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
        SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(DRAGON_GLTF))),
        Transform::from_xyz(-3.0, 0.5, 5.0).with_scale(Vec3::splat(0.5)),
        RigidBody::Dynamic,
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
            shadows_enabled: false,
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
        Transform::from_xyz(0.0, PLAYER_HEIGHT + 5.0 + 0.5, 5.0)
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
        super::character::Character::new(100, 100, 100, 100, 2),
    ));

    // Camera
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
    root_query: &Query<&MapColliderRoot>,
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

fn is_excluded_by_name(
    entity: Entity,
    parent_query: &Query<&ChildOf>,
    name_query: &Query<&Name>,
) -> bool {
    let mut current = entity;
    while let Ok(parent) = parent_query.get(current) {
        let parent_entity = parent.parent();
        if let Ok(name) = name_query.get(parent_entity) {
            let n = name.as_str();
            if n.contains("koroseosita1") || n.contains("koroseosita2") {
                return true;
            }
        }
        current = parent_entity;
    }
    false
}
fn is_floor(name: &Name) -> bool {
    let n = name.as_str();

    n.contains("geometry_520") || n.contains("geometry_521")
}
pub(super) fn manage_map_proximity_colliders(
    mut commands: Commands,
    time: Res<Time>,
    mut culling_timer: ResMut<CullingTimer>,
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

    name_query: Query<&Name>,
    parent_query: Query<&ChildOf>,
    root_query: Query<&MapColliderRoot>,

    mut map_mesh_query: Query<(Entity, &GlobalTransform, &mut MapChunkCulling)>,

    player_query: Query<&GlobalTransform, With<Player>>,
) {
    // ============================
    // Collider生成
    // ============================

    for (entity, mesh3d, transform, name, _child) in untracked_mesh_query.iter() {
        // MAP_COLの子じゃないものは無視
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
