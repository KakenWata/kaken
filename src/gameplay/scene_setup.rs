use super::*;
use bevy::gltf::GltfAssetLabel;
use bevy::render::render_resource::Face;
use bevy_mesh::Indices;
use bevy_mesh::Mesh;
use bevy_mesh::VertexAttributeValues;

#[derive(Component)]
pub struct MapSceneRoot;

#[derive(Component)]
pub struct MapChunkCulling {
    pub local_center: Vec3,
    pub local_half_extents: Vec3,
    pub saved_collider: Collider, // 本物のトリメッシュをここに保管
    pub is_active: bool,
}

fn mesh_to_trimesh(mesh: &Mesh) -> Option<(Vec<Vec3>, Vec<[u32; 3]>, Vec3, Vec3)> {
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
    commands.spawn((
        GameplayEntity,
        SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(MAP_GLB))),
        Transform::from_xyz(1.2, 3.0, 5.0).with_scale(Vec3::splat(1.0)),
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
// 名前による除外判定を含めたチェック関数
fn is_excluded_by_name(
    entity: Entity,
    parent_query: &Query<&ChildOf>,
    name_query: &Query<&Name>,
) -> bool {
    let mut current = entity;
    // 自身からルートに向かって親を辿る
    while let Ok(parent) = parent_query.get(current) {
        let parent_entity = parent.parent();

        // 親に名前があればチェック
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
pub(super) fn manage_map_proximity_colliders(
    mut commands: Commands,
    meshes: Res<Assets<Mesh>>,
    untracked_mesh_query: Query<
        (Entity, &Mesh3d, Option<&Name>),
        (Added<Mesh3d>, Without<MapChunkCulling>),
    >,
    name_query: Query<&Name>,
    mut map_mesh_query: Query<(Entity, &GlobalTransform, &mut MapChunkCulling)>,
    player_query: Query<&GlobalTransform, With<Player>>,
    parent_query: Query<&ChildOf>,
    root_query: Query<&MapSceneRoot>,
) {
    // 💡 1. 初期フレーム：コライダーを生成して登録
    for (entity, mesh3d, name) in untracked_mesh_query.iter() {
        if is_excluded_by_name(entity, &parent_query, &name_query) {
            continue; // 除外！
        }
        if !is_part_of_map(entity, &parent_query, &root_query) {
            continue;
        }

        if let Some(mesh) = meshes.get(&mesh3d.0) {
            if let Some((vertices, indices, local_center, local_half_extents)) =
                mesh_to_trimesh(mesh)
            {
                let collider = Collider::trimesh(vertices, indices);

                commands
                    .entity(entity)
                    .insert(collider.clone())
                    .insert(RigidBody::Static)
                    .insert(MapChunkCulling {
                        local_center,
                        local_half_extents,
                        saved_collider: collider,
                        is_active: true,
                    })
                    .insert(CollisionLayers::new(0, 0));
            }
        }
    }

    // 💡 2. プレイヤー位置取得
    let Ok(player_transform) = player_query.single() else {
        return;
    };
    let player_pos = player_transform.translation();

    // 🚀 マップの拡大に合わせてカリングの有効化距離も広げる
    let activation_distance = 100.0; // 元の 35.0 * 3.0

    // 💡 3. カリング判定ループ
    for (entity, global_transform, mut culling) in map_mesh_query.iter_mut() {
        // Transformが自動適用されるため、中心点も元のGlobalTransformを使って正しくワールド座標に変換されます
        let actual_mesh_world_pos = global_transform.transform_point(culling.local_center);
        let world_half_extents = global_transform
            .to_matrix()
            .transform_vector3(culling.local_half_extents)
            .abs();
        let distance = player_pos.distance(actual_mesh_world_pos);
        let effective_activation_distance = activation_distance + world_half_extents.length();
        let is_standing_on_it = (player_pos.x - actual_mesh_world_pos.x).abs()
            <= world_half_extents.x + 45.0
            && (player_pos.z - actual_mesh_world_pos.z).abs() <= world_half_extents.z + 45.0;
        let should_be_active = distance <= effective_activation_distance || is_standing_on_it;
        if should_be_active != culling.is_active {
            if should_be_active {
                // 🟩 近くに来た：Colliderを復活させて有効化
                commands
                    .entity(entity)
                    .insert(culling.saved_collider.clone()) // ここで saved_collider を使う！
                    .insert(RigidBody::Static)
                    .insert(CollisionLayers::new(0, 0));
            } else {
                // 🟥 遠ざかった：Colliderを削除して物理演算から完全に除外
                commands
                    .entity(entity)
                    .remove::<Collider>()
                    .remove::<RigidBody>();
            }
            culling.is_active = should_be_active;
        }
        // // 状態が切り替わる時だけコマンドを発行する（重要）
        // if should_be_active != culling.is_active {
        //     if should_be_active {
        //         // 🟩 有効化
        //         commands.entity(entity).insert(CollisionLayers::new(0, 0));
        //     } else {
        //         // 🟥 無効化
        //         commands.entity(entity).insert(CollisionLayers::new(1, 1));
        //     }
        //     culling.is_active = should_be_active;
        // }
        // // カリング判定ループ内：
        // if distance <= effective_activation_distance || is_standing_on_it {
        //     // 🟩 有効化：グループ 0 に戻す
        //     commands.entity(entity).insert(CollisionLayers::new(0, 0));
        // } else {
        //     // 🟥 無効化：グループを「何も衝突しないレイヤー」に変更する
        //     // 削除しないので、物理エンジンはパニックになりません
        //     commands.entity(entity).insert(CollisionLayers::new(1, 1));
        // }
        // if distance <= effective_activation_distance || is_standing_on_it {
        //     if !culling.is_active {
        //         // 🟩 近づいた、または足元にある：本物のコライダーを再挿入
        //         commands
        //             .entity(entity)
        //             .insert(culling.saved_collider.clone())
        //             .insert(RigidBody::Static);
        //         culling.is_active = true;
        //     }
        // } else {
        //     if culling.is_active {
        //         // 🟥 遠ざかった：コライダーを削除して当たり判定を無効化
        //         commands
        //             .entity(entity)
        //             .remove::<Collider>()
        //             .remove::<RigidBody>();

        //         culling.is_active = false;
        //     }
        // }
    }
}
