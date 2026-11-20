use super::super::*;

use crate::gameplay::character::Character;
use crate::gameplay::combat::CombatState;
use crate::gameplay::PauseMenuState;
use crate::gameplay::constants::{
    DASH_SPEED, JUMP_SPEED, MOVE_SPEED, MIN_GROUND_NORMAL_Y, PLAYER_COLLIDER_HALF_HEIGHT,
    PLAYER_GROUND_PROBE_DISTANCE,
};
use crate::menu::settings::GameSettings;

use super::ground_stick::{is_player_walkable_surface, player_ground_ray_origin_with_height};
use super::input::PlayerNetworkInput;
use super::walking_bob_test::WalkingBobTest;

// Movement tuning constants.
pub(crate) const PLAYER_MOVEMENT_ACCELERATION: f32 = 18.0;
pub(crate) const PLAYER_DODGE_SPEED_MULTIPLIER: f32 = 1.5;
pub(crate) const PLAYER_MOVING_JUMP_BOOST_MULTIPLIER: f32 = 1.1;
pub(crate) const PLAYER_MOVING_JUMP_BOOST_THRESHOLD: f32 = 0.3;
pub(crate) const PLAYER_DASH_JUMP_SPEED_MULTIPLIER: f32 = 2.7;
pub(crate) const PLAYER_DASH_JUMP_HEIGHT_MULTIPLIER: f32 = 1.5;

pub(in crate::gameplay) fn player_move(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<GameSettings>,
    pause_menu: Res<PauseMenuState>,
    walking_bob_test: Option<Res<WalkingBobTest>>,
    spatial_query: SpatialQuery,
    names: Query<&Name>,
    mut query: Query<
        (
            Entity,
            &mut Transform,
            &mut LinearVelocity,
            &mut LookAngles,
            &mut Character,
            Option<&crate::gameplay::scene::PlayerColliderInitialized>,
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
            .and_then(WalkingBobTest::movement_input);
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
            .and_then(WalkingBobTest::movement_speed)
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
        ray_debug::cast_ray_predicate(
            spatial_query,
            ray_origin,
            Dir3::NEG_Y,
            PLAYER_GROUND_PROBE_DISTANCE,
            true,
            &filter,
            &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
        )
        .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)
    } else {
        ray_debug::cast_ray(
            spatial_query,
            ray_origin,
            Dir3::NEG_Y,
            PLAYER_GROUND_PROBE_DISTANCE,
            true,
            &filter,
        )
        .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_facing_tracks_direction_and_keeps_forward_locomotion_animation() {
        assert_eq!(
            super::super::animation::select_player_animation(
                CombatState::Idle,
                MOVE_SPEED,
                true,
            ),
            super::super::animation::PlayerAnimationKind::Walk
        );

        assert_eq!(
            super::super::animation::select_player_animation(
                CombatState::Idle,
                DASH_SPEED,
                true,
            ),
            super::super::animation::PlayerAnimationKind::Sprint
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

        assert_eq!(movement_facing_yaw(0.0, PlayerNetworkInput::default()), None);
    }
}
