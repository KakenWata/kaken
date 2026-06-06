use super::*;
use bevy::gltf::GltfAssetLabel;
use bevy::render::render_resource::Face;
use bevy_mesh::Indices;
use bevy_mesh::Mesh;
use bevy_mesh::VertexAttributeValues;

// 🚀 Avianのインポート
use avian3d::prelude::*;

#[derive(Component)]
pub struct MapSceneRoot;

// ✨ カリング状態と、最初につくった本物のコライダー（トリメッシュ）を安全にバックアップしておく
#[derive(Component)]
pub struct MapChunkCulling {
    pub local_center: Vec3,
    pub saved_collider: Collider, // 本物のトリメッシュをここに保管
    pub is_active: bool,
}

fn mesh_to_trimesh(mesh: &Mesh) -> Option<(Vec<Vec3>, Vec<[u32; 3]>, Vec3)> {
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

    Some((positions, indices, center))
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
    commands.spawn((
        GameplayEntity,
        SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(MAP_GLB))),
        Transform::from_xyz(1.2, 3.0, 5.0),
        MapSceneRoot,
    ));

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
        super::character::Character::new(100, 100, 100, 100, 1),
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

pub(super) fn manage_map_proximity_colliders(
    mut commands: Commands,
    meshes: Res<Assets<Mesh>>,
    untracked_mesh_query: Query<(Entity, &Mesh3d), (Added<Mesh3d>, Without<MapChunkCulling>)>,
    mut map_mesh_query: Query<(Entity, &GlobalTransform, &mut MapChunkCulling)>,
    player_query: Query<&GlobalTransform, With<Player>>,
    parent_query: Query<&ChildOf>,
    root_query: Query<&MapSceneRoot>,
) {
    // 💡 1. 初期フレーム：コライダーを生成して登録
    for (entity, mesh3d) in untracked_mesh_query.iter() {
        if !is_part_of_map(entity, &parent_query, &root_query) {
            continue;
        }

        if let Some(mesh) = meshes.get(&mesh3d.0) {
            if let Some((vertices, indices, local_center)) = mesh_to_trimesh(mesh) {
                let collider = Collider::trimesh(vertices, indices);

                commands
                    .entity(entity)
                    .insert(collider.clone())
                    .insert(RigidBody::Static)
                    .insert(MapChunkCulling {
                        local_center,
                        saved_collider: collider,
                        is_active: true,
                    });
            }
        }
    }

    // 💡 2. プレイヤー位置取得
    let Ok(player_transform) = player_query.single() else {
        return;
    };
    let player_pos = player_transform.translation();
    let activation_distance = 35.0;

    // 💡 3. カリング判定ループ
    for (entity, global_transform, mut culling) in map_mesh_query.iter_mut() {
        let actual_mesh_world_pos = global_transform.transform_point(culling.local_center);
        let distance = player_pos.distance(actual_mesh_world_pos);

        // 🚀【超重要】プレイヤーの足元（真下）にあるチャンクかどうかを大まかに判定
        // XZ平面での距離が極めて近い（自分の真上・真下付近にある）場合はカリングを強制スキップ
        let is_standing_on_it = (player_pos.x - actual_mesh_world_pos.x).abs() < 15.0
            && (player_pos.z - actual_mesh_world_pos.z).abs() < 15.0;

        if distance <= activation_distance || is_standing_on_it {
            if !culling.is_active {
                // 🟩 近づいた、または足元にある：本物のコライダーを再挿入
                commands
                    .entity(entity)
                    .insert(culling.saved_collider.clone());
                culling.is_active = true;
            }
        } else {
            if culling.is_active {
                // 🟥 遠ざかった：半径0.0の超極小球体にすり替える
                commands.entity(entity).insert(Collider::sphere(0.0));
                culling.is_active = false;
            }
        }
    }
}
