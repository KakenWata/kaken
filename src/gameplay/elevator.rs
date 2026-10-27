use avian3d::prelude::*;
use bevy::prelude::*;

use super::components::GameplayEntity;
use super::{MapColliderScene, PauseMenuState, Player};

const ELEVATOR_START_VISUAL: &str = "elevator";
const ELEVATOR_END_VISUAL: &str = "elevator";
const ELEVATOR_PLATFORM_COLLIDER: &str = "elevator";

const ELEVATOR_SPEED: f32 = 3.0;
const HEIGHT_OFFSET: f32 = 15.0;
const ACTIVATION_RADIUS: f32 = 5.0;
const ARRIVAL_DISTANCE: f32 = 0.25;
const PLATFORM_HEIGHT_TOLERANCE: f32 = 5.0;
const PLATFORM_HALF_HEIGHT: f32 = 1.0;
const PLATFORM_RADIUS: f32 = 2.0;
const PLAYER_HALF_EXTENT: f32 = 0.3;
const PLAYER_HALF_HEIGHT: f32 = 0.3;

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
    last_platform_position: Option<Vec3>,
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
    end_visual: &mut Option<Vec3>,
) {
    if in_collider_scene {
        return;
    }

    // The first matching visual is the start; a second is the destination.
    if name == ELEVATOR_START_VISUAL && start_visual.is_none() {
        *start_visual = Some((entity, global_transform));
    } else if name == ELEVATOR_END_VISUAL && end_visual.is_none() && start_visual.is_some() {
        *end_visual = Some(global_transform.translation());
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
    let mut end_visual: Option<Vec3> = None;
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
    let destination = end_visual.unwrap_or_else(|| {
        log_missing_nodes_once(
            &mut state,
            "Destination visual node not found; using vertical elevator route",
        );
        start + Vec3::Y * HEIGHT_OFFSET
    });
    let high_start = start + Vec3::Y * HEIGHT_OFFSET;
    let high_destination = if end_visual.is_some() {
        destination + Vec3::Y * HEIGHT_OFFSET
    } else {
        destination
    };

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
            TransformInterpolation,
            Collider::cylinder(2.0, 2.0),
        ))
        .id();

    let visual_local = local_transform_under_platform(start, &visual_global);
    commands
        .entity(visual_entity)
        .insert((ChildOf(platform_entity), visual_local));

    let collider_local = local_transform_under_platform(start, &collider_global);
    commands
        .entity(collider_entity)
        .insert((ChildOf(platform_entity), collider_local));

    state.start = Some(start);
    state.destination = Some(destination);
    state.platform = Some(platform_entity);
    state.high_start = Some(high_start);
    state.high_destination = Some(high_destination);
    state.last_platform_position = Some(start);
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

/// Drives the kinematic platform along the elevator route using physics velocity.
pub fn elevator_system(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut state: ResMut<ElevatorState>,
    mut platforms: Query<
        (
            &mut Transform,
            &mut Position,
            &mut LinearVelocity,
            &GlobalTransform,
        ),
        With<ElevatorTransport>,
    >,
    mut players: Query<
        (&GlobalTransform, &mut LinearVelocity, &mut Position),
        (With<Player>, Without<ElevatorTransport>),
    >,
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

    let (mut transform, mut position, mut linear_velocity, global_transform) = platform;
    let platform_position = global_transform.translation();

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

    let Ok((player_global, mut player_velocity, mut player_position)) = players.single_mut() else {
        return;
    };

    let player_pos = player_global.translation();
    let previous_platform_position = state.last_platform_position.unwrap_or(platform_position);
    let platform_delta = platform_position - previous_platform_position;
    state.last_platform_position = Some(platform_position);

    let player_bottom = player_pos.y - PLAYER_HALF_HEIGHT;
    let platform_top = platform_position.y + PLATFORM_HALF_HEIGHT;
    let platform_radius_with_player = PLATFORM_RADIUS + PLAYER_HALF_EXTENT;
    let horizontal_distance = Vec2::new(
        player_pos.x - platform_position.x,
        player_pos.z - platform_position.z,
    )
    .length();

    // Check if player is standing on the platform
    // Relaxed conditions to ensure player is detected as on platform
    let is_on_platform = player_bottom >= platform_top - 1.0
        && player_bottom <= platform_top + 1.0
        && horizontal_distance <= platform_radius_with_player;

    if is_on_platform {
        // Directly apply platform's position delta to player
        // This is more reliable than velocity-based approach for kinematic platforms
        player_position.0 += platform_delta;

        // Also update player's velocity to match platform (for physics consistency)
        let platform_vel = if linear_velocity.0.length() > 0.0 {
            linear_velocity.0
        } else {
            let dt = time.delta_secs().max(f32::EPSILON);
            platform_delta / dt
        };

        // Log for debugging
        if platform_vel.length() > 0.1 {
            info!(
                "[Elevator] Platform delta: {:?}, Platform vel: {:?}, Player pos: {:?}",
                platform_delta, platform_vel, player_position.0
            );
        }

        // Set player's velocity to match platform
        player_velocity.0 = platform_vel;
    }

    if phase == ElevatorPhase::Idle {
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

    let current = transform.translation;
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
                GlobalTransform::from_translation(start),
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
    }

    #[test]
    fn repeated_visual_names_define_start_then_destination() {
        let mut world = World::new();
        let start_entity = world.spawn_empty().id();
        let end_entity = world.spawn_empty().id();
        let start_position = Vec3::new(1.0, 2.0, 3.0);
        let end_position = Vec3::new(8.0, 9.0, 10.0);
        let mut start_visual = None;
        let mut end_visual = None;

        record_elevator_visual(
            start_entity,
            "elevator",
            GlobalTransform::from_translation(start_position),
            false,
            &mut start_visual,
            &mut end_visual,
        );
        record_elevator_visual(
            end_entity,
            "elevator",
            GlobalTransform::from_translation(end_position),
            false,
            &mut start_visual,
            &mut end_visual,
        );

        assert_eq!(start_visual.unwrap().0, start_entity);
        assert_eq!(end_visual, Some(end_position));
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
            last_platform_position: Some(platform_position),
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
    fn player_on_platform_moves_with_elevator_delta() {
        let (mut app, platform, player) = test_app(
            ElevatorPhase::Moving,
            Vec3::Y * HEIGHT_OFFSET,
            Vec3::new(
                0.0,
                HEIGHT_OFFSET + PLATFORM_HALF_HEIGHT + PLAYER_HALF_HEIGHT,
                0.0,
            ),
            false,
        );
        move_platform(&mut app, platform, Vec3::new(0.0, HEIGHT_OFFSET, 0.5));

        app.update();

        assert_eq!(
            app.world().get::<Position>(player).unwrap().0,
            Vec3::new(
                0.0,
                HEIGHT_OFFSET + PLATFORM_HALF_HEIGHT + PLAYER_HALF_HEIGHT,
                0.5
            )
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
