use avian3d::prelude::*;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy::render::render_resource::Face;

use super::*;

// ワールド（地面・背景・ドラゴン/プレイヤー生成）をまとめて行う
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

    // Tent
    commands.spawn((
        GameplayEntity,
        SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(TENT_GLTF))),
        Transform::from_xyz(1.2, 0.0, 5.0),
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
    ));

    // Third person camera
    commands.spawn((
        GameplayEntity,
        ThirdPersonCamera,
        Camera3d::default(),
        Transform::from_xyz(0.0, PLAYER_HEIGHT + 2.2, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

