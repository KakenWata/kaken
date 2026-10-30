use super::ik::IkState;
use super::map::MapColliderRoot;
use super::map::MapColliderScene;
use super::*;
use bevy::gltf::GltfAssetLabel;
use bevy::render::render_resource::Face;

/// Disable backface culling for map materials to fix rendering issues
/// when normals are not consistently oriented
pub fn fix_map_materials(mut materials: ResMut<Assets<StandardMaterial>>) {
    // Disable backface culling for all StandardMaterials
    // This fixes the issue where some faces are not visible due to incorrect normals
    for (_handle, material) in materials.iter_mut() {
        material.cull_mode = None;
    }
}

fn dragon_collision_shape() -> Collider {
    let vertices = vec![
        Vec3::new(-2.5, -10.0, -2.0),
        Vec3::new(2.5, -10.0, -2.0),
        Vec3::new(-2.5, -10.0, 2.0),
        Vec3::new(2.5, -10.0, 2.0),
        Vec3::new(-3.0, 0.0, -2.5),
        Vec3::new(3.0, 0.0, -2.5),
        Vec3::new(-3.0, 0.0, 2.5),
        Vec3::new(3.0, 0.0, 2.5),
        Vec3::new(-1.8, 10.0, -1.5),
        Vec3::new(1.8, 10.0, -1.5),
        Vec3::new(-1.8, 10.0, 1.5),
        Vec3::new(1.8, 10.0, 1.5),
    ];

    Collider::convex_hull(vertices).unwrap_or_else(|| Collider::cuboid(2.0, 2.0, 2.0))
}

/// Creates the map, boss, player, and shared animation resources.
pub fn setup_game(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    pause_menu.open = false;

    // Visual map
    commands.spawn((
        GameplayEntity,
        MapSceneRoot,
        WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(MAP_GLB))),
        Transform::IDENTITY,
    ));

    // Collision map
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
    let _dragon_entity = commands
        .spawn((
            GameplayEntity,
            Dragon,
            WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(DRAGON_GLTF))),
            Transform::from_xyz(-3.0, 10.0, 5.0).with_scale(Vec3::splat(0.5)),
            GlobalTransform::default(), // world position for attack zone checks
            RigidBody::Static,
            dragon_collision_shape(),
            super::character::Character::new(
                1000,
                1000,
                100,
                100,
                2,
                // Hit volume (full size: width, height, depth) used by the attack
                // zone checks in damage.rs. The boss entity hovers at y = 10 and its
                // mesh is several units across, so the volume is tall enough to be
                // reached from the arena floor: it spans y = 0..20 around the
                // entity origin. See [B1] / [B5] in memo2.txt.
                Vec3::new(6.0, 20.0, 6.0),
                super::character::damage::Team::Enemy,
            ),
            super::dragon::DragonBehavior::default(),
            super::dragon::DragonActCues::default(),
            super::dragon::PlaceholderAnimator::default(),
        ))
        .id();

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

    // Player FBX clips are converted to GLB and share the Siroino/Mixamo rig.
    let mut player_graph = AnimationGraph::new();
    let player_idle_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_IDLE_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_walk_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_WALK_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_sprint_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_SPRINT_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_sprint_left_node = player_graph.add_clip(
        asset_server
            .load(GltfAssetLabel::Animation(0).from_asset(PLAYER_SPRINT_LEFT_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_jog_diagonal_node = player_graph.add_clip(
        asset_server
            .load(GltfAssetLabel::Animation(0).from_asset(PLAYER_JOG_DIAGONAL_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_side_step_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_SIDE_STEP_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_jump_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_JUMP_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_roll_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_ROLL_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_guard_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_GUARD_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_cast_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_CAST_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_graph_handle = AnimationGraphHandle(graphs.add(player_graph));
    commands.insert_resource(PlayerAnimations {
        graph: player_graph_handle.clone(),
        idle_node: player_idle_node,
        walk_node: player_walk_node,
        sprint_node: player_sprint_node,
        sprint_left_node: player_sprint_left_node,
        jog_diagonal_node: player_jog_diagonal_node,
        side_step_node: player_side_step_node,
        jump_node: player_jump_node,
        roll_node: player_roll_node,
        guard_node: player_guard_node,
        cast_node: player_cast_node,
    });

    info!(
        "[Scene] Player animations loaded: idle = {:?}, walk = {:?}, sprint = {:?}",
        player_idle_node, player_walk_node, player_sprint_node
    );
    // ---------------------------------------------------------------------------
    // Player Spawn (Solo)
    // ---------------------------------------------------------------------------

    let player_entity = commands
        .spawn((
            GameplayEntity,
            Player,
            LocalPlayer,
            LookAngles {
                yaw: 0.0,
                pitch: 0.0,
            },
            // The arena floor at this spawn point is approximately y = -8.1.
            // Spawn at the collider's resting height instead of dropping from above.
            Transform::from_xyz(0.0, -7.8, 5.0),
            GlobalTransform::default(), // world position for attack zone checks
            RigidBody::Dynamic,
            Collider::capsule(0.15, PLAYER_COLLIDER_HALF_HEIGHT * 2.0 - 0.3),
            IkState::default(),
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
                // Hit volume (full size: width, height, depth) used by the
                // attack zone checks in damage.rs. Roughly a capsule around the
                // player model, so boss attacks can reach the player body and
                // not just its exact origin. See [B1] / [B5] in memo2.txt.
                Vec3::new(0.8, 1.8, 0.8),
                super::character::damage::Team::Player,
            ),
        ))
        .id();

    // Keep the imported armature upright while preserving its original model origin.
    commands.entity(player_entity).with_child((
        GameplayEntity,
        super::ik::PlayerVisualRoot,
        WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(PLAYER_GLB))),
        player_graph_handle,
        super::ik::upright_player_visual_transform(),
    ));

    info!("[Scene] Player model spawned with animation graph");

    // Camera is spawned by GameCameraPlugin
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::animation::AnimationClip;
    use bevy::asset::{AssetApp, AssetPlugin};
    use bevy::gltf::Gltf;

    #[test]
    fn setup_game_spawns_player_and_dragon() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<AnimationGraph>()
            .init_asset::<AnimationClip>()
            .init_asset::<Gltf>()
            .init_asset::<WorldAsset>()
            .init_asset::<Image>()
            .insert_resource(PauseMenuState::default())
            .add_systems(Startup, setup_game);

        app.world_mut().run_schedule(Startup);

        let world = app.world_mut();
        let mut players = world.query_filtered::<Entity, With<Player>>();
        let player_entities = players.iter(world).collect::<Vec<_>>();
        assert_eq!(player_entities.len(), 1);
        let player_transform = world.get::<Transform>(player_entities[0]).unwrap();
        assert_eq!(player_transform.translation, Vec3::new(0.0, -7.8, 5.0));
        let player = world.get::<Character>(player_entities[0]).unwrap();
        assert_eq!(player.hp, 100);
        assert_eq!(player.team, super::super::character::damage::Team::Player);

        let mut dragons = world.query_filtered::<Entity, With<Dragon>>();
        let dragon_entities = dragons.iter(world).collect::<Vec<_>>();
        assert_eq!(dragon_entities.len(), 1);
        let dragon = world.get::<Character>(dragon_entities[0]).unwrap();
        assert_eq!(dragon.hp, 1000);
        assert_eq!(dragon.team, super::super::character::damage::Team::Enemy);
    }
}
