use super::ik::IkState;
use super::map::MapColliderRoot;
use super::map::MapColliderScene;
use super::*;
use bevy::gltf::GltfAssetLabel;
use bevy::render::render_resource::Face;

const DRAGON_SPAWN_OFFSET_FROM_ELEVATOR: Vec3 = Vec3::new(-3.0, 10.0, 5.0);
const SELFTEST_DRAGON_POSITION: Vec3 = Vec3::new(-3.0, 10.0, 5.0);

#[derive(Resource, Default)]
pub(super) struct DragonEncounterSpawn {
    spawned: bool,
}

#[derive(Component)]
pub struct PlayerColliderInitialized {
    pub half_height: f32,
    pub radius: f32,
}

const PLAYER_INITIAL_COLLIDER_RADIUS: f32 = 0.153;
const PLAYER_INITIAL_COLLIDER_LENGTH: f32 = 0.786;

/// When true, all StandardMaterials render double-sided to work around
/// inconsistently oriented map normals. Set to `false` to restore backface
/// culling (cheaper fragment shading, but some faces may become invisible).
const DOUBLE_SIDED_MAP_MATERIALS: bool = true;

/// Disable backface culling for map materials to fix rendering issues
/// when normals are not consistently oriented
pub fn fix_map_materials(mut materials: ResMut<Assets<StandardMaterial>>) {
    if !DOUBLE_SIDED_MAP_MATERIALS {
        return;
    }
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

fn spawn_dragon(commands: &mut Commands, asset_server: &AssetServer, position: Vec3) {
    commands.spawn((
        GameplayEntity,
        Dragon,
        WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(DRAGON_GLTF))),
        Transform::from_translation(position).with_scale(Vec3::splat(0.5)),
        GlobalTransform::default(),
        RigidBody::Static,
        dragon_collision_shape(),
        super::character::Character::new(
            1000,
            1000,
            100,
            100,
            2,
            Vec3::new(6.0, 20.0, 6.0),
            super::character::damage::Team::Enemy,
        ),
        super::dragon::DragonBehavior::default(),
        super::dragon::DragonActCues::default(),
        super::dragon::PlaceholderAnimator::default(),
    ));
}

pub(super) fn spawn_dragon_after_elevator_arrival(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    elevator: Res<super::elevator::ElevatorState>,
    mut encounter: ResMut<DragonEncounterSpawn>,
) {
    if encounter.spawned || elevator.phase != Some(super::elevator::ElevatorPhase::Arrived) {
        return;
    }

    let Some(destination) = elevator.destination else {
        return;
    };

    spawn_dragon(
        &mut commands,
        &asset_server,
        destination + DRAGON_SPAWN_OFFSET_FROM_ELEVATOR,
    );
    encounter.spawned = true;
    info!("[Dragon] Spawned at elevator destination");
}

/// Creates the map, boss, player, and shared animation resources.
pub fn setup_game(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut dragon_encounter: ResMut<DragonEncounterSpawn>,
    selftest: Option<Res<super::combat_selftest::CombatSelfTest>>,
) {
    pause_menu.open = false;
    dragon_encounter.spawned = false;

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

    // Keep the automated combat harness independent of the elevator journey.
    if selftest.is_some() {
        let _dragon_entity = commands
            .spawn((
                GameplayEntity,
                Dragon,
                WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(DRAGON_GLTF))),
                Transform::from_translation(SELFTEST_DRAGON_POSITION).with_scale(Vec3::splat(0.5)),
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
        dragon_encounter.spawned = true;
    }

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

    let player_spawn_position = Vec3::new(0.0, -7.98, 5.0);
    let player_entity = commands
        .spawn((
            GameplayEntity,
            Player,
            LocalPlayer,
            super::player::PlayerRecoveryCheckpoint {
                position: player_spawn_position,
            },
            LookAngles {
                yaw: 0.0,
                pitch: 0.0,
            },
            // Match the collider bottom to the arena floor at the spawn point.
            Transform::from_translation(player_spawn_position),
            GlobalTransform::default(), // world position for attack zone checks
            RigidBody::Dynamic,
            Collider::capsule(
                PLAYER_INITIAL_COLLIDER_RADIUS,
                PLAYER_INITIAL_COLLIDER_LENGTH,
            ),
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

pub fn initialize_player_collider(
    mut commands: Commands,
    players: Query<
        (Entity, &Children, &Transform),
        (With<Player>, Without<PlayerColliderInitialized>),
    >,
    visual_roots: Query<&Children, With<super::ik::PlayerVisualRoot>>,
    children_query: Query<&Children>,
    mesh_query: Query<(&Mesh3d, &GlobalTransform)>,
    meshes: Res<Assets<Mesh>>,
) {
    for (player_entity, children, player_transform) in &players {
        let mut stack = Vec::new();

        for child in children.iter() {
            if let Ok(root_children) = visual_roots.get(child) {
                stack.extend(root_children.iter());
            }
        }

        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        let mut found = false;

        while let Some(entity) = stack.pop() {
            if let Ok((mesh_handle, global_transform)) = mesh_query.get(entity) {
                if let Some(mesh) = meshes.get(&mesh_handle.0) {
                    if let Some(positions) = mesh
                        .attribute(Mesh::ATTRIBUTE_POSITION)
                        .and_then(|attribute| attribute.as_float3())
                    {
                        let matrix = global_transform.to_matrix();

                        for position in positions {
                            let world_position =
                                matrix.transform_point3(Vec3::from_array(*position));

                            min_y = min_y.min(world_position.y);
                            max_y = max_y.max(world_position.y);
                            found = true;
                        }
                    }
                }
            }
            if let Ok(descendants) = children_query.get(entity) {
                stack.extend(descendants.iter());
            }
        }

        if !found {
            continue;
        }

        let height = max_y - min_y;

        if !height.is_finite() || height <= 0.1 {
            continue;
        }

        let radius = (height * 0.14).clamp(0.14, 0.22);
        let capsule_length = (height - radius * 2.0).max(0.0);
        commands.entity(player_entity).insert((
            Collider::capsule(radius, capsule_length),
            PlayerColliderInitialized {
                half_height: height * 0.5,
                radius,
            },
        ));

        info!(
            "[Player] Collider initialized: model_height={:.3}, radius={:.3}, length={:.3}",
            height, radius, capsule_length
        );
        info!(
            "[Player collider debug] mesh_bottom_y={:.3} mesh_top_y={:.3} mesh_height={:.3} root_relative_bounds=[{:.3},{:.3}]",
            min_y,
            max_y,
            max_y - min_y,
            min_y - player_transform.translation.y,
            max_y - player_transform.translation.y,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::animation::AnimationClip;
    use bevy::asset::{AssetApp, AssetPlugin};
    use bevy::gltf::Gltf;

    #[test]
    fn setup_game_spawns_dragon_after_elevator_arrival() {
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
            .init_resource::<DragonEncounterSpawn>()
            .init_resource::<super::elevator::ElevatorState>()
            .add_systems(Startup, setup_game)
            .add_systems(Update, spawn_dragon_after_elevator_arrival);

        app.world_mut().run_schedule(Startup);

        let world = app.world_mut();
        let mut players = world.query_filtered::<Entity, With<Player>>();
        let player_entities = players.iter(world).collect::<Vec<_>>();
        assert_eq!(player_entities.len(), 1);
        let player_transform = world.get::<Transform>(player_entities[0]).unwrap();
        assert_eq!(player_transform.translation, Vec3::new(0.0, -7.98, 5.0));
        let player = world.get::<Character>(player_entities[0]).unwrap();
        assert_eq!(player.hp, 100);
        assert_eq!(player.team, super::super::character::damage::Team::Player);

        let mut dragons = world.query_filtered::<Entity, With<Dragon>>();
        assert_eq!(dragons.iter(world).count(), 0);

        {
            let mut elevator = world.resource_mut::<super::elevator::ElevatorState>();
            elevator.phase = Some(super::elevator::ElevatorPhase::Arrived);
            elevator.destination = Some(Vec3::new(34.0, 12.0, -106.0));
        }
        app.update();

        let world = app.world_mut();
        let mut dragons = world.query_filtered::<Entity, With<Dragon>>();
        let dragon_entities = dragons.iter(world).collect::<Vec<_>>();
        assert_eq!(dragon_entities.len(), 1);
        let dragon_transform = world.get::<Transform>(dragon_entities[0]).unwrap();
        assert_eq!(dragon_transform.translation, Vec3::new(31.0, 22.0, -101.0));
        let dragon = world.get::<Character>(dragon_entities[0]).unwrap();
        assert_eq!(dragon.hp, 1000);
        assert_eq!(dragon.team, super::super::character::damage::Team::Enemy);

        app.update();
        let world = app.world_mut();
        let mut dragons = world.query_filtered::<Entity, With<Dragon>>();
        assert_eq!(dragons.iter(world).count(), 1);
    }
}
