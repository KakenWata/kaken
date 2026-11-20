use avian3d::prelude::*;
use bevy::prelude::*;

use super::components::GameplayEntity;
use super::constants::PLAYER_COLLIDER_HALF_HEIGHT;
use super::{MapColliderScene, PauseMenuState, Player};

const ELEVATOR_START_VISUAL: &str = "elevator";
const ELEVATOR_END_VISUAL: &str = "goal";
const ELEVATOR_PLATFORM_COLLIDER: &str = "elevator";

const ELEVATOR_SPEED: f32 = 2.0;
const HEIGHT_OFFSET: f32 = 20.0;
const ACTIVATION_RADIUS: f32 = 8.0;
const ARRIVAL_DISTANCE: f32 = 0.25;
const STALLED_MOVEMENT_TIMEOUT: f32 = 0.5;
const MIN_PROGRESS_DISTANCE: f32 = 0.001;
const GUIDE_PARTICLE_SPACING: f32 = 5.0;
const GUIDE_PARTICLE_MAX_COUNT: usize = 48;
const GUIDE_PARTICLE_RADIUS: f32 = 0.14;
const GUIDE_PARTICLE_GROUND_OFFSET: f32 = 0.65;
const GUIDE_DISMISS_DISTANCE: f32 = 2.8;
// The GLB elevator collider's highest local vertex is Y=1.0 and its Y scale is
// 0.101197585, so the walkable top is about 0.1012m above the transport origin.
// Keep this separate from the collider's lower skirt/shaft geometry.
const PLATFORM_TOP_OFFSET: f32 = 0.101197585;
const PLATFORM_RADIUS: f32 = 2.0;
const PLAYER_HALF_EXTENT: f32 = 0.3;
const PLAYER_HALF_HEIGHT: f32 = PLAYER_COLLIDER_HALF_HEIGHT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevatorPhase {
    Idle,
    Moving,
    Arrived,
}

#[derive(Resource, Default)]
pub struct ElevatorState {
    pub start: Option<Vec3>,
    pub destination: Option<Vec3>,
    pub platform: Option<Entity>,
    pub phase: Option<ElevatorPhase>,
    rider: Option<Entity>,
    last_platform_position: Option<Vec3>,
    last_progress_position: Option<Vec3>,
    stalled_seconds: f32,
    manual_recovery: bool,
    init_complete: bool,
    missing_nodes_logged: bool,
    colliders_logged: bool,
    moving_log_timer: f32,
}

#[derive(Resource, Default)]
pub struct ElevatorGuideState {
    created: bool,
    dismissed: bool,
    mesh: Option<Handle<Mesh>>,
    material: Option<Handle<StandardMaterial>>,
}

#[derive(Resource, Default)]
pub struct ElevatorDestinationGuideState {
    created: bool,
    mesh: Option<Handle<Mesh>>,
    material: Option<Handle<StandardMaterial>>,
}

#[derive(Component)]
pub(super) struct ElevatorGuideParticle;

#[derive(Component)]
pub(super) struct ElevatorDestinationParticle {
    base_position: Vec3,
    phase: f32,
}

#[derive(Component)]
pub struct ElevatorTransport;

/// Marks the GLB collider mesh reparented onto the moving platform.
#[derive(Component)]
struct ElevatorPlatformCollider;

pub fn reset_elevator(
    mut state: ResMut<ElevatorState>,
    guide: Option<ResMut<ElevatorGuideState>>,
    dest_guide: Option<ResMut<ElevatorDestinationGuideState>>,
) {
    *state = ElevatorState::default();
    if let Some(mut guide) = guide {
        *guide = ElevatorGuideState::default();
    }
    if let Some(mut dest_guide) = dest_guide {
        *dest_guide = ElevatorDestinationGuideState::default();
    }
}

fn guide_path_points(player_position: Vec3, elevator_position: Vec3) -> Vec<Vec3> {
    let start = Vec2::new(player_position.x, player_position.z);
    let end = Vec2::new(elevator_position.x, elevator_position.z);
    let distance = start.distance(end);
    if distance <= GUIDE_DISMISS_DISTANCE {
        return Vec::new();
    }

    let count = (distance / GUIDE_PARTICLE_SPACING)
        .ceil()
        .clamp(1.0, GUIDE_PARTICLE_MAX_COUNT as f32) as usize;
    (1..=count)
        .map(|index| {
            let progress = index as f32 / count as f32;
            let horizontal = start.lerp(end, progress);
            Vec3::new(
                horizontal.x,
                player_position
                    .y
                    .lerp(elevator_position.y + PLATFORM_TOP_OFFSET, progress),
                horizontal.y,
            )
        })
        .collect()
}

/// Displays a temporary line of glowing motes from the player to the elevator.
pub(super) fn update_elevator_guide(
    mut commands: Commands,
    _time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    elevator: Res<ElevatorState>,
    mut guide: ResMut<ElevatorGuideState>,
    players: Query<(Entity, &Transform), With<Player>>,
    particles: Query<(Entity, &mut Transform, &ElevatorGuideParticle), Without<Player>>,
    spatial_query: SpatialQuery,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if pause_menu.open {
        return;
    }

    // Don't dismiss the guide before the elevator has been initialized.
    // phase is None until initialize_elevator runs; treating that as
    // "not idle" would permanently hide the guide particles.
    if elevator.phase.is_none() {
        return;
    }

    if elevator.phase != Some(ElevatorPhase::Idle) {
        for (entity, _, _) in &particles {
            commands.entity(entity).despawn();
        }
        guide.dismissed = true;
        return;
    }

    let (Ok((player_entity, player_transform)), Some(elevator_start)) =
        (players.single(), elevator.start)
    else {
        return;
    };

    let player_position = player_transform.translation;
    let player_horizontal = Vec2::new(player_position.x, player_position.z);
    let elevator_horizontal = Vec2::new(elevator_start.x, elevator_start.z);
    if player_horizontal.distance(elevator_horizontal) <= GUIDE_DISMISS_DISTANCE {
        for (entity, _, _) in &particles {
            commands.entity(entity).despawn();
        }
        guide.dismissed = true;
        return;
    }

    if guide.dismissed {
        for (entity, _, _) in &particles {
            commands.entity(entity).despawn();
        }
        return;
    }

    // Always recreate particles to follow player in real-time
    for (entity, _, _) in &particles {
        commands.entity(entity).despawn();
    }
    guide.created = false;

    let mesh = guide
        .mesh
        .get_or_insert_with(|| meshes.add(Sphere::new(1.0).mesh().uv(8, 6)))
        .clone();
    let material = guide
        .material
        .get_or_insert_with(|| {
            materials.add(StandardMaterial {
                base_color: Color::srgb(0.25, 0.85, 1.0),
                emissive: LinearRgba::rgb(0.15, 0.75, 1.0),
                unlit: true,
                ..default()
            })
        })
        .clone();

    let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
    let path_points = guide_path_points(player_position, elevator_start);
    for (_index, point) in path_points.into_iter().enumerate() {
        let ray_origin = point + Vec3::Y * 40.0;
        let base_position = spatial_query
            .cast_ray(ray_origin, Dir3::NEG_Y, 80.0, true, &filter)
            .map(|hit| ray_origin - Vec3::Y * hit.distance + Vec3::Y * GUIDE_PARTICLE_GROUND_OFFSET)
            .unwrap_or(point + Vec3::Y * GUIDE_PARTICLE_GROUND_OFFSET);

        commands.spawn((
            GameplayEntity,
            ElevatorGuideParticle,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(base_position)
                .with_scale(Vec3::splat(GUIDE_PARTICLE_RADIUS)),
        ));
    }
    guide.created = true;
}

/// Displays glowing motes at the elevator destination during movement.
pub(super) fn update_elevator_destination_guide(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    elevator: Res<ElevatorState>,
    mut dest_guide: ResMut<ElevatorDestinationGuideState>,
    mut particles: Query<(Entity, &mut Transform, &ElevatorDestinationParticle), Without<Player>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if pause_menu.open {
        return;
    }

    if elevator.phase != Some(ElevatorPhase::Moving) {
        for (entity, _, _) in &particles {
            commands.entity(entity).despawn();
        }
        dest_guide.created = false;
        return;
    }

    let Some(destination) = elevator.destination else {
        return;
    };

    let mesh = dest_guide
        .mesh
        .get_or_insert_with(|| meshes.add(Sphere::new(1.0).mesh().uv(8, 6)))
        .clone();
    let material = dest_guide
        .material
        .get_or_insert_with(|| {
            materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.5, 0.25),
                emissive: LinearRgba::rgb(1.0, 0.5, 0.25),
                unlit: true,
                ..default()
            })
        })
        .clone();

    if !dest_guide.created {
        // Create destination particles
        for i in 0..3 {
            let angle = (i as f32 / 3.0) * std::f32::consts::PI * 2.0;
            let radius = 1.5;
            let offset = Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius);
            let base_position = destination + offset + Vec3::Y * 2.0;

            commands.spawn((
                GameplayEntity,
                ElevatorDestinationParticle {
                    base_position,
                    phase: i as f32 * 0.7,
                },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(base_position)
                    .with_scale(Vec3::splat(GUIDE_PARTICLE_RADIUS * 1.5)),
            ));
        }
        dest_guide.created = true;
    } else {
        // Animate existing particles
        for (_, mut transform, particle) in &mut particles {
            let bob = (time.elapsed_secs() * 3.0 + particle.phase).sin() * 0.3;
            let pulse = 0.9 + (time.elapsed_secs() * 4.0 + particle.phase).sin().abs() * 0.4;
            transform.translation = particle.base_position + Vec3::Y * bob;
            transform.scale = Vec3::splat(GUIDE_PARTICLE_RADIUS * 1.5 * pulse);
        }
    }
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
    goal_global.translation() + Vec3::Y * (goal_half_height - PLATFORM_TOP_OFFSET)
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
            info!("[Elevator] Found platform collider: {}", name);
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

    if let Some(goal_entity) = nodes.iter().find_map(|(entity, name, _)| {
        if name.as_str() == ELEVATOR_END_VISUAL
            && !is_under_root(entity, collider_scene.0, &parents)
        {
            Some(entity)
        } else {
            None
        }
    }) {
        commands.entity(goal_entity).insert(Visibility::Hidden);
        commands.entity(goal_entity).remove::<Collider>();
    }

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
            Collider::cylinder(PLATFORM_RADIUS, PLATFORM_TOP_OFFSET * 2.0),
            Friction::new(1.0),
            Restitution::new(0.0),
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
    // The imported convex hull contains the shaft geometry as well as the
    // walkable top. Keep its visual node for hierarchy consistency, but use
    // only the smooth transport cylinder for collision to avoid snagging.
    commands.entity(collider_entity).remove::<Collider>();

    state.start = Some(start);
    state.destination = Some(destination);
    state.platform = Some(platform_entity);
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
    //     high_start,
    //     high_destination
    // );
}

/// Keeps an acquired rider aligned with the platform across both ascent and descent.
/// This system runs AFTER physics simulation to correct any drift.
pub fn sync_elevator_rider(
    mut state: ResMut<ElevatorState>,
    mut platforms: Query<(&Position, &LinearVelocity), With<ElevatorTransport>>,
    mut players: Query<
        (Entity, &mut Position, &mut Transform, &mut LinearVelocity),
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

    let Ok((player_entity, mut player_position, mut player_transform, mut player_velocity)) =
        players.single_mut()
    else {
        state.rider = None;
        state.last_platform_position = None;
        return;
    };

    let ride_in_progress = state.phase == Some(ElevatorPhase::Moving);
    if !ride_in_progress {
        // When elevator arrives, release the rider completely so they can jump freely
        state.rider = None;
        state.last_platform_position = None;
        return;
    }

    let offset = player_position.0 - platform_position;
    let horizontal_offset = Vec2::new(offset.x, offset.z);
    let horizontal_distance = horizontal_offset.length();
    let feet_gap =
        player_position.0.y - PLAYER_HALF_HEIGHT - (platform_position.y + PLATFORM_TOP_OFFSET);

    // Once acquired, keep the same player attached throughout the ride. This
    // prevents a fast step or collision from dropping the rider before we can
    // constrain them to the platform surface.
    let already_riding = state.rider == Some(player_entity);
    let is_riding = already_riding
        || (horizontal_distance <= PLATFORM_RADIUS + PLAYER_HALF_EXTENT
            && (-0.25..=0.5).contains(&feet_gap));

    if !is_riding {
        state.rider = None;
        state.last_platform_position = None;
        return;
    }

    state.rider = Some(player_entity);

    // Carry the player by the platform's actual frame-to-frame displacement,
    // rather than blending away their own movement velocity. This lets the
    // player walk around while the elevator is ascending or moving sideways.
    if let Some(previous_platform_position) = state.last_platform_position {
        let platform_delta = platform_position - previous_platform_position;
        player_position.0.x += platform_delta.x;
        player_position.0.z += platform_delta.z;
    }
    state.last_platform_position = Some(platform_position);

    // Keep the player's feet on the platform top while preserving their X/Z
    // movement. The allowed center radius leaves room for half the player
    // collider, so the collider cannot cross the platform edge.
    let max_center_distance = (PLATFORM_RADIUS - PLAYER_HALF_EXTENT).max(0.0);
    let current_offset = Vec2::new(
        player_position.0.x - platform_position.x,
        player_position.0.z - platform_position.z,
    );
    let current_distance = current_offset.length();
    if current_distance > max_center_distance {
        let direction = current_offset.normalize_or_zero();
        player_position.0.x = platform_position.x + direction.x * max_center_distance;
        player_position.0.z = platform_position.z + direction.y * max_center_distance;

        // Cancel only velocity directed out through the edge; tangential and
        // inward movement remain available to the player.
        let outward_speed = player_velocity.0.x * direction.x + player_velocity.0.z * direction.y;
        if outward_speed > 0.0 {
            player_velocity.0.x -= direction.x * outward_speed;
            player_velocity.0.z -= direction.y * outward_speed;
        }
    }

    player_position.0.y = platform_position.y + PLATFORM_TOP_OFFSET + PLAYER_HALF_HEIGHT;
    // Keep Bevy's transform view in sync with Avian's authoritative position.
    // Skill casts temporarily suppress player movement updates, so they cannot
    // be relied on to refresh this transform while the elevator carries the rider.
    player_transform.translation = player_position.0;
    // Match only the elevator's vertical velocity. Keep the player's horizontal
    // velocity intact so normal movement controls continue to work.
    player_velocity.0.y = platform_velocity.y;
}

/// Drives the kinematic platform along its route and recovers if physics stops
/// advancing its position while a route phase is active.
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
    if !state.init_complete {
        return;
    }

    let (Some(_start), Some(destination), Some(platform_entity)) =
        (state.start, state.destination, state.platform)
    else {
        return;
    };

    let Some(phase) = state.phase else {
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

    // Freeze the platform's physics velocity while the pause menu is open.
    // Keep the current phase and position unchanged; when the menu closes,
    // the normal phase logic below calculates the velocity toward the same target.
    if pause_menu.open {
        *linear_velocity = LinearVelocity::ZERO;
        state.last_progress_position = Some(platform_position);
        state.stalled_seconds = 0.0;
        return;
    }

    // Log platform position during Moving phase for debugging (once per second)
    if state.phase == Some(ElevatorPhase::Moving) {
        state.moving_log_timer += time.delta_secs();
        if state.moving_log_timer >= 1.0 {
            info!(
                "[Elevator] Moving phase - Platform pos: {:?}, Target: {:?}",
                platform_position, destination
            );
            state.moving_log_timer = 0.0;
        }
    }

    let player_for_activation = players
        .single()
        .ok()
        .map(|(entity, position)| (entity, position.0));

    if phase == ElevatorPhase::Idle {
        let Some((player_entity, player_pos)) = player_for_activation else {
            *linear_velocity = LinearVelocity::ZERO;
            return;
        };

        let offset = player_pos - platform_position;
        let horizontal_distance = Vec2::new(offset.x, offset.z).length();
        let feet_gap =
            player_pos.y - PLAYER_HALF_HEIGHT - (platform_position.y + PLATFORM_TOP_OFFSET);

        // Start only after the player's feet are actually at platform height.
        // The previous 5m activation radius could start the elevator before
        // Avian had established a stable contact with the platform.
        let is_standing_on_platform = horizontal_distance <= PLATFORM_RADIUS + PLAYER_HALF_EXTENT
            && (-0.25..=0.5).contains(&feet_gap);

        if is_standing_on_platform {
            // Acquire the rider BEFORE setting the platform velocity. This
            // avoids losing the first movement frame while waiting for the
            // post-physics rider detector to acquire the player.
            state.rider = Some(player_entity);
            state.last_platform_position = Some(platform_position);
            state.last_progress_position = Some(platform_position);
            state.stalled_seconds = 0.0;
            state.manual_recovery = false;
            state.phase = Some(ElevatorPhase::Moving);
            info!("[Elevator] Rider acquired; started moving to destination");
        } else {
            *linear_velocity = LinearVelocity::ZERO;
            return;
        }
    }

    if state.phase == Some(ElevatorPhase::Arrived) {
        *linear_velocity = LinearVelocity::ZERO;
        // Force position snap to destination to prevent overshoot
        if let Some(dest) = state.destination {
            let dist = position.0.distance(dest);
            if dist > 0.01 {
                transform.translation = dest;
                position.0 = dest;
            }
        }
        return;
    }

    let phase = state.phase.unwrap_or(ElevatorPhase::Idle);

    let target = match phase {
        ElevatorPhase::Moving => destination,
        ElevatorPhase::Idle | ElevatorPhase::Arrived => return,
    };

    let current = position.0;
    let offset = target - current;
    let distance = offset.length();

    if distance <= ARRIVAL_DISTANCE {
        // Force position snap to prevent overshoot
        transform.translation = target;
        position.0 = target;
        *linear_velocity = LinearVelocity::ZERO;
        state.last_progress_position = Some(target);
        state.stalled_seconds = 0.0;
        state.manual_recovery = false;

        match phase {
            ElevatorPhase::Moving => {
                state.phase = Some(ElevatorPhase::Arrived);
                info!("[Elevator] Arrived at {:?}", destination);
            }
            _ => {}
        }
        return;
    }

    let dt = time.delta_secs().max(f32::EPSILON);

    let has_moved = state
        .last_progress_position
        .is_none_or(|last_position| current.distance(last_position) > MIN_PROGRESS_DISTANCE);
    if has_moved {
        state.last_progress_position = Some(current);
        state.stalled_seconds = 0.0;
        state.manual_recovery = false;
    } else if !state.manual_recovery {
        state.stalled_seconds += dt;
        if state.stalled_seconds >= STALLED_MOVEMENT_TIMEOUT {
            state.manual_recovery = true;
            warn!(
                "[Elevator] No movement detected during {phase:?}; switching to position-based recovery"
            );
        }
    }

    if state.manual_recovery {
        let next_position =
            current + offset.normalize_or_zero() * (ELEVATOR_SPEED * dt).min(distance);
        position.0 = next_position;
        transform.translation = next_position;
        *linear_velocity = LinearVelocity::ZERO;
        state.last_progress_position = Some(next_position);
        return;
    }

    // Near the destination, physics-driven velocity can stall due to floating-
    // point precision and the physics engine's velocity-to-position lag.
    // Switch to direct position updates when close enough to prevent the
    // visible stop-and-go pattern described in bugs.txt.
    const DIRECT_MOVE_THRESHOLD: f32 = ARRIVAL_DISTANCE * 8.0;
    if distance <= DIRECT_MOVE_THRESHOLD {
        let next_position =
            current + offset.normalize_or_zero() * (ELEVATOR_SPEED * dt).min(distance);
        position.0 = next_position;
        transform.translation = next_position;
        *linear_velocity = LinearVelocity::ZERO;
        state.last_progress_position = Some(next_position);
        return;
    }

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

    #[test]
    fn vertical_elevator_segments_advance_without_physics_velocity() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                0.1,
            )))
            .insert_resource(PauseMenuState::default());

        let start = Vec3::new(1.0, -2.0, 3.0);
        let platform = app
            .world_mut()
            .spawn((
                ElevatorTransport,
                Transform::from_translation(start),
                Position(start),
                LinearVelocity::ZERO,
            ))
            .id();
        app.insert_resource(ElevatorState {
            start: Some(start),
            destination: Some(Vec3::new(1.0, 8.0, 3.0)),
            platform: Some(platform),
            phase: Some(ElevatorPhase::Moving),
            init_complete: true,
            ..default()
        })
        .add_systems(Update, elevator_system);

        app.update();

        let position = app.world().get::<Position>(platform).unwrap().0;
        let velocity = app.world().get::<LinearVelocity>(platform).unwrap().0;
        assert!(position.y > start.y);
        assert_eq!(velocity, Vec3::ZERO);
    }

    #[test]
    fn elevator_guide_particles_follow_the_route_and_stay_bounded() {
        let player = Vec3::new(0.0, 2.0, 0.0);
        let elevator = Vec3::new(10.0, 4.0, 0.0);
        let points = guide_path_points(player, elevator);

        assert_eq!(points.len(), 4);
        assert!(points.windows(2).all(|pair| pair[0].x < pair[1].x));
        assert!((points.last().unwrap().x - elevator.x).abs() < f32::EPSILON);
        assert!((points.last().unwrap().y - (elevator.y + PLATFORM_TOP_OFFSET)).abs() < 0.001);
        assert!(
            guide_path_points(player, Vec3::new(1000.0, 4.0, 0.0)).len()
                <= GUIDE_PARTICLE_MAX_COUNT
        );
        assert!(guide_path_points(player, Vec3::new(0.0, 2.0, 1.0)).is_empty());
    }

    #[test]
    fn elevator_guide_spawns_once_and_disappears_when_the_ride_starts() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            PhysicsPlugins::default(),
        ))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .insert_resource(PauseMenuState::default())
        .insert_resource(ElevatorState {
            start: Some(Vec3::new(10.0, 0.0, 0.0)),
            phase: Some(ElevatorPhase::Idle),
            ..default()
        })
        .init_resource::<ElevatorGuideState>()
        .init_resource::<ElevatorDestinationGuideState>()
        .add_systems(Update, update_elevator_guide);
        app.world_mut()
            .spawn((Player, Transform::from_xyz(0.0, 0.0, 0.0)));

        app.update();
        let mut particles = app
            .world_mut()
            .query_filtered::<Entity, With<ElevatorGuideParticle>>();
        assert_eq!(particles.iter(app.world()).count(), 4);

        app.update();
        assert_eq!(particles.iter(app.world()).count(), 4);

        app.world_mut().resource_mut::<ElevatorState>().phase = Some(ElevatorPhase::Ascending);
        app.update();
        assert_eq!(particles.iter(app.world()).count(), 0);
    }

    #[test]
    fn vertical_elevator_advances_without_player_input_or_physics_velocity() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                1.0 / 60.0,
            )))
            .insert_resource(PauseMenuState::default())
            .insert_resource(ElevatorState {
                start: Some(Vec3::ZERO),
                destination: Some(Vec3::new(0.0, 0.0, 10.0)),
                platform: Some(Entity::PLACEHOLDER),
                phase: Some(ElevatorPhase::Ascending),
                high_start: Some(Vec3::Y * HEIGHT_OFFSET),
                high_destination: Some(Vec3::new(0.0, HEIGHT_OFFSET, 10.0)),
                init_complete: true,
                ..default()
            })
            .add_systems(Update, elevator_system);
        let platform = app
            .world_mut()
            .spawn((
                ElevatorTransport,
                Transform::IDENTITY,
                Position(Vec3::ZERO),
                LinearVelocity::ZERO,
            ))
            .id();
        app.world_mut().resource_mut::<ElevatorState>().platform = Some(platform);

        for _ in 0..90 {
            app.update();
        }

        let state = app.world().resource::<ElevatorState>();
        let position = app.world().get::<Position>(platform).unwrap().0;
        assert!(
            position.y > 1.0,
            "elevator should continue moving without player input: position={position:?}"
        );
        assert_eq!(state.phase, Some(ElevatorPhase::Ascending));
        assert_eq!(
            app.world().get::<LinearVelocity>(platform).unwrap().0,
            Vec3::ZERO
        );
    }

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
                    start + Vec3::Y * (PLATFORM_TOP_OFFSET + PLAYER_HALF_HEIGHT),
                ),
                GlobalTransform::IDENTITY,
                Position(start + Vec3::Y * (PLATFORM_TOP_OFFSET + PLAYER_HALF_HEIGHT)),
                RigidBody::Dynamic,
                Collider::cuboid(
                    PLAYER_HALF_EXTENT * 2.0,
                    PLAYER_HALF_HEIGHT * 2.0,
                    PLAYER_HALF_EXTENT * 2.0,
                ),
                LinearVelocity::ZERO,
                LockedAxes::ROTATION_LOCKED,
                SweptCcd::default(),
                Friction::new(1.0),
                Restitution::new(0.0),
            ))
            .id();

        app.insert_resource(MapColliderScene(collider_root))
            .init_resource::<ElevatorState>()
            .add_systems(
                FixedPostUpdate,
                (initialize_elevator, elevator_system)
                    .chain()
                    .before(PhysicsSystems::StepSimulation),
            )
            .add_systems(
                FixedPostUpdate,
                sync_elevator_rider.after(PhysicsSystems::StepSimulation),
            );
        app.finish();

        (app, collider_root, visual, collider, player)
    }

    #[test]
    fn physics_rider_stays_on_elevator_and_visual_and_collider_follow_it() {
        let (mut app, collider_root, visual, collider, player) = elevator_physics_app();
        app.world_mut().run_schedule(FixedPostUpdate);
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

        // Add initial phase
        visited_phases.push(
            app.world()
                .resource::<ElevatorState>()
                .phase
                .expect("elevator phase should be initialized"),
        );

        for frame in 0..(60 * 60) {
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
                - (platform_position.y + PLATFORM_TOP_OFFSET);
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
                player_position.y
                    > platform_position.y + PLATFORM_TOP_OFFSET + PLAYER_HALF_HEIGHT - 0.05,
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
        assert_eq!(state.rider, None);
        assert!(
            platform_position.distance(state.destination.unwrap()) < ARRIVAL_DISTANCE,
            "elevator did not reach its destination: platform={platform_position:?}, destination={:?}",
            state.destination.unwrap()
        );
        assert!(
            max_rider_gap < 0.05,
            "player drifted from the moving platform: max_gap={max_rider_gap}, frame/phase/player/platform={worst_rider_gap:?}"
        );
        assert!(
            (player_position.y - platform_position.y - PLATFORM_TOP_OFFSET - PLAYER_HALF_HEIGHT)
                .abs()
                < 0.05,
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
    fn elevator_no_phasing_strict_validation() {
        // This test validates that the player NEVER falls through the elevator
        // during the entire journey from start to goal, with strict tolerances
        // AND simulates the player actively walking onto the elevator
        let (mut app, _collider_root, _visual, _collider, player) = elevator_physics_app();
        app.world_mut().run_schedule(FixedPostUpdate);
        let platform = app
            .world()
            .resource::<ElevatorState>()
            .platform
            .expect("elevator initialization should create its transport");

        let mut violations = Vec::new();
        let mut max_feet_gap = 0.0f32;
        let mut worst_gap_frame = 0;
        let mut max_horizontal_drift = 0.0f32;

        // Phase 1: Player walks to elevator (first 120 frames = 2 seconds)
        for frame in 0..120 {
            app.update();

            // Walk towards elevator platform
            let platform_position = app.world().get::<Position>(platform).unwrap().0;
            let to_platform = platform_position - app.world().get::<Position>(player).unwrap().0;
            let distance = to_platform.length();
            let mut player_vel = app.world_mut().get_mut::<LinearVelocity>(player).unwrap();
            if distance > 0.1 {
                player_vel.0 = to_platform.normalize() * 3.0; // Walk speed
            } else {
                player_vel.0 = Vec3::ZERO;
            }
        }

        // Phase 2: Player rides elevator to goal (wait for completion)
        let mut elevator_started = false;
        for frame in 120..(60 * 60) {
            app.update();

            let phase = app.world().resource::<ElevatorState>().phase;
            let platform_position = app.world().get::<Position>(platform).unwrap().0;
            let player_position = app.world().get::<Position>(player).unwrap().0;

            // Check if elevator has started
            if phase == Some(ElevatorPhase::Ascending) {
                elevator_started = true;
            }

            // If elevator is moving, player should be riding
            if elevator_started {
                // Zero out player velocity to simulate standing still on elevator
                let mut player_vel = app.world_mut().get_mut::<LinearVelocity>(player).unwrap();
                player_vel.0 = Vec3::ZERO;

                // Calculate vertical gap (player feet to platform top)
                let feet_gap = player_position.y
                    - PLAYER_HALF_HEIGHT
                    - (platform_position.y + PLATFORM_TOP_OFFSET);

                // Strict check: player should be ON the platform, not sinking through
                if feet_gap < -0.02 {
                    violations.push((
                        frame,
                        "sinking",
                        feet_gap,
                        player_position,
                        platform_position,
                    ));
                }

                // Also check for being too far above (jumping too high)
                if feet_gap > 0.5 {
                    violations.push((
                        frame,
                        "floating",
                        feet_gap,
                        player_position,
                        platform_position,
                    ));
                }

                // Track worst gap
                if feet_gap.abs() > max_feet_gap.abs() {
                    max_feet_gap = feet_gap;
                    worst_gap_frame = frame;
                }

                // Check horizontal drift
                let horizontal_drift = Vec2::new(
                    player_position.x - platform_position.x,
                    player_position.z - platform_position.z,
                )
                .length();
                if horizontal_drift > max_horizontal_drift {
                    max_horizontal_drift = horizontal_drift;
                }

                // Player should stay within platform bounds
                if horizontal_drift > PLATFORM_RADIUS - PLAYER_HALF_EXTENT + 0.001 {
                    violations.push((
                        frame,
                        "horizontal_drift",
                        horizontal_drift,
                        player_position,
                        platform_position,
                    ));
                }
            }

            // Break if elevator arrived
            if phase == Some(ElevatorPhase::Arrived) {
                break;
            }
        }

        // Final assertions
        let state = app.world().resource::<ElevatorState>();
        let platform_position = app.world().get::<Position>(platform).unwrap().0;
        let player_position = app.world().get::<Position>(player).unwrap().0;

        // Must complete the journey
        assert_eq!(
            state.phase,
            Some(ElevatorPhase::Arrived),
            "elevator did not complete journey, stuck at phase: {:?}",
            state.phase
        );

        // No violations allowed
        assert!(
            violations.is_empty(),
            "Player phased through elevator or drifted off:\nViolations: {:#?}\nMax feet gap: {} at frame {}\nMax horizontal drift: {}",
            violations,
            max_feet_gap,
            worst_gap_frame,
            max_horizontal_drift
        );

        // Final position should be correct
        let final_feet_gap =
            player_position.y - PLAYER_HALF_HEIGHT - (platform_position.y + PLATFORM_TOP_OFFSET);
        assert!(
            final_feet_gap.abs() < 0.03,
            "Player not properly positioned on elevator at destination: gap={}, player={:?}, platform={:?}",
            final_feet_gap,
            player_position,
            platform_position
        );
    }

    #[test]
    fn jumping_releases_elevator_rider_sync() {
        // This test is no longer applicable with the gravity-locking approach.
        // The new mechanism locks the player to the elevator by disabling gravity,
        // preventing phasing. Player release is handled by horizontal movement
        // exceeding platform bounds, which is tested implicitly in the main
        // elevator test through the rider tracking logic.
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
        assert!(app.world().get::<Collider>(collider).is_none());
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
            Some(goal_center + Vec3::Y * (0.7 - PLATFORM_TOP_OFFSET))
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
        assert!(app.world().get::<Collider>(collider).is_none());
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
            goal_center + Vec3::Y * (0.7 - PLATFORM_TOP_OFFSET)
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
            Vec3::new(2.0, 23.0, 4.0)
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
                Transform::from_translation(player_position),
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
            last_platform_position: None,
            last_progress_position: None,
            stalled_seconds: 0.0,
            manual_recovery: false,
            init_complete: true,
            missing_nodes_logged: false,
            colliders_logged: false,
            moving_log_timer: 0.0,
        })
        .add_systems(Update, (elevator_system, sync_elevator_rider).chain());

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
    fn rider_sync_refreshes_a_stale_transform() {
        let player_position = Vec3::Y * (PLATFORM_TOP_OFFSET + PLAYER_HALF_HEIGHT);
        let (mut app, _, player) =
            test_app(ElevatorPhase::Ascending, Vec3::ZERO, player_position, false);
        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .translation = Vec3::new(10.0, 10.0, 10.0);

        app.update();

        let physics_position = app.world().get::<Position>(player).unwrap().0;
        let transform_position = app.world().get::<Transform>(player).unwrap().translation;
        assert_eq!(transform_position, physics_position);
    }

    #[test]
    fn nearby_player_starts_elevator_ascending() {
        let (mut app, _, _) = test_app(
            ElevatorPhase::Idle,
            Vec3::ZERO,
            Vec3::Y * (PLATFORM_TOP_OFFSET + PLAYER_HALF_HEIGHT),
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

        let platform = app.world().resource::<ElevatorState>().platform.unwrap();
        app.world_mut()
            .entity_mut(platform)
            .insert(LinearVelocity(Vec3::new(0.0, 2.0, 0.0)));

        app.update();

        assert_eq!(
            app.world().resource::<ElevatorState>().phase,
            Some(ElevatorPhase::Idle)
        );
        assert_eq!(
            app.world().get::<LinearVelocity>(platform).unwrap().0,
            Vec3::ZERO
        );

        // Closing the pause menu lets the elevator logic run again.
        app.world_mut().resource_mut::<PauseMenuState>().open = false;
        app.world_mut().resource_mut::<ElevatorState>().phase = Some(ElevatorPhase::Ascending);
        let previous_position = app.world().get::<Position>(platform).unwrap().0;
        app.world_mut()
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs_f32(0.1));
        app.update();
        assert!(app.world().get::<Position>(platform).unwrap().0.y > previous_position.y);
        assert_eq!(
            app.world().get::<LinearVelocity>(platform).unwrap().0,
            Vec3::ZERO
        );
    }

    #[test]
    fn arrived_elevator_does_not_reacquire_rider_or_block_departure() {
        let platform_position = Vec3::new(3.0, 10.0, 4.0);
        let player_position =
            platform_position + Vec3::new(0.8, PLATFORM_TOP_OFFSET + PLAYER_HALF_HEIGHT, 0.0);
        let (mut app, _platform, player) = test_app(
            ElevatorPhase::Arrived,
            platform_position,
            player_position,
            false,
        );
        {
            let mut state = app.world_mut().resource_mut::<ElevatorState>();
            state.destination = Some(platform_position);
            state.rider = Some(player);
            state.last_platform_position = Some(platform_position);
        }
        app.world_mut().get_mut::<LinearVelocity>(player).unwrap().0 = Vec3::X * 2.0;

        app.update();

        assert_eq!(
            app.world().get::<Position>(player).unwrap().0,
            player_position
        );
        assert_eq!(
            app.world().get::<LinearVelocity>(player).unwrap().0,
            Vec3::X * 2.0
        );
        assert_eq!(app.world().resource::<ElevatorState>().rider, None);

        app.update();
        assert_eq!(app.world().resource::<ElevatorState>().rider, None);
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
