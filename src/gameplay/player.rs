use avian3d::prelude::*;
use bevy::animation::RepeatAnimation;
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy_kira_audio::prelude::*;
use std::collections::HashMap;
use std::time::Duration;

pub mod attack;
pub mod skill;
pub mod weapon;

use crate::gameplay::character::Character;
use crate::gameplay::combat::CombatState;
use crate::gameplay::sound::{
    SoundAssets, SoundSettings, play_footstep_ground, play_footstep_stone,
};
use crate::menu::settings::GameSettings;

use super::*;

pub mod animation_test;
pub(super) mod walking_bob_test;

const PLAYER_MOVEMENT_ACCELERATION: f32 = 18.0;
const PLAYER_DODGE_SPEED_MULTIPLIER: f32 = 1.5;
const PLAYER_GROUND_STICK_RAY_START: f32 = 0.1;
const PLAYER_GROUND_STICK_MAX_GAP: f32 = 0.3;
const PLAYER_GROUND_STICK_MAX_PENETRATION: f32 = 0.02;
const PLAYER_GROUND_STICK_MAX_VERTICAL_SPEED: f32 = 1.5;
const PLAYER_GROUND_STICK_MIN_NORMAL_Y: f32 = 0.995;
const PLAYER_GROUND_STICK_TARGET_CLEARANCE: f32 = 0.0;
const PLAYER_GROUND_HEIGHT_CORRECTION_DEADZONE: f32 = 0.01;
const PLAYER_STEP_UP_MAX_HEIGHT: f32 = 3.0;
const PLAYER_STEP_UP_MIN_HEIGHT: f32 = 0.01;
const PLAYER_STEP_PROBE_HEIGHT: f32 = 0.08;
const PLAYER_STEP_PROBE_FORWARD: f32 = 0.40;
const PLAYER_STEP_MAX_GROUND_ANGLE_Y: f32 = 0.9;
const PLAYER_STEP_UP_MAX_ASCENDING_SPEED: f32 = 0.8;

// Height above feet for the forward wall-detection ray (chest height).
const PLAYER_STEP_WALL_PROBE_HEIGHT: f32 = 14.0; // 1.4
// How far the forward wall-detection ray looks (a little beyond the vertical probe).
const PLAYER_STEP_WALL_PROBE_DISTANCE: f32 = PLAYER_STEP_PROBE_FORWARD + 3.0; //0.3
// Ignore vertical probe hits whose distance is almost zero: the probe origin
// is already embedded in a solid (e.g. pushed into a tall wall), so it is not
// standing before a climbable step top.
const PLAYER_STEP_PROBE_MIN_HIT_DISTANCE: f32 = 0.001;
// When the step-up probe keeps failing because the player is embedded in a
// solid (e.g. pushing into an unclimbable wall), cool down this long so the
// physics/position-snap fight does not run every fixed frame and degrade FPS.
const PLAYER_STEP_UP_EMBEDDED_COOLDOWN_SEC: f32 = 0.5;
// When the step-up probe fails for other reasons (no surface, too steep),
// cool down this long before probing again.
const PLAYER_STEP_UP_FAIL_COOLDOWN_SEC: f32 = 0.3;
// How long stabilize_grounded_vertical_motion backs off when it cannot find a
// valid floor (e.g. pushed into a wall). Prevents per-frame position-snap
// fights with the physics engine.
const PLAYER_GROUND_STABILIZE_FAIL_COOLDOWN_SEC: f32 = 0.3;

// Step climb velocity time constant: time (in seconds) for the player to reach
// the target step height via vertical velocity. Larger values = slower, smoother climb.
const STEP_CLIMB_TIME_CONSTANT: f32 = 0.15;
// How long the player waits after reaching step height before the ground
// stabilizer snaps the position into place. Prevents jittery micro-adjustments.
const STEP_CLIMB_STABILIZE_DELAY: f32 = 0.05;
// When the player is within this height delta of the target step height, the
// climb is considered complete and stabilization begins.
const STEP_CLIMB_HEIGHT_TOLERANCE: f32 = 0.02;

// Debug: print step-up probe traces every N frames when enabled via env var.
fn step_up_debug_enabled() -> bool {
    std::env::var("KAKEN_DEBUG_STEP_UP").is_ok_and(|v| v == "1")
}
const PLAYER_MOVING_JUMP_BOOST_MULTIPLIER: f32 = 1.1;
const PLAYER_MOVING_JUMP_BOOST_THRESHOLD: f32 = 0.3;
const PLAYER_DASH_JUMP_SPEED_MULTIPLIER: f32 = 2.7;
const PLAYER_DASH_JUMP_HEIGHT_MULTIPLIER: f32 = 1.5;
const PLAYER_FALL_RECOVERY_DISTANCE: f32 = 6.0;
const PLAYER_CHECKPOINT_MAX_DROP: f32 = 2.0;

#[derive(Component)]
pub(super) struct PlayerRecoveryCheckpoint {
    pub(super) position: Vec3,
}

fn is_player_walkable_surface(name: &Name) -> bool {
    let n = name.as_str();
    // Explicitly non-walkable (should never be stepped onto).
    if n == "goal" || n.contains("grass_card") || n == "elevator_wall" || n.contains("elevator") {
        return false;
    }
    // Map floors and elevator transport are walkable.
    if super::map::is_floor(name) || n == "ElevatorTransport" {
        return true;
    }
    // Everything else is treated as walkable for step-up purposes:
    // pillars, blocks, dirt, stone, and unknown geometry. The physics
    // engine will reject non-walkable surfaces at collision time.
    true
}

fn should_snap_player_height(current_y: f32, target_y: f32) -> bool {
    (target_y - current_y).abs() >= PLAYER_GROUND_HEIGHT_CORRECTION_DEADZONE
}

fn step_up_target_y(feet_y: f32, surface_y: f32, half_height: f32) -> Option<f32> {
    let rise = surface_y - feet_y;
    (PLAYER_STEP_UP_MIN_HEIGHT..=PLAYER_STEP_UP_MAX_HEIGHT)
        .contains(&rise)
        .then_some(surface_y + half_height)
}

fn player_ground_ray_origin_with_height(position: Vec3, half_height: f32) -> Vec3 {
    position - Vec3::Y * (half_height - PLAYER_GROUND_PROBE_START)
}

fn should_stabilize_grounded_vertical_velocity(
    vertical_velocity: f32,
    ground_gap: f32,
    ground_normal_y: f32,
) -> bool {
    vertical_velocity.abs() <= PLAYER_GROUND_STICK_MAX_VERTICAL_SPEED
        && (-PLAYER_GROUND_STICK_MAX_PENETRATION..=PLAYER_GROUND_STICK_MAX_GAP)
            .contains(&ground_gap)
        && ground_normal_y >= PLAYER_GROUND_STICK_MIN_NORMAL_Y
}

pub(super) fn stabilize_grounded_vertical_motion(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut walking_test: Option<ResMut<walking_bob_test::WalkingBobTest>>,
    mut players: ParamSet<(
        Query<
            (
                Entity,
                &mut Position,
                &mut Transform,
                &mut LinearVelocity,
                Option<&super::scene::PlayerColliderInitialized>,
            ),
            With<Player>,
        >,
        SpatialQuery,
    )>,
    names: Query<&Name>,
    // Cooldown when we cannot find a valid floor (e.g. pushed into a wall).
    // Prevents per-frame position-snap fights with the physics engine.
    mut stabilize_fail_cooldown: Local<f32>,
) {
    if pause_menu.open {
        return;
    }

    let delta_secs = time.delta_secs();

    // Back off from stabilizing when we cannot find valid floor (e.g. pushed
    // into a wall). Prevents per-frame position-snap fights with the physics
    // engine that degrade FPS.
    if *stabilize_fail_cooldown > 0.0 {
        *stabilize_fail_cooldown = (*stabilize_fail_cooldown - delta_secs).max(0.0);
        if step_up_debug_enabled() {
            info!(
                "[Stabilize] cooldown active, remaining={:.3}s",
                *stabilize_fail_cooldown
            );
        }
        return;
    }

    let player_states = players
        .p0()
        .iter()
        .map(|(entity, position, _, velocity, collider_info)| {
            (
                entity,
                position.0,
                velocity.y,
                collider_info.map(|info| info.half_height),
            )
        })
        .collect::<Vec<_>>();
    let mut corrections = Vec::new();

    for (entity, player_position, vertical_velocity, collider_half_height) in player_states {
        let half_height = collider_half_height.unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let ray_origin = player_position - Vec3::Y * (half_height - PLAYER_GROUND_STICK_RAY_START);
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        let Some(hit) = players.p1().cast_ray_predicate(
            ray_origin,
            Dir3::NEG_Y,
            PLAYER_GROUND_STICK_RAY_START + PLAYER_GROUND_STICK_MAX_GAP,
            true,
            &filter,
            &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
        ) else {
            // No walkable floor found (e.g. pushed into a wall). Back off so we
            // don't position-snap every fixed frame and fight the physics engine.
            if step_up_debug_enabled() {
                info!(
                    "[Stabilize] no walkable floor found at ray_origin=({:.2},{:.2},{:.2})",
                    ray_origin.x, ray_origin.y, ray_origin.z
                );
            }
            *stabilize_fail_cooldown = PLAYER_GROUND_STABILIZE_FAIL_COOLDOWN_SEC;
            if let Some(test) = walking_test.as_deref_mut() {
                test.record_ground_stabilizer_probe(None, false);
            }
            continue;
        };
        let ground_gap = hit.distance - PLAYER_GROUND_STICK_RAY_START;
        let should_stabilize = should_stabilize_grounded_vertical_velocity(
            vertical_velocity,
            ground_gap,
            hit.normal.y,
        );
        if step_up_debug_enabled() {
            info!(
                "[Stabilize] floor found: ground_gap={:.3} normal.y={:.2} vertical_vel={:.2} should_stabilize={}",
                ground_gap, hit.normal.y, vertical_velocity, should_stabilize
            );
        }
        if let Some(test) = walking_test.as_deref_mut() {
            test.record_ground_stabilizer_probe(Some(ground_gap), should_stabilize);
        }
        if should_stabilize {
            let floor_y = ray_origin.y - hit.distance;
            let target_y = floor_y + half_height + PLAYER_GROUND_STICK_TARGET_CLEARANCE;
            if step_up_debug_enabled() {
                info!(
                    "[Stabilize] snap: current_y={:.2} target_y={:.2} floor_y={:.2} half_height={:.2}",
                    player_position.y, target_y, floor_y, half_height
                );
            }
            let stable_y = if should_snap_player_height(player_position.y, target_y) {
                target_y
            } else {
                player_position.y
            };
            corrections.push((entity, stable_y));
        }
    }

    for (entity, target_y) in corrections {
        if let Ok((_, mut position, mut transform, mut velocity, _)) = players.p0().get_mut(entity)
        {
            position.0.y = target_y;
            transform.translation.y = target_y;
            velocity.y = 0.0;
        }
    }
}

pub(super) fn recover_players_from_falls(
    pause_menu: Res<PauseMenuState>,
    mut players: ParamSet<(
        Query<
            (
                Entity,
                &mut Position,
                &mut Transform,
                &mut LinearVelocity,
                &mut PlayerRecoveryCheckpoint,
                Option<&super::scene::PlayerColliderInitialized>,
            ),
            With<Player>,
        >,
        SpatialQuery,
    )>,
    names: Query<&Name>,
) {
    if pause_menu.open {
        return;
    }

    let player_states = players
        .p0()
        .iter()
        .map(|(entity, position, _, _, checkpoint, collider_info)| {
            (
                entity,
                position.0,
                checkpoint.position,
                collider_info.map(|info| info.half_height),
            )
        })
        .collect::<Vec<_>>();
    let mut recoveries = Vec::new();
    let mut checkpoint_updates = Vec::new();

    for (entity, current_position, checkpoint, collider_half_height) in player_states {
        if should_recover_player_from_fall(current_position, checkpoint) {
            recoveries.push((entity, checkpoint));
            continue;
        }

        let half_height = collider_half_height.unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let ray_origin = player_ground_ray_origin_with_height(current_position, half_height);
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        let grounded = players
            .p1()
            .cast_ray_predicate(
                ray_origin,
                Dir3::NEG_Y,
                PLAYER_GROUND_PROBE_DISTANCE,
                true,
                &filter,
                &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
            )
            .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y);

        if grounded && current_position.y >= checkpoint.y - PLAYER_CHECKPOINT_MAX_DROP {
            checkpoint_updates.push((entity, current_position));
        }
    }

    for (entity, target) in recoveries {
        if let Ok((_, mut position, mut transform, mut velocity, _, _)) =
            players.p0().get_mut(entity)
        {
            position.0 = target;
            transform.translation = target;
            velocity.x = 0.0;
            velocity.y = 0.0;
            velocity.z = 0.0;
        }
    }

    for (entity, safe_position) in checkpoint_updates {
        if let Ok((_, _, _, _, mut checkpoint, _)) = players.p0().get_mut(entity) {
            checkpoint.position = safe_position;
        }
    }
}

fn should_recover_player_from_fall(current_position: Vec3, checkpoint: Vec3) -> bool {
    !current_position.is_finite()
        || current_position.y < checkpoint.y - PLAYER_FALL_RECOVERY_DISTANCE
}

pub(super) fn step_up_small_obstacles(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut players: ParamSet<(
        Query<
            (
                Entity,
                &mut Position,
                &mut Transform,
                &mut LinearVelocity,
                Option<&super::scene::PlayerColliderInitialized>,
            ),
            With<Player>,
        >,
        SpatialQuery,
    )>,
    names: Query<&Name>,
    // Shared by all players (there is only one player). Cooldown step-up
    // probing after repeated failures so the player does not raycast and
    // position-snap every fixed frame while pushing into an unclimbable wall.
    mut step_up_fail_cooldown: Local<f32>,
) {
    if pause_menu.open {
        return;
    }

    let delta_secs = time.delta_secs();

    // Back off from probing while we keep failing to find a climbable step
    // (e.g. the player is walking into a tall wall). Probing every fixed frame
    // while nothing can change wastes time, and snapping the player into a
    // wall makes the physics engine fight back, which caused FPS degradation.
    if *step_up_fail_cooldown > 0.0 {
        *step_up_fail_cooldown = (*step_up_fail_cooldown - delta_secs).max(0.0);
        if step_up_debug_enabled() {
            info!(
                "[StepUp] cooldown active, remaining={:.3}s",
                *step_up_fail_cooldown
            );
        }
        return;
    }

    let player_states = players
        .p0()
        .iter()
        .map(|(entity, position, _, velocity, collider_info)| {
            (
                entity,
                position.0,
                Vec2::new(velocity.x, velocity.z),
                velocity.y,
                collider_info.map(|info| info.half_height),
            )
        })
        .collect::<Vec<_>>();
    let mut step_ups = Vec::new();

    for (entity, player_position, horizontal_velocity, vertical_velocity, collider_half_height) in
        player_states
    {
        if vertical_velocity > 0.1 || vertical_velocity < -PLAYER_GROUND_STICK_MAX_VERTICAL_SPEED {
            continue;
        }

        let Some(direction) =
            Dir3::new(Vec3::new(horizontal_velocity.x, 0.0, horizontal_velocity.y)).ok()
        else {
            continue;
        };

        let half_height = collider_half_height.unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let feet_y = player_position.y - half_height;
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        let ground_origin = player_ground_ray_origin_with_height(player_position, half_height);
        let grounded = players
            .p1()
            .cast_ray_predicate(
                ground_origin,
                Dir3::NEG_Y,
                PLAYER_GROUND_PROBE_DISTANCE,
                true,
                &filter,
                &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
            )
            .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y);
        if !grounded {
            continue;
        }

        // Only step up when actually moving horizontally into the obstacle.
        // Prevents fighting the physics engine every frame when standing still,
        // which caused FPS degradation.
        let horizontal_speed = horizontal_velocity.length();
        // step detection always enabled - no speed check
        // (FPS prevention handled by cooldown system)
        let horizontal_speed = horizontal_velocity.length();

        // 1. Detect a wall/step in front at chest height.
        let chest_y = feet_y + PLAYER_STEP_WALL_PROBE_HEIGHT;
        let chest_origin = Vec3::new(player_position.x, chest_y, player_position.z);
        if step_up_debug_enabled() {
            info!(
                "[StepUp] wall-probe origin=({:.2},{:.2},{:.2}) dir=({:.2},{:.2}) feet_y={:.2}",
                chest_origin.x,
                chest_origin.y,
                chest_origin.z,
                direction.as_vec3().x,
                direction.as_vec3().z,
                feet_y
            );
        }
        let Some(wall_hit) = players.p1().cast_ray_predicate(
            chest_origin,
            direction,
            PLAYER_STEP_WALL_PROBE_DISTANCE,
            true,
            &filter,
            &|_| true, // any collider: wall or step side
        ) else {
            if step_up_debug_enabled() {
                info!(
                    "[StepUp] wall-probe: no obstacle ahead within range={:.2}",
                    PLAYER_STEP_WALL_PROBE_DISTANCE
                );
            }
            *step_up_fail_cooldown = PLAYER_STEP_UP_FAIL_COOLDOWN_SEC;
            continue;
        };

        if step_up_debug_enabled() {
            info!(
                "[StepUp] wall-probe hit: distance={:.4} wall_point=({:.2},{:.2},{:.2})",
                wall_hit.distance,
                chest_origin.x + direction.as_vec3().x * wall_hit.distance,
                chest_origin.y,
                chest_origin.z + direction.as_vec3().z * wall_hit.distance,
            );
        }

        // 2. From the hit point, raycast upward to find a walkable step top.
        let wall_point = chest_origin + direction.as_vec3() * wall_hit.distance;
        let ceiling_origin = wall_point + Vec3::Y * 0.05;
        let Some(ceiling_hit) = players.p1().cast_ray_predicate(
            ceiling_origin,
            Dir3::Y,
            PLAYER_STEP_UP_MAX_HEIGHT + 0.5,
            true,
            &filter,
            &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
        ) else {
            if step_up_debug_enabled() {
                info!(
                    "[StepUp] ceiling-probe: no walkable surface above wall hit within range={:.2}",
                    PLAYER_STEP_UP_MAX_HEIGHT + 0.5
                );
            }
            *step_up_fail_cooldown = PLAYER_STEP_UP_FAIL_COOLDOWN_SEC;
            continue;
        };

        if step_up_debug_enabled() {
            info!(
                "[StepUp] ceiling-probe hit: distance={:.4} surface_y={:.2}",
                ceiling_hit.distance,
                ceiling_origin.y + ceiling_hit.distance
            );
        }

        // 3. Validate the step rise and accept/reject.
        let surface_y = ceiling_origin.y + ceiling_hit.distance;
        let rise = surface_y - feet_y;
        if step_up_debug_enabled() {
            info!(
                "[StepUp] surface_y={:.2} feet_y={:.2} rise={:.3} range=[{:.2},{:.2}]",
                surface_y, feet_y, rise, PLAYER_STEP_UP_MIN_HEIGHT, PLAYER_STEP_UP_MAX_HEIGHT
            );
        }
        if let Some(target_y) = step_up_target_y(feet_y, surface_y, half_height) {
            if step_up_debug_enabled() {
                info!(
                    "[StepUp] ACCEPT step_up target_y={:.2} current_y={:.2}",
                    target_y, player_position.y
                );
            }
            step_ups.push((entity, target_y));
            *step_up_fail_cooldown = 0.0;
        } else {
            if step_up_debug_enabled() {
                info!("[StepUp] reject: rise={:.3} out of range", rise);
            }
            *step_up_fail_cooldown = PLAYER_STEP_UP_FAIL_COOLDOWN_SEC;
        }
    }

    for (entity, target_y) in step_ups {
        if let Ok((_, mut position, mut transform, mut velocity, _)) = players.p0().get_mut(entity)
        {
            let delta_y = (target_y - position.0.y).max(0.0);
            if delta_y <= STEP_CLIMB_HEIGHT_TOLERANCE {
                position.0.y = target_y;
                transform.translation.y = target_y;
                velocity.y = 0.0;
            } else {
                let climb_vel = delta_y / STEP_CLIMB_TIME_CONSTANT;
                let max_vel = STEP_CLIMB_HEIGHT_TOLERANCE / STEP_CLIMB_TIME_CONSTANT * 2.0;
                velocity.y = climb_vel.clamp(-max_vel, max_vel);
            }
        }
    }
}

pub(super) fn player_look(
    mut mouse_motion_events: MessageReader<MouseMotion>,
    pause_menu: Res<PauseMenuState>,
    settings: Res<GameSettings>,
    mut player_query: Query<&mut LookAngles, With<LocalPlayer>>,
) {
    if pause_menu.open {
        return;
    }

    let mut delta = Vec2::ZERO;
    for event in mouse_motion_events.read() {
        delta += event.delta;
    }

    if delta == Vec2::ZERO {
        return;
    }

    if let Ok(mut look) = player_query.single_mut() {
        apply_player_look(delta, &mut look, settings.sanitized_mouse_sensitivity());
    }
}

pub(super) fn player_move(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<GameSettings>,
    pause_menu: Res<PauseMenuState>,
    walking_bob_test: Option<Res<walking_bob_test::WalkingBobTest>>,
    spatial_query: SpatialQuery,
    names: Query<&Name>,
    mut query: Query<
        (
            Entity,
            &mut Transform,
            &mut LinearVelocity,
            &mut LookAngles,
            &mut Character,
            Option<&super::scene::PlayerColliderInitialized>,
        ),
        With<Player>,
    >,
) {
    if pause_menu.open {
        return;
    }

    let bindings = &settings.key_bindings;
    let delta_secs = time.delta_secs();
    for (player_entity, mut transform, mut velocity, mut look, mut character, collider_info) in
        &mut query
    {
        let test_input = walking_bob_test
            .as_deref()
            .and_then(walking_bob_test::WalkingBobTest::movement_input);
        let input = PlayerNetworkInput {
            forward: keys.pressed(bindings.forward) || test_input.is_some_and(|input| input.0),
            backward: keys.pressed(bindings.backward) || test_input.is_some_and(|input| input.1),
            left: keys.pressed(bindings.left) || test_input.is_some_and(|input| input.2),
            right: keys.pressed(bindings.right) || test_input.is_some_and(|input| input.3),
            dash: keys.pressed(bindings.dash),
            jump: keys.just_pressed(bindings.jump),
            skill: keys.just_pressed(bindings.skill_primary),
            look_yaw_delta: 0.0,
            look_pitch_delta: 0.0,
        };

        let half_height = collider_info
            .map(|info| info.half_height)
            .unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let grounded = player_is_grounded(
            player_entity,
            transform.translation,
            half_height,
            &spatial_query,
            Some(&names),
        );

        // Dash jump: jump + dash + movement = higher jump with dash speed
        // Only allow dash jump when player is grounded (fix: prevent infinite jumping in air)
        if input.jump
            && input.dash
            && (input.forward || input.backward || input.left || input.right)
            && character.combat_state == CombatState::Idle
            && character.dodge_cooldown <= 0.0
            && grounded
            && velocity.y <= 0.0
        {
            let jump_speed = JUMP_SPEED * PLAYER_DASH_JUMP_HEIGHT_MULTIPLIER;
            velocity.y = jump_speed;

            // Apply dash impulse to existing velocity instead of replacing it
            let camera_rotation = Quat::from_rotation_y(look.yaw);
            let forward = camera_rotation * Vec3::NEG_Z;
            let right = camera_rotation * Vec3::X;

            let mut move_dir = Vec3::ZERO;
            if input.forward {
                move_dir += forward;
            }
            if input.backward {
                move_dir -= forward;
            }
            if input.left {
                move_dir -= right;
            }
            if input.right {
                move_dir += right;
            }

            let dir = move_dir.normalize_or_zero();
            velocity.x += dir.x * MOVE_SPEED * PLAYER_DASH_JUMP_SPEED_MULTIPLIER;
            velocity.z += dir.z * MOVE_SPEED * PLAYER_DASH_JUMP_SPEED_MULTIPLIER;
        }
        // JUST dodge: jump + movement (without dash) = roll
        else if input.jump
            && (input.forward || input.backward || input.left || input.right)
            && character.combat_state == CombatState::Idle
            && character.dodge_cooldown <= 0.0
            && grounded
            && velocity.y <= 0.0
        {
            character.combat_state = CombatState::Dodging;
            character.dodge_cooldown = 1.0;

            let camera_rotation = Quat::from_rotation_y(look.yaw);
            let forward = camera_rotation * Vec3::NEG_Z;
            let right = camera_rotation * Vec3::X;

            let mut dodge_dir = Vec3::ZERO;

            if input.forward {
                dodge_dir += forward;
            }
            if input.backward {
                dodge_dir -= forward;
            }
            if input.left {
                dodge_dir -= right;
            }
            if input.right {
                dodge_dir += right;
            }

            character.dodge_direction = Some(dodge_dir.normalize_or_zero());

            if let Some(dir) = character.dodge_direction {
                velocity.x = dir.x * DASH_SPEED * PLAYER_DODGE_SPEED_MULTIPLIER;

                velocity.z = dir.z * DASH_SPEED * PLAYER_DODGE_SPEED_MULTIPLIER;

                // JUST dodge is an intentional evasion entry (jump + movement), so keep it
                // distinct from the dash jump. Give it the same full upward strength as a
                // normal jump so that jumping while moving no longer turns into a weak hop.
                velocity.y = JUMP_SPEED;
            }
        }

        // Keep calling apply_network_input_with_delta after the JUST dodge branch so that
        // the grounded jump (velocity.y setting) is still applied based on ground detection.
        // This ensures the player jumps upward properly even when touching a wall from the front,
        // as long as they are grounded.
        let movement_speed = walking_bob_test
            .as_deref()
            .and_then(walking_bob_test::WalkingBobTest::movement_speed)
            .unwrap_or(MOVE_SPEED);

        apply_network_input_with_delta(
            player_entity,
            &mut transform,
            &mut velocity,
            &mut look,
            input,
            &spatial_query,
            delta_secs,
            half_height,
            movement_speed,
            Some(&names),
        );
        if let Some(target_yaw) = movement_facing_yaw(look.yaw, input) {
            let target_rotation = Quat::from_rotation_y(target_yaw);

            let turn_smoothing = 1.0 - (-delta_secs * 12.0).exp();

            transform.rotation = transform.rotation.slerp(target_rotation, turn_smoothing);
        }
    }
}

pub(super) struct PlayerFootstepTimer(Timer);

impl Default for PlayerFootstepTimer {
    fn default() -> Self {
        Self(Timer::from_seconds(0.4, TimerMode::Repeating))
    }
}

fn is_stone_surface(name: &str) -> bool {
    let name_lower = name.to_ascii_lowercase();
    // stone_rock produces stone footstep sounds
    name_lower.contains("stone") || name_lower.contains("stone_rock")
}

fn is_ground_surface(name: &str) -> bool {
    let name_lower = name.to_ascii_lowercase();
    // ground_grass produces ground footstep sounds
    // grass_card is also treated as ground
    name_lower.contains("ground")
        || name_lower.contains("ground_grass")
        || name_lower.contains("grass")
}

pub(super) fn player_footsteps(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    sound_assets: Res<SoundAssets>,
    sound_settings: Res<SoundSettings>,
    audio: Res<Audio>,
    mut footstep_timer: Local<PlayerFootstepTimer>,
    player_query: Query<
        (
            Entity,
            &Transform,
            &LinearVelocity,
            Option<&super::scene::PlayerColliderInitialized>,
        ),
        With<LocalPlayer>,
    >,
    name_query: Query<&Name>,
) {
    if pause_menu.open {
        footstep_timer.0.reset();
        return;
    }

    let Ok((player_entity, transform, velocity, collider_info)) = player_query.single() else {
        footstep_timer.0.reset();
        return;
    };

    let horizontal_speed_squared = velocity.x * velocity.x + velocity.z * velocity.z;

    if horizontal_speed_squared < 0.25 {
        footstep_timer.0.reset();
        return;
    }

    let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);

    let half_height = collider_info
        .map(|info| info.half_height)
        .unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);

    let ray_origin = player_ground_ray_origin_with_height(transform.translation, half_height);

    let Some(hit) = spatial_query.cast_ray(
        ray_origin,
        Dir3::NEG_Y,
        PLAYER_GROUND_PROBE_DISTANCE,
        true,
        &filter,
    ) else {
        footstep_timer.0.reset();
        return;
    };

    if hit.normal.y < MIN_GROUND_NORMAL_Y {
        footstep_timer.0.reset();
        return;
    }

    footstep_timer.0.tick(time.delta());

    if !footstep_timer.0.just_finished() {
        return;
    }

    let surface_name = name_query
        .get(hit.entity)
        .ok()
        .map(|n| n.as_str().to_string());
    let is_stone = surface_name
        .as_ref()
        .is_some_and(|name| is_stone_surface(name));

    let is_ground = surface_name
        .as_ref()
        .is_some_and(|name| is_ground_surface(name.as_str()));

    info!(
        "[Footstep] Surface: {:?}, is_stone: {}, is_ground: {}",
        surface_name, is_stone, is_ground
    );

    if is_stone {
        play_footstep_stone(&sound_assets, &sound_settings, &audio);
    } else if is_ground {
        play_footstep_ground(&sound_assets, &sound_settings, &audio);
    } else {
        // Default is ground footstep sound
        play_footstep_ground(&sound_assets, &sound_settings, &audio);
    }
}

pub fn apply_player_look(delta: Vec2, look: &mut LookAngles, mouse_sensitivity: f32) {
    look.yaw -= delta.x * mouse_sensitivity;

    look.pitch = (look.pitch - delta.y * mouse_sensitivity).clamp(PITCH_MIN, PITCH_MAX);
}

pub fn apply_network_input(
    player_entity: Entity,
    transform: &mut Transform,
    velocity: &mut LinearVelocity,
    look: &mut LookAngles,
    input: PlayerNetworkInput,
    spatial_query: &SpatialQuery,
) {
    apply_network_input_with_delta(
        player_entity,
        transform,
        velocity,
        look,
        input,
        spatial_query,
        1.0 / 60.0,
        PLAYER_COLLIDER_HALF_HEIGHT,
        MOVE_SPEED,
        None,
    );
}

fn apply_network_input_with_delta(
    player_entity: Entity,
    transform: &mut Transform,
    velocity: &mut LinearVelocity,
    look: &mut LookAngles,
    input: PlayerNetworkInput,
    spatial_query: &SpatialQuery,
    delta_secs: f32,
    half_height: f32,
    movement_speed: f32,
    names: Option<&Query<&Name>>,
) {
    if input.look_yaw_delta != 0.0 || input.look_pitch_delta != 0.0 {
        look.yaw -= input.look_yaw_delta;

        look.pitch = (look.pitch - input.look_pitch_delta).clamp(PITCH_MIN, PITCH_MAX);
    }

    let mut move_input = Vec3::ZERO;

    if input.forward {
        move_input.z -= 1.0;
    }
    if input.backward {
        move_input.z += 1.0;
    }
    if input.left {
        move_input.x -= 1.0;
    }
    if input.right {
        move_input.x += 1.0;
    }

    let camera_rotation = Quat::from_rotation_y(look.yaw);

    let forward = camera_rotation * Vec3::NEG_Z;
    let right = camera_rotation * Vec3::X;

    let move_dir = (forward * -move_input.z + right * move_input.x).normalize_or_zero();

    let speed = if input.dash {
        DASH_SPEED
    } else {
        movement_speed
    };

    let target_x = move_dir.x * speed;
    let target_z = move_dir.z * speed;

    let blend = 1.0 - (-PLAYER_MOVEMENT_ACCELERATION * delta_secs).exp();

    velocity.x += (target_x - velocity.x) * blend;
    velocity.z += (target_z - velocity.z) * blend;
    let grounded = player_is_grounded(
        player_entity,
        transform.translation,
        half_height,
        spatial_query,
        names,
    );

    if grounded && input.jump && velocity.y <= 0.0 {
        let horizontal_speed = if move_dir.length() > 0.0 { speed } else { 0.0 };
        let jump_speed = if horizontal_speed >= PLAYER_MOVING_JUMP_BOOST_THRESHOLD {
            JUMP_SPEED * PLAYER_MOVING_JUMP_BOOST_MULTIPLIER
        } else {
            JUMP_SPEED
        };
        velocity.y = jump_speed;
    }
}

fn player_is_grounded(
    player_entity: Entity,
    translation: Vec3,
    half_height: f32,
    spatial_query: &SpatialQuery,
    names: Option<&Query<&Name>>,
) -> bool {
    let ray_origin = player_ground_ray_origin_with_height(translation, half_height);
    let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);

    if let Some(names) = names {
        spatial_query
            .cast_ray_predicate(
                ray_origin,
                Dir3::NEG_Y,
                PLAYER_GROUND_PROBE_DISTANCE,
                true,
                &filter,
                &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
            )
            .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)
    } else {
        spatial_query
            .cast_ray(
                ray_origin,
                Dir3::NEG_Y,
                PLAYER_GROUND_PROBE_DISTANCE,
                true,
                &filter,
            )
            .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlayerAnimationKind {
    Idle,
    Walk,
    Sprint,
    SprintLeft,
    JogDiagonal,
    SideStep,
    Jump,
    Roll,
    Guard,
    Cast,
}

fn movement_facing_yaw(camera_yaw: f32, input: PlayerNetworkInput) -> Option<f32> {
    let local_direction = Vec3::new(
        input.right as i8 as f32 - input.left as i8 as f32,
        0.0,
        input.backward as i8 as f32 - input.forward as i8 as f32,
    )
    .normalize_or_zero();

    if local_direction == Vec3::ZERO {
        return None;
    }

    let world_direction = Quat::from_rotation_y(camera_yaw) * local_direction;

    Some((-world_direction.x).atan2(-world_direction.z))
}

fn select_player_animation(
    combat_state: CombatState,
    horizontal_speed: f32,
    grounded: bool,
) -> PlayerAnimationKind {
    match combat_state {
        CombatState::Dodging => {
            return PlayerAnimationKind::Roll;
        }
        CombatState::Guarding => {
            return PlayerAnimationKind::Guard;
        }
        CombatState::CastingSkillA | CombatState::CastingSkillB => {
            return PlayerAnimationKind::Cast;
        }
        CombatState::Idle | CombatState::Attacking => {}
    }

    if !grounded {
        PlayerAnimationKind::Jump
    } else if horizontal_speed < 0.5 {
        PlayerAnimationKind::Idle
    } else if horizontal_speed >= MOVE_SPEED * 1.25 {
        PlayerAnimationKind::Sprint
    } else {
        PlayerAnimationKind::Walk
    }
}

fn animation_node(kind: PlayerAnimationKind, animations: &PlayerAnimations) -> AnimationNodeIndex {
    match kind {
        PlayerAnimationKind::Idle => animations.idle_node,
        PlayerAnimationKind::Walk => animations.walk_node,
        PlayerAnimationKind::Sprint => animations.sprint_node,
        PlayerAnimationKind::SprintLeft => animations.sprint_left_node,
        PlayerAnimationKind::JogDiagonal => animations.jog_diagonal_node,
        PlayerAnimationKind::SideStep => animations.side_step_node,
        PlayerAnimationKind::Jump => animations.jump_node,
        PlayerAnimationKind::Roll => animations.roll_node,
        PlayerAnimationKind::Guard => animations.guard_node,
        PlayerAnimationKind::Cast => animations.cast_node,
    }
}

fn animation_repeats(kind: PlayerAnimationKind) -> bool {
    matches!(
        kind,
        PlayerAnimationKind::Idle
            | PlayerAnimationKind::Walk
            | PlayerAnimationKind::Sprint
            | PlayerAnimationKind::SprintLeft
            | PlayerAnimationKind::JogDiagonal
            | PlayerAnimationKind::SideStep
    )
}

fn animation_speed(kind: PlayerAnimationKind, combat_state: CombatState) -> f32 {
    const CAST_CLIP_DURATION: f32 = 4.77;

    if kind != PlayerAnimationKind::Cast {
        return 1.0;
    }

    let action_duration = match combat_state {
        CombatState::CastingSkillA => 1.5,
        CombatState::CastingSkillB => 2.0,
        _ => return 1.0,
    };

    CAST_CLIP_DURATION / action_duration
}

pub(super) fn player_animation(
    mut commands: Commands,
    animations: Res<PlayerAnimations>,
    animation_test: Res<animation_test::PlayerAnimationTest>,
    pause_menu: Res<PauseMenuState>,
    time: Res<Time>,
    spatial_query: SpatialQuery,
    mut last_test_restart: Local<Option<u64>>,
    mut last_grounded_time: Local<HashMap<Entity, f32>>,
    mut player_query: Query<
        (
            Entity,
            &Children,
            &Transform,
            &LinearVelocity,
            &mut Character,
            Option<&super::scene::PlayerColliderInitialized>,
        ),
        With<Player>,
    >,
    children_query: Query<&Children>,
    mut animation_players: Query<(
        Entity,
        &mut AnimationPlayer,
        Option<&mut AnimationTransitions>,
        Option<&AnimationGraphHandle>,
    )>,
) {
    if pause_menu.open {
        return;
    }

    let restart_test_animation =
        animation_test.enabled && *last_test_restart != Some(animation_test.restart_generation);

    for (player_entity, children, transform, velocity, mut character, collider_info) in
        &mut player_query
    {
        let mut descendants = Vec::new();

        collect_descendants(children, &children_query, &mut descendants);

        let planar_velocity = Vec3::new(velocity.x, 0.0, velocity.z);
        let half_height = collider_info
            .map(|info| info.half_height)
            .unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);

        let ground_hit = spatial_query
            .cast_ray(
                player_ground_ray_origin_with_height(transform.translation, half_height),
                Dir3::NEG_Y,
                PLAYER_GROUND_PROBE_DISTANCE,
                true,
                &SpatialQueryFilter::from_excluded_entities([player_entity]),
            )
            .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y);

        let now = time.elapsed_secs();

        if ground_hit {
            last_grounded_time.insert(player_entity, now);
        }

        let grounded = ground_hit
            || last_grounded_time
                .get(&player_entity)
                .is_some_and(|last| now - *last <= 0.14);

        for entity in descendants {
            let Ok((animation_entity, mut player, transitions, graph)) =
                animation_players.get_mut(entity)
            else {
                continue;
            };

            if graph.is_none_or(|graph| graph.0 != animations.graph.0) {
                player.stop_all();

                commands
                    .entity(animation_entity)
                    .insert((animations.graph.clone(), AnimationTransitions::default()));

                continue;
            }

            if transitions.is_none() {
                commands
                    .entity(animation_entity)
                    .insert(AnimationTransitions::default());

                continue;
            }

            let Some(mut transitions) = transitions else {
                continue;
            };

            if character.combat_state == CombatState::Dodging
                && transitions.get_main_animation() == Some(animations.roll_node)
                && player
                    .animation(animations.roll_node)
                    .is_some_and(|animation| animation.is_finished())
            {
                character.combat_state = CombatState::Idle;
                character.dodge_direction = None;
            }

            let horizontal_speed = planar_velocity.length();

            let kind = if animation_test.enabled {
                animation_test.selected
            } else {
                select_player_animation(character.combat_state, horizontal_speed, grounded)
            };

            let node = animation_node(kind, &animations);

            if transitions.get_main_animation() == Some(node) && restart_test_animation {
                player.play(node).replay();
            } else if transitions.get_main_animation() != Some(node) {
                let active_animation =
                    transitions.play(&mut player, node, Duration::from_millis(120));

                active_animation.set_speed(animation_speed(kind, character.combat_state));

                if animation_repeats(kind) {
                    active_animation.repeat();
                } else {
                    active_animation.set_repeat(RepeatAnimation::Never);
                }
            }
        }
    }

    if animation_test.enabled {
        *last_test_restart = Some(animation_test.restart_generation);
    }
}

fn collect_descendants(
    children: &Children,
    children_query: &Query<&Children>,
    result: &mut Vec<Entity>,
) {
    for child in children.iter() {
        result.push(child);

        if let Ok(grandchildren) = children_query.get(child) {
            collect_descendants(grandchildren, children_query, result);
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PlayerNetworkInput {
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub dash: bool,
    pub jump: bool,
    pub skill: bool,
    pub look_yaw_delta: f32,
    pub look_pitch_delta: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_up_system_initializes_without_spatial_query_component_conflicts() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            PhysicsPlugins::default(),
        ))
        .init_asset::<Mesh>()
        .init_resource::<PauseMenuState>()
        .add_systems(Update, step_up_small_obstacles);
        app.world_mut().spawn((
            Player,
            Position::default(),
            Transform::default(),
            LinearVelocity::ZERO,
        ));

        app.update();
    }

    #[test]
    fn falling_player_returns_to_last_safe_position() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            PhysicsPlugins::default(),
        ))
        .init_asset::<Mesh>()
        .init_resource::<PauseMenuState>()
        .add_systems(Update, recover_players_from_falls);
        let checkpoint = Vec3::new(10.0, 8.0, 4.0);
        let entity = app
            .world_mut()
            .spawn((
                Player,
                Position(Vec3::new(2.0, 1.0, 3.0)),
                Transform::from_xyz(2.0, 1.0, 3.0),
                LinearVelocity(Vec3::new(1.0, -2.0, 3.0)),
                PlayerRecoveryCheckpoint {
                    position: checkpoint,
                },
            ))
            .id();

        app.update();

        let world = app.world();
        assert_eq!(world.get::<Position>(entity).unwrap().0, checkpoint);
        assert_eq!(
            world.get::<Transform>(entity).unwrap().translation,
            checkpoint
        );
        assert_eq!(world.get::<LinearVelocity>(entity).unwrap().0, Vec3::ZERO);
    }

    #[test]
    fn movement_chooses_idle_walk_or_sprint_regardless_of_direction() {
        assert_eq!(
            select_player_animation(CombatState::Idle, 0.0, true,),
            PlayerAnimationKind::Idle
        );

        assert_eq!(
            select_player_animation(CombatState::Idle, MOVE_SPEED, true,),
            PlayerAnimationKind::Walk
        );

        assert_eq!(
            select_player_animation(CombatState::Idle, DASH_SPEED, true,),
            PlayerAnimationKind::Sprint
        );
    }

    #[test]
    fn movement_facing_tracks_direction_and_keeps_forward_locomotion_animation() {
        assert_eq!(
            select_player_animation(CombatState::Idle, MOVE_SPEED, true,),
            PlayerAnimationKind::Walk
        );

        assert_eq!(
            select_player_animation(CombatState::Idle, DASH_SPEED, true,),
            PlayerAnimationKind::Sprint
        );

        let right = PlayerNetworkInput {
            right: true,
            ..default()
        };

        let left = PlayerNetworkInput {
            left: true,
            ..default()
        };

        let forward_right = PlayerNetworkInput {
            forward: true,
            right: true,
            ..default()
        };

        assert!(
            (movement_facing_yaw(0.0, right).unwrap() + std::f32::consts::FRAC_PI_2).abs()
                < f32::EPSILON
        );

        assert!(
            (movement_facing_yaw(0.0, left).unwrap() - std::f32::consts::FRAC_PI_2).abs()
                < f32::EPSILON
        );

        assert!(
            (movement_facing_yaw(0.0, forward_right).unwrap() + std::f32::consts::FRAC_PI_4).abs()
                < f32::EPSILON
        );

        assert_eq!(
            movement_facing_yaw(0.0, PlayerNetworkInput::default(),),
            None
        );
    }

    #[test]
    fn combat_and_airborne_states_override_locomotion_animation() {
        assert_eq!(
            select_player_animation(CombatState::Dodging, 0.0, true,),
            PlayerAnimationKind::Roll
        );

        assert_eq!(
            select_player_animation(CombatState::Guarding, 0.0, true,),
            PlayerAnimationKind::Guard
        );

        assert_eq!(
            select_player_animation(CombatState::CastingSkillA, 0.0, true,),
            PlayerAnimationKind::Cast
        );

        assert_eq!(
            select_player_animation(CombatState::Idle, 0.0, false,),
            PlayerAnimationKind::Jump
        );
    }

    #[test]
    fn looping_animations_repeat_and_skill_cast_speed_matches_action_duration() {
        assert!(animation_repeats(PlayerAnimationKind::Idle));
        assert!(animation_repeats(PlayerAnimationKind::Walk));
        assert!(animation_repeats(PlayerAnimationKind::Sprint));
        assert!(animation_repeats(PlayerAnimationKind::JogDiagonal));
        assert!(animation_repeats(PlayerAnimationKind::SideStep));

        assert!(!animation_repeats(PlayerAnimationKind::Jump));
        assert!(!animation_repeats(PlayerAnimationKind::Roll));
        assert!(!animation_repeats(PlayerAnimationKind::Cast));

        assert!(
            (animation_speed(PlayerAnimationKind::Cast, CombatState::CastingSkillA,) * 1.5 - 4.77)
                .abs()
                < f32::EPSILON
        );

        assert!(
            (animation_speed(PlayerAnimationKind::Cast, CombatState::CastingSkillB,) * 2.0 - 4.77)
                .abs()
                < f32::EPSILON
        );
    }

    #[test]
    fn surface_name_selects_stone_steps_only_when_it_contains_stone() {
        assert!(is_stone_surface("stone_floor"));
        assert!(is_stone_surface("StoneBridge"));
        assert!(!is_stone_surface("glass_floor"));
        assert!(!is_stone_surface("geometry_520"));
        assert!(!is_stone_surface("geometry_521"));
    }

    #[test]
    fn grounded_velocity_stabilization_only_suppresses_small_contact_bounces() {
        assert!(should_stabilize_grounded_vertical_velocity(0.8, 0.02, 1.0));
        assert!(!should_stabilize_grounded_vertical_velocity(
            JUMP_SPEED, 0.02, 1.0
        ));
        assert!(!should_stabilize_grounded_vertical_velocity(0.8, 0.31, 1.0));
        assert!(!should_stabilize_grounded_vertical_velocity(0.8, 0.02, 0.9));
    }

    #[test]
    fn grounded_height_deadzone_ignores_dash_scale_surface_noise() {
        assert!(!should_snap_player_height(2.0, 2.005));
        assert!(!should_snap_player_height(2.0, 1.995));
        assert!(should_snap_player_height(2.0, 2.02));
        assert!(should_snap_player_height(2.0, 1.98));
    }

    #[test]
    fn step_up_accepts_only_small_positive_walkable_rises() {
        assert_eq!(step_up_target_y(0.0, 0.0, 0.5), None);
        assert_eq!(step_up_target_y(0.0, -0.02, 0.5), None);
        assert_eq!(step_up_target_y(0.0, 0.1, 0.5), Some(0.6));
        assert_eq!(
            step_up_target_y(0.0, PLAYER_STEP_UP_MAX_HEIGHT + 0.01, 0.5),
            None
        );
    }

    #[test]
    fn elevator_and_dragon_island_surfaces_are_walkable_but_the_rim_is_not() {
        assert!(is_player_walkable_surface(&Name::new("ElevatorTransport")));
        assert!(is_player_walkable_surface(&Name::new("Landscape.011")));
        assert!(!is_player_walkable_surface(&Name::new("goal")));
        assert!(!is_player_walkable_surface(&Name::new("elevator")));
        assert!(!is_player_walkable_surface(&Name::new("elevator_wall")));
    }

    #[test]
    fn fall_recovery_waits_until_the_player_is_well_below_the_checkpoint() {
        let checkpoint = Vec3::new(4.0, 12.0, 7.0);

        assert!(!should_recover_player_from_fall(
            Vec3::new(4.0, 6.1, 7.0),
            checkpoint,
        ));
        assert!(should_recover_player_from_fall(
            Vec3::new(4.0, 5.9, 7.0),
            checkpoint,
        ));
        assert!(should_recover_player_from_fall(
            Vec3::new(f32::NAN, 0.0, 0.0),
            checkpoint,
        ));
    }

    #[test]
    fn step_up_boundary_rises_are_handled_strictly() {
        // Exactly at min height -> accepted
        assert_eq!(
            step_up_target_y(0.0, PLAYER_STEP_UP_MIN_HEIGHT, 0.5),
            Some(0.5 + PLAYER_STEP_UP_MIN_HEIGHT)
        );
        // Exactly at max height -> accepted
        assert_eq!(
            step_up_target_y(0.0, PLAYER_STEP_UP_MAX_HEIGHT, 0.5),
            Some(0.5 + PLAYER_STEP_UP_MAX_HEIGHT)
        );
        // Just below min -> rejected
        assert_eq!(step_up_target_y(0.0, 0.005, 0.5), None);
        // Just above max -> rejected
        assert_eq!(
            step_up_target_y(0.0, PLAYER_STEP_UP_MAX_HEIGHT + 0.001, 0.5),
            None
        );
        // Negative rise -> rejected
        assert_eq!(step_up_target_y(0.0, -0.1, 0.5), None);
        // Zero rise -> rejected
        assert_eq!(step_up_target_y(0.0, 0.0, 0.5), None);
    }

    #[test]
    fn walkable_surface_names_for_steps_and_elevator() {
        // Map geometry floors
        assert!(is_player_walkable_surface(&Name::new("Landscape.011")));
        assert!(is_player_walkable_surface(&Name::new("ground_grass")));
        assert!(is_player_walkable_surface(&Name::new("geometry_520")));
        assert!(is_player_walkable_surface(&Name::new("geometry_521")));
        // Elevator transport
        assert!(is_player_walkable_surface(&Name::new("ElevatorTransport")));
        // Goal is NOT walkable for step-up
        assert!(!is_player_walkable_surface(&Name::new("goal")));
        // grass_card is NOT walkable
        assert!(!is_player_walkable_surface(&Name::new("grass_card.001")));
        // Elevator itself (shaft) is NOT walkable as a step
        assert!(!is_player_walkable_surface(&Name::new("elevator")));
        assert!(!is_player_walkable_surface(&Name::new("elevator_wall")));
        assert!(is_player_walkable_surface(&Name::new("small_pillar.001")));
        assert!(is_player_walkable_surface(&Name::new("rolling_column.001")));
        assert!(is_player_walkable_surface(&Name::new("random_prop.042")));
    }

    #[test]
    fn step_up_probe_math_examples() {
        let feet_y = -8.805;
        let half_height = 0.546;

        // Step rise of 2.0m: surface at -6.805, probe at feet + max_height
        let probe_origin_y = feet_y + PLAYER_STEP_UP_MAX_HEIGHT; // -6.305
        let surface_y = -6.805;
        let hit_distance = probe_origin_y - surface_y; // 0.5
        let computed_surface = probe_origin_y - hit_distance;
        assert!((computed_surface - surface_y).abs() < f32::EPSILON);

        let rise = computed_surface - feet_y; // 2.0
        assert!((rise - 2.0).abs() < f32::EPSILON);
        assert!(step_up_target_y(feet_y, computed_surface, half_height).is_some());

        // Step rise of 2.5m (max): should still be accepted
        let surface_y_max = feet_y + PLAYER_STEP_UP_MAX_HEIGHT; // -6.305
        let hit_distance_max = probe_origin_y - surface_y_max; // 0.0
        // hit_distance ~ 0.0 is now allowed (min hit distance = 0.001)
        assert!(
            hit_distance_max < PLAYER_STEP_PROBE_MIN_HIT_DISTANCE
                || hit_distance_max.abs() < f32::EPSILON
        );
        let computed_surface_max = probe_origin_y - hit_distance_max;
        assert!(step_up_target_y(feet_y, computed_surface_max, half_height).is_some());

        // Step rise of 2.6m (above max): rejected
        let surface_y_over = feet_y + PLAYER_STEP_UP_MAX_HEIGHT + 0.1;
        assert!(step_up_target_y(feet_y, surface_y_over, half_height).is_none());
    }
}
