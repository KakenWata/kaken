use avian3d::prelude::*;
use bevy::prelude::*;

use super::components::GameplayEntity;
use super::constants::{JUMP_SPEED, PLAYER_COLLIDER_HALF_HEIGHT};
use super::{MapColliderScene, PauseMenuState, Player};

const ELEVATOR_START_VISUAL: &str = "elevator";
const ELEVATOR_END_VISUAL: &str = "goal";
const ELEVATOR_PLATFORM_COLLIDER: &str = "elevator";

const ELEVATOR_SPEED: f32 = 3.0;
const HEIGHT_OFFSET: f32 = 15.0;
const ACTIVATION_RADIUS: f32 = 5.0;
const ARRIVAL_DISTANCE: f32 = 0.25;
const PLATFORM_HEIGHT_TOLERANCE: f32 = 5.0;
const PLATFORM_HALF_HEIGHT: f32 = 1.0;
const PLATFORM_RADIUS: f32 = 2.0;
const PLAYER_HALF_EXTENT: f32 = 0.3;
const PLAYER_HALF_HEIGHT: f32 = PLAYER_COLLIDER_HALF_HEIGHT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevatorPhase {
    Idle,
    Ascending,
    Moving,
    Descending,
    Arrived,
}

#[derive(Resource, Default)]
pub struct ElevatorState {
    pub start: Option<Vec3>,
    pub destination: Option<Vec3>,
    pub platform: Option<Entity>,
    pub phase: Option<ElevatorPhase>,
    high_start: Option<Vec3>,
    high_destination: Option<Vec3>,
    rider: Option<Entity>,
    init_complete: bool,
    missing_nodes_logged: bool,
    colliders_logged: bool,
    moving_log_timer: f32,
}

#[derive(Component)]
pub struct ElevatorTransport;

/// Marks the GLB collider mesh reparented onto the moving platform.
#[derive(Component)]
struct ElevatorPlatformCollider;

pub fn reset_elevator(mut state: ResMut<ElevatorState>) {
    *state = ElevatorState::default();
}

fn is_under_root(entity: Entity, root: Entity, parents: &Query<&ChildOf>) -> bool {
    let mut current = entity;
    loop {
        if current == root {
            return true;
        }

        let Ok(parent) = parents.get(current) else {
            return false;
        };
        current = parent.parent();
    }
}

fn local_transform_under_platform(
    platform_start: Vec3,
    child_global: &GlobalTransform,
) -> Transform {
    let parent = Transform::from_translation(platform_start);
    let inverse_parent = parent.to_matrix().inverse();
    Transform::from_matrix(inverse_parent * child_global.to_matrix())
}

fn platform_destination_at_goal(goal_global: &GlobalTransform) -> Vec3 {
    let goal_half_height = goal_global.compute_transform().scale.y.abs();
    goal_global.translation() + Vec3::Y * (goal_half_height + PLATFORM_HALF_HEIGHT)
}

fn log_missing_nodes_once(state: &mut ElevatorState, message: &str) {
    if !state.missing_nodes_logged {
        warn!("[Elevator] {message}");
        state.missing_nodes_logged = true;
    }
}

fn record_elevator_visual(
    entity: Entity,
    name: &str,
    global_transform: GlobalTransform,
    in_collider_scene: bool,
    start_visual: &mut Option<(Entity, GlobalTransform)>,
    end_visual: &mut Option<GlobalTransform>,
) {
    if in_collider_scene {
        return;
    }

    if name == ELEVATOR_START_VISUAL && start_visual.is_none() {
        *start_visual = Some((entity, global_transform));
    } else if name == ELEVATOR_END_VISUAL && end_visual.is_none() {
        *end_visual = Some(global_transform);
    }
}

/// Finds elevator nodes in the loaded map and builds a single kinematic platform entity
/// that owns both the start visual mesh and the moving collider mesh.
pub fn initialize_elevator(
    mut commands: Commands,
    collider_scene: Res<MapColliderScene>,
    nodes: Query<(Entity, &Name, &GlobalTransform)>,
    parents: Query<&ChildOf>,
    mut state: ResMut<ElevatorState>,
) {
    if state.init_complete {
        return;
    }

    let mut start_visual: Option<(Entity, GlobalTransform)> = None;
    let mut end_visual: Option<GlobalTransform> = None;
    let mut platform_collider: Option<(Entity, GlobalTransform)> = None;

    for (entity, name, global_transform) in &nodes {
        let in_collider_scene = is_under_root(entity, collider_scene.0, &parents);

        if name.as_str().contains("elevator") && !state.colliders_logged {
            // info!(
            //     "[Elevator] Found 'elevator' node: {} at {:?} (collider scene: {})",
            //     name,
            //     global_transform.translation(),
            //     in_collider_scene
            // );
        }

        record_elevator_visual(
            entity,
            name.as_str(),
            *global_transform,
            in_collider_scene,
            &mut start_visual,
            &mut end_visual,
        );

        if name.as_str() == ELEVATOR_PLATFORM_COLLIDER && in_collider_scene {
            platform_collider = Some((entity, *global_transform));
            // info!("[Elevator] Found platform collider: {}", name);
        }
    }

    state.colliders_logged = true;

    let Some((visual_entity, visual_global)) = start_visual else {
        log_missing_nodes_once(&mut state, "Start visual node not found (elevator)");
        return;
    };

    let Some((collider_entity, collider_global)) = platform_collider else {
        log_missing_nodes_once(
            &mut state,
            "Platform collider not found in collider scene (elevator)",
        );
        return;
    };

    let start = visual_global.translation();
    let destination = end_visual.map_or_else(
        || {
            log_missing_nodes_once(
                &mut state,
                "Destination visual node not found; using vertical elevator route",
            );
            start + Vec3::Y * HEIGHT_OFFSET
        },
        |goal_global| platform_destination_at_goal(&goal_global),
    );
    let high_start = start + Vec3::Y * HEIGHT_OFFSET;
    let high_destination = destination + Vec3::Y * HEIGHT_OFFSET;

    let platform_entity = commands
        .spawn((
            GameplayEntity,
            Name::new("ElevatorTransport"),
            ElevatorTransport,
            RigidBody::Kinematic,
            LinearVelocity::ZERO,
            Transform::from_translation(start),
            GlobalTransform::default(),
            Visibility::Inherited,
            Collider::cylinder(2.0, 2.0),
        ))
        .id();

    let visual_local = local_transform_under_platform(start, &visual_global);
    commands
        .entity(visual_entity)
        .insert((ChildOf(platform_entity), visual_local));

    let collider_local = local_transform_under_platform(start, &collider_global);
    commands.entity(collider_entity).insert((
        ChildOf(platform_entity),
        collider_local,
        Visibility::Hidden,
        ElevatorPlatformCollider,
    ));

    state.start = Some(start);
    state.destination = Some(destination);
    state.platform = Some(platform_entity);
    state.high_start = Some(high_start);
    state.high_destination = Some(high_destination);
    state.rider = None;
    state.phase = Some(ElevatorPhase::Idle);
    state.init_complete = true;

    // info!(
    //     "[Elevator] Platform {:?} initialized at {:?} (visual {:?}, collider {:?})",
    //     platform_entity, start, visual_entity, collider_entity
    // );
    // info!(
    //     "[Elevator] Route: start={:?}, destination={:?}, high_start={:?}, high_destination={:?}",
    //     start,
    //     destination,
    //     start + Vec3::Y * HEIGHT_OFFSET,
    //     destination + Vec3::Y * HEIGHT_OFFSET
    // );
}

/// Keeps an acquired rider aligned with the platform across both ascent and descent.
pub fn sync_elevator_rider(
    mut state: ResMut<ElevatorState>,
    mut platforms: Query<(&Position, &LinearVelocity), With<ElevatorTransport>>,
    mut players: Query<
        (Entity, &mut Position, &mut LinearVelocity),
        (With<Player>, Without<ElevatorTransport>),
    >,
) {
    let Some(platform_entity) = state.platform else {
        return;
    };
    let Ok((platform_position, platform_velocity)) = platforms.get_mut(platform_entity) else {
        return;
    };
    let platform_position = platform_position.0;
    let platform_velocity = platform_velocity.0;

    let Ok((player_entity, mut player_position, mut player_velocity)) = players.single_mut() else {
        state.rider = None;
        return;
    };
    let offset = player_position.0 - platform_position;
    let horizontal_distance = Vec2::new(offset.x, offset.z).length();
    let feet_gap =
        player_position.y - PLAYER_HALF_HEIGHT - (platform_position.y + PLATFORM_HALF_HEIGHT);
    let is_riding = if state.rider == Some(player_entity) {
        horizontal_distance <= PLATFORM_RADIUS + PLAYER_HALF_EXTENT
            && player_velocity.y < JUMP_SPEED * 0.75
    } else {
        horizontal_distance <= PLATFORM_RADIUS + PLAYER_HALF_EXTENT
            && (-0.25..=0.5).contains(&feet_gap)
    };

    if !is_riding {
        state.rider = None;
        return;
    }

    state.rider = Some(player_entity);
    player_position.y = platform_position.y + PLATFORM_HALF_HEIGHT + PLAYER_HALF_HEIGHT;
    player_velocity.y = platform_velocity.y;
}

/// Drives the kinematic platform along the elevator route using physics velocity.
pub fn elevator_system(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut state: ResMut<ElevatorState>,
    mut platforms: Query<
        (&mut Transform, &mut Position, &mut LinearVelocity),
        With<ElevatorTransport>,
    >,
    players: Query<(Entity, &Position), (With<Player>, Without<ElevatorTransport>)>,
) {
    if pause_menu.open {
        return;
    }

    if !state.init_complete {
        return;
    }

    let (Some(_start), Some(destination), Some(platform_entity)) =
        (state.start, state.destination, state.platform)
    else {
        return;
    };

    let (Some(high_start), Some(high_destination), Some(phase)) =
        (state.high_start, state.high_destination, state.phase)
    else {
        return;
    };

    let Ok(platform) = platforms.get_mut(platform_entity) else {
        warn!("[Elevator] Platform entity missing elevator disabled");
        state.init_complete = false;
        state.platform = None;
        state.phase = None;
        return;
    };

    let (mut transform, mut position, mut linear_velocity) = platform;
    let platform_position = position.0;

    // Log platform position during Moving phase for debugging (once per second)
    if state.phase == Some(ElevatorPhase::Moving) {
        state.moving_log_timer += time.delta_secs();
        if state.moving_log_timer >= 1.0 {
            info!(
                "[Elevator] Moving phase - Platform pos: {:?}, Target: {:?}",
                platform_position, high_destination
            );
            state.moving_log_timer = 0.0;
        }
    }

    let player_pos_for_activation = players.single().ok().map(|(_, position)| position.0);

    if phase == ElevatorPhase::Idle {
        let Some(player_pos) = player_pos_for_activation else {
            *linear_velocity = LinearVelocity::ZERO;
            return;
        };
        let horizontal_distance = Vec2::new(
            player_pos.x - platform_position.x,
            player_pos.z - platform_position.z,
        )
        .length();
        let vertical_distance = player_pos.y - platform_position.y;

        // Always log for debugging (only once per second to avoid spam)
        // info!(
        //     "[Elevator] Player pos: {:?}, Platform pos: {:?}, H-dist: {:.2}, V-dist: {:.2}",
        //     player_pos, platform_position, horizontal_distance, vertical_distance
        // );

        if horizontal_distance <= ACTIVATION_RADIUS
            && vertical_distance >= -2.0
            && vertical_distance <= PLATFORM_HEIGHT_TOLERANCE
        {
            state.phase = Some(ElevatorPhase::Ascending);
            info!("[Elevator] Started ascending");
        } else {
            *linear_velocity = LinearVelocity::ZERO;
            return;
        }
    }

    if state.phase == Some(ElevatorPhase::Arrived) {
        *linear_velocity = LinearVelocity::ZERO;
        return;
    }

    let phase = state.phase.unwrap_or(ElevatorPhase::Idle);

    let target = match phase {
        ElevatorPhase::Ascending => high_start,
        ElevatorPhase::Moving => high_destination,
        ElevatorPhase::Descending => destination,
        ElevatorPhase::Idle | ElevatorPhase::Arrived => return,
    };

    let current = position.0;
    let offset = target - current;
    let distance = offset.length();

    if distance <= ARRIVAL_DISTANCE {
        transform.translation = target;
        position.0 = target;
        *linear_velocity = LinearVelocity::ZERO;

        match phase {
            ElevatorPhase::Ascending => {
                if high_start.distance(high_destination) <= ARRIVAL_DISTANCE {
                    state.phase = Some(ElevatorPhase::Arrived);
                    info!("[Elevator] Reached destination");
                } else {
                    state.phase = Some(ElevatorPhase::Moving);
                    info!("[Elevator] Reached upper level");
                }
            }
            ElevatorPhase::Moving => {
                state.phase = Some(ElevatorPhase::Descending);
                info!("[Elevator] Moving down to destination");
            }
            ElevatorPhase::Descending => {
                state.phase = Some(ElevatorPhase::Arrived);
                info!("[Elevator] Arrived at {:?}", destination);
            }
            _ => {}
        }
        return;
    }

    let dt = time.delta_secs().max(f32::EPSILON);
    let step = ELEVATOR_SPEED * dt;
    let speed = if step >= distance {
        distance / dt
    } else {
        ELEVATOR_SPEED
    };

    linear_velocity.0 = offset.normalize() * speed;
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn elevator_physics_app() -> (App, Entity, Entity, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            bevy::asset::AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
            PhysicsPlugins::default(),
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            1.0 / 60.0,
        )))
        .insert_resource(PauseMenuState::default());

        // Match the elevator node and collider bounds in assets/3d/map/mainMap.glb.
        let start = Vec3::new(22.4166126, -8.4821758, -57.3067627);
        let goal = Vec3::new(34.4170074, 11.9376793, -106.043602);
        let elevator_rotation = Quat::from_xyzw(0.0, 0.928003, 0.0, 0.37257272);
        let elevator_scale = Vec3::new(4.5751948, 0.101197585, 4.5751948);
        let collider_vertices = [
            Vec3::new(-1.0, -19.920633, -1.0),
            Vec3::new(1.0, -19.920633, -1.0),
            Vec3::new(1.0, 1.0, -1.0),
            Vec3::new(-1.0, 1.0, -1.0),
            Vec3::new(-1.0, -19.920633, 1.0),
            Vec3::new(1.0, -19.920633, 1.0),
            Vec3::new(1.0, 1.0, 1.0),
            Vec3::new(-1.0, 1.0, 1.0),
        ];
        let collider_transform = Transform::from_translation(start)
            .with_rotation(elevator_rotation)
            .with_scale(elevator_scale);

        let collider_root = app
            .world_mut()
            .spawn((
                Name::new("ColliderRoot"),
                Transform::IDENTITY,
                GlobalTransform::IDENTITY,
            ))
            .id();
        let visual = app
            .world_mut()
            .spawn((
                Name::new(ELEVATOR_START_VISUAL),
                collider_transform,
                GlobalTransform::from(collider_transform),
            ))
            .id();
        app.world_mut().spawn((
            Name::new(ELEVATOR_END_VISUAL),
            Transform::from_translation(goal)
                .with_scale(Vec3::new(31.270407, 0.6916623, 31.270407)),
            GlobalTransform::from(
                Transform::from_translation(goal)
                    .with_scale(Vec3::new(31.270407, 0.6916623, 31.270407)),
            ),
        ));
        let collider = app
            .world_mut()
            .spawn((
                Name::new(ELEVATOR_PLATFORM_COLLIDER),
                ChildOf(collider_root),
                collider_transform,
                GlobalTransform::from(collider_transform),
                Collider::convex_hull(collider_vertices.to_vec())
                    .expect("asset-shaped elevator collider should be valid"),
            ))
            .id();
        let player = app
            .world_mut()
            .spawn((
                Player,
                Transform::from_translation(
                    start + Vec3::Y * (PLATFORM_HALF_HEIGHT + PLAYER_HALF_HEIGHT),
                ),
                GlobalTransform::IDENTITY,
                Position(start + Vec3::Y * (PLATFORM_HALF_HEIGHT + PLAYER_HALF_HEIGHT)),
                RigidBody::Dynamic,
                Collider::cuboid(
                    PLAYER_HALF_EXTENT * 2.0,
                    PLAYER_HALF_HEIGHT * 2.0,
                    PLAYER_HALF_EXTENT * 2.0,
                ),
                LinearVelocity::ZERO,
                LockedAxes::ROTATION_LOCKED,
            ))
            .id();

        app.insert_resource(MapColliderScene(collider_root))
            .init_resource::<ElevatorState>()
            .add_systems(
                FixedUpdate,
                (initialize_elevator, elevator_system, sync_elevator_rider).chain(),
            );
        app.finish();

        (app, collider_root, visual, collider, player)
    }

    #[test]
    fn physics_rider_stays_on_elevator_and_visual_and_collider_follow_it() {
        let (mut app, collider_root, visual, collider, player) = elevator_physics_app();
        app.world_mut().run_schedule(FixedUpdate);
        let platform = app
            .world()
            .resource::<ElevatorState>()
            .platform
            .expect("elevator initialization should create its transport");
        assert!(app.world().get::<Collider>(platform).is_some());
        let initial_visual = app
            .world()
            .get::<GlobalTransform>(visual)
            .unwrap()
            .compute_transform();
        let initial_collider = app
            .world()
            .get::<GlobalTransform>(collider)
            .unwrap()
            .compute_transform();
        let mut max_rider_gap: f32 = 0.0;
        let mut worst_rider_gap = (0, ElevatorPhase::Idle, Vec3::ZERO, Vec3::ZERO);
        let mut visited_phases = Vec::new();

        for frame in 0..(60 * 40) {
            app.update();

            let phase = app
                .world()
                .resource::<ElevatorState>()
                .phase
                .expect("elevator phase should remain initialized");
            if visited_phases.last() != Some(&phase) {
                visited_phases.push(phase);
            }
            let platform = app
                .world()
                .resource::<ElevatorState>()
                .platform
                .expect("elevator initialization should create its transport");
            let platform_position = app.world().get::<Position>(platform).unwrap().0;
            let player_position = app.world().get::<Position>(player).unwrap().0;
            let rider_gap = player_position.y
                - PLAYER_HALF_HEIGHT
                - (platform_position.y + PLATFORM_HALF_HEIGHT);
            if rider_gap.abs() > max_rider_gap {
                max_rider_gap = rider_gap.abs();
                worst_rider_gap = (
                    frame,
                    app.world()
                        .resource::<ElevatorState>()
                        .phase
                        .unwrap_or(ElevatorPhase::Idle),
                    player_position,
                    platform_position,
                );
            }

            let visual_global = app.world().get::<GlobalTransform>(visual).unwrap();
            let collider_global = app.world().get::<GlobalTransform>(collider).unwrap();
            assert!(
                visual_global.translation().distance(platform_position) < 0.02,
                "elevator visual detached from transport: visual={:?}, platform={platform_position:?}",
                visual_global.translation()
            );
            assert!(
                collider_global.translation().distance(platform_position) < 0.02,
                "elevator collider detached from transport: collider={:?}, platform={platform_position:?}",
                collider_global.translation()
            );
            let visual_transform = visual_global.compute_transform();
            let collider_transform = collider_global.compute_transform();
            assert!(
                visual_transform
                    .scale
                    .abs_diff_eq(initial_visual.scale, 0.001)
                    && visual_transform.rotation.dot(initial_visual.rotation).abs() > 0.999,
                "elevator visual transform changed while moving"
            );
            assert!(
                collider_transform
                    .scale
                    .abs_diff_eq(initial_collider.scale, 0.001)
                    && collider_transform
                        .rotation
                        .dot(initial_collider.rotation)
                        .abs()
                        > 0.999,
                "elevator collider transform changed while moving"
            );

            assert!(
                player_position.y > platform_position.y + 0.5,
                "player fell through elevator: player={player_position:?}, platform={platform_position:?}"
            );
            let horizontal_distance = Vec2::new(
                player_position.x - platform_position.x,
                player_position.z - platform_position.z,
            )
            .length();
            assert!(
                horizontal_distance <= PLATFORM_RADIUS + PLAYER_HALF_EXTENT + 0.1,
                "player left the moving elevator before destination: player={player_position:?}, platform={platform_position:?}"
            );
        }

        let state = app.world().resource::<ElevatorState>();
        let platform = state.platform.unwrap();
        let platform_position = app.world().get::<Position>(platform).unwrap().0;
        let player_position = app.world().get::<Position>(player).unwrap().0;
        assert_eq!(state.phase, Some(ElevatorPhase::Arrived));
        assert_eq!(
            visited_phases,
            vec![
                ElevatorPhase::Ascending,
                ElevatorPhase::Moving,
                ElevatorPhase::Descending,
                ElevatorPhase::Arrived,
            ]
        );
        assert_eq!(state.rider, Some(player));
        assert!(
            platform_position.distance(state.destination.unwrap()) < ARRIVAL_DISTANCE,
            "elevator did not reach its destination: platform={platform_position:?}, destination={:?}",
            state.destination.unwrap()
        );
        assert!(
            max_rider_gap < 0.2,
            "player drifted from the moving platform: max_gap={max_rider_gap}, frame/phase/player/platform={worst_rider_gap:?}"
        );
        assert!(
            (player_position.y - platform_position.y - PLATFORM_HALF_HEIGHT - PLAYER_HALF_HEIGHT)
                .abs()
                < 0.15,
            "player did not remain on the elevator: player={player_position:?}, platform={platform_position:?}, max_gap={max_rider_gap}"
        );
        assert_eq!(
            app.world().get::<ChildOf>(collider).unwrap().parent(),
            platform
        );
        assert_eq!(
            app.world().get::<ChildOf>(visual).unwrap().parent(),
            platform
        );
        assert!(
            app.world()
                .get::<ElevatorPlatformCollider>(collider)
                .is_some()
        );
        assert!(app.world().get::<ChildOf>(collider_root).is_none());
    }

    #[test]
    fn jumping_releases_elevator_rider_sync() {
        let (mut app, _, _, _, player) = elevator_physics_app();
        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(app.world().resource::<ElevatorState>().rider, Some(player));

        app.world_mut().get_mut::<LinearVelocity>(player).unwrap().y = JUMP_SPEED;
        app.world_mut().run_schedule(FixedUpdate);

        assert_eq!(app.world().resource::<ElevatorState>().rider, None);
    }

    #[test]
    fn initializer_builds_vertical_route_for_single_visual_marker() {
        let mut app = App::new();
        let collider_root = app
            .world_mut()
            .spawn((Name::new("ColliderRoot"), GlobalTransform::default()))
            .id();
        let start = Vec3::new(22.0, -8.0, -57.0);
        let visual = app
            .world_mut()
            .spawn((
                Name::new(ELEVATOR_START_VISUAL),
                GlobalTransform::from_translation(start),
            ))
            .id();
        let collider = app
            .world_mut()
            .spawn((
                Name::new(ELEVATOR_PLATFORM_COLLIDER),
                ChildOf(collider_root),
                Collider::cuboid(2.0, 0.2, 2.0),
                GlobalTransform::from_translation(start),
                Visibility::Inherited,
            ))
            .id();
        app.insert_resource(MapColliderScene(collider_root))
            .insert_resource(ElevatorState::default())
            .add_systems(Update, initialize_elevator);

        app.update();

        let state = app.world().resource::<ElevatorState>();
        let platform = state.platform.expect("elevator platform should spawn");
        assert_eq!(state.start, Some(start));
        assert_eq!(state.destination, Some(start + Vec3::Y * HEIGHT_OFFSET));
        assert_eq!(state.phase, Some(ElevatorPhase::Idle));
        assert!(state.init_complete);
        assert!(app.world().get::<ElevatorTransport>(platform).is_some());
        assert_eq!(
            app.world().get::<ChildOf>(visual).unwrap().parent(),
            platform
        );
        assert_eq!(
            app.world().get::<ChildOf>(collider).unwrap().parent(),
            platform
        );
        assert!(app.world().get::<Collider>(collider).is_some());
        assert_eq!(
            app.world().get::<Visibility>(collider),
            Some(&Visibility::Hidden)
        );
    }

    #[test]
    fn initializer_uses_goal_even_when_its_node_precedes_the_elevator() {
        let mut app = App::new();
        let collider_root = app
            .world_mut()
            .spawn((Name::new("ColliderRoot"), GlobalTransform::default()))
            .id();
        let goal_center = Vec3::new(34.0, 12.0, -106.0);
        let goal = app
            .world_mut()
            .spawn((
                Name::new(ELEVATOR_END_VISUAL),
                GlobalTransform::from(
                    Transform::from_translation(goal_center).with_scale(Vec3::new(31.0, 0.7, 31.0)),
                ),
            ))
            .id();
        let start = Vec3::new(22.0, -8.0, -57.0);
        let visual = app
            .world_mut()
            .spawn((
                Name::new(ELEVATOR_START_VISUAL),
                GlobalTransform::from_translation(start),
            ))
            .id();
        let collider = app
            .world_mut()
            .spawn((
                Name::new(ELEVATOR_PLATFORM_COLLIDER),
                ChildOf(collider_root),
                Collider::cuboid(2.0, 0.2, 2.0),
                GlobalTransform::from_translation(start),
                Visibility::Inherited,
            ))
            .id();
        app.insert_resource(MapColliderScene(collider_root))
            .insert_resource(ElevatorState::default())
            .add_systems(Update, initialize_elevator);

        app.update();

        let state = app.world().resource::<ElevatorState>();
        let platform = state.platform.expect("elevator platform should spawn");
        assert_eq!(
            state.destination,
            Some(goal_center + Vec3::Y * (0.7 + PLATFORM_HALF_HEIGHT))
        );
        assert_eq!(
            app.world().get::<ChildOf>(visual).unwrap().parent(),
            platform
        );
        assert_eq!(app.world().get::<ChildOf>(goal), None);
        assert_eq!(
            app.world().get::<ChildOf>(collider).unwrap().parent(),
            platform
        );
        assert!(app.world().get::<Collider>(collider).is_some());
        assert_eq!(
            app.world().get::<Visibility>(collider),
            Some(&Visibility::Hidden)
        );
    }

    #[test]
    fn goal_is_found_even_before_start_visual() {
        let mut world = World::new();
        let start_entity = world.spawn_empty().id();
        let end_entity = world.spawn_empty().id();
        let start_position = Vec3::new(1.0, 2.0, 3.0);
        let end_position = Vec3::new(8.0, 9.0, 10.0);
        let end_global = GlobalTransform::from_translation(end_position);
        let mut start_visual = None;
        let mut end_visual = None;

        record_elevator_visual(
            end_entity,
            "goal",
            end_global,
            false,
            &mut start_visual,
            &mut end_visual,
        );
        record_elevator_visual(
            start_entity,
            "elevator",
            GlobalTransform::from_translation(start_position),
            false,
            &mut start_visual,
            &mut end_visual,
        );

        assert_eq!(start_visual.unwrap().0, start_entity);
        assert_eq!(end_visual, Some(end_global));
    }

    #[test]
    fn goal_destination_places_platform_over_the_cylinder_center() {
        let goal_center = Vec3::new(34.0, 12.0, -106.0);
        let goal_global = GlobalTransform::from(
            Transform::from_translation(goal_center).with_scale(Vec3::new(31.0, 0.7, 31.0)),
        );

        assert_eq!(
            platform_destination_at_goal(&goal_global),
            goal_center + Vec3::Y * (0.7 + PLATFORM_HALF_HEIGHT)
        );
    }

    #[test]
    fn a_single_visual_uses_the_vertical_destination_fallback() {
        let mut world = World::new();
        let entity = world.spawn_empty().id();
        let start_position = Vec3::new(2.0, 3.0, 4.0);
        let mut start_visual = None;
        let mut end_visual = None;

        record_elevator_visual(
            entity,
            "elevator",
            GlobalTransform::from_translation(start_position),
            false,
            &mut start_visual,
            &mut end_visual,
        );

        assert_eq!(start_visual.unwrap().1.translation(), start_position);
        assert_eq!(end_visual, None);
        assert_eq!(
            start_position + Vec3::Y * HEIGHT_OFFSET,
            Vec3::new(2.0, 18.0, 4.0)
        );
    }

    fn test_app(
        phase: ElevatorPhase,
        platform_position: Vec3,
        player_position: Vec3,
        paused: bool,
    ) -> (App, Entity, Entity) {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(PauseMenuState { open: paused });

        let platform = app
            .world_mut()
            .spawn((
                ElevatorTransport,
                Transform::from_translation(platform_position),
                GlobalTransform::from_translation(platform_position),
                Position(platform_position),
                LinearVelocity::ZERO,
            ))
            .id();
        let player = app
            .world_mut()
            .spawn((
                Player,
                GlobalTransform::from_translation(player_position),
                Position(player_position),
                LinearVelocity::ZERO,
            ))
            .id();

        app.insert_resource(ElevatorState {
            start: Some(Vec3::ZERO),
            destination: Some(Vec3::new(0.0, 0.0, 10.0)),
            platform: Some(platform),
            phase: Some(phase),
            high_start: Some(Vec3::Y * HEIGHT_OFFSET),
            high_destination: Some(Vec3::new(0.0, HEIGHT_OFFSET, 10.0)),
            rider: None,
            init_complete: true,
            missing_nodes_logged: false,
            colliders_logged: false,
            moving_log_timer: 0.0,
        })
        .add_systems(Update, elevator_system);

        (app, platform, player)
    }

    fn move_platform(app: &mut App, platform: Entity, position: Vec3) {
        let mut entity = app.world_mut().entity_mut(platform);
        entity.get_mut::<Transform>().unwrap().translation = position;
        entity.insert((
            Position(position),
            GlobalTransform::from_translation(position),
        ));
    }

    #[test]
    fn nearby_player_starts_elevator_ascending() {
        let (mut app, _, _) = test_app(
            ElevatorPhase::Idle,
            Vec3::ZERO,
            Vec3::new(0.0, 2.2, 0.0),
            false,
        );

        app.update();

        assert_eq!(
            app.world().resource::<ElevatorState>().phase,
            Some(ElevatorPhase::Ascending)
        );
    }

    #[test]
    fn elevator_completes_all_route_phases() {
        let (mut app, platform, _) = test_app(
            ElevatorPhase::Ascending,
            Vec3::Y * HEIGHT_OFFSET,
            Vec3::new(20.0, 2.2, 20.0),
            false,
        );

        app.update();
        assert_eq!(
            app.world().resource::<ElevatorState>().phase,
            Some(ElevatorPhase::Moving)
        );

        move_platform(&mut app, platform, Vec3::new(0.0, HEIGHT_OFFSET, 10.0));
        app.update();
        assert_eq!(
            app.world().resource::<ElevatorState>().phase,
            Some(ElevatorPhase::Descending)
        );

        move_platform(&mut app, platform, Vec3::new(0.0, 0.0, 10.0));
        app.update();
        assert_eq!(
            app.world().resource::<ElevatorState>().phase,
            Some(ElevatorPhase::Arrived)
        );
    }

    #[test]
    fn pause_menu_freezes_elevator_state() {
        let (mut app, _, _) = test_app(
            ElevatorPhase::Idle,
            Vec3::ZERO,
            Vec3::new(0.0, 2.2, 0.0),
            true,
        );

        app.update();

        assert_eq!(
            app.world().resource::<ElevatorState>().phase,
            Some(ElevatorPhase::Idle)
        );
    }

    #[test]
    fn reset_clears_route_and_platform() {
        let (mut app, _, _) = test_app(
            ElevatorPhase::Moving,
            Vec3::ZERO,
            Vec3::new(20.0, 2.2, 20.0),
            false,
        );
        app.add_systems(Update, reset_elevator);

        app.update();

        let state = app.world().resource::<ElevatorState>();
        assert!(state.start.is_none());
        assert!(state.destination.is_none());
        assert!(state.platform.is_none());
        assert_eq!(state.phase, None);
        assert!(!state.init_complete);
    }
}
