use avian3d::prelude::*;
use bevy::prelude::*;

use crate::gameplay::{PauseMenuState, Player};

use super::state::*;

/// Keeps an acquired rider aligned with the platform across both ascent and descent.
/// This system runs AFTER physics simulation to correct any drift.
pub(crate) fn sync_elevator_rider(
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

/// Drives the kinematic platform along its route by direct position
/// integration, so movement cannot stall on physics velocity lag.
pub(crate) fn elevator_system(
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
    let dt = time.delta_secs().max(f32::EPSILON);
    // Cap a single frame's travel so a large delta-time spike cannot
    // teleport the platform into the rider.
    let step = (ELEVATOR_SPEED * dt).min(ARRIVAL_DISTANCE);

    // Arrive only when the remaining distance fits inside a single movement
    // step. Snapping from up to ARRIVAL_DISTANCE away teleported the platform
    // into the rider and left the player penetrating the floor on arrival.
    if distance <= step {
        transform.translation = target;
        position.0 = target;
        *linear_velocity = LinearVelocity::ZERO;
        state.phase = Some(ElevatorPhase::Arrived);
        info!("[Elevator] Arrived at {:?}", destination);
        return;
    }

    // Drive the platform by direct position integration for the whole route.
    // Relying on LinearVelocity let physics stall near the destination: the
    // engine's velocity-to-position lag could freeze the platform for a few
    // frames (visible as a sudden stop that only player movement seemed to
    // resume). Writing Position/Transform directly is deterministic and is
    // the same mechanism the old stall-recovery path used.
    let next_position = current + offset.normalize_or_zero() * step.min(distance);
    position.0 = next_position;
    transform.translation = next_position;
    *linear_velocity = LinearVelocity::ZERO;
}

