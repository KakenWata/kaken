use avian3d::prelude::*;
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;

pub mod player_skill;

use super::*;

pub(super) fn player_look(
    mut mouse_motion_events: MessageReader<MouseMotion>,
    pause_menu: Res<PauseMenuState>,
    mut player_query: Query<(&mut Transform, &mut LookAngles), With<Player>>,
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

    if let Ok((mut player_transform, mut look)) = player_query.single_mut() {
        look.yaw -= delta.x * MOUSE_SENSITIVITY;
        look.pitch = (look.pitch - delta.y * MOUSE_SENSITIVITY).clamp(-1.54, 1.54);
        player_transform.rotation = Quat::from_rotation_y(look.yaw);
    }
}

pub(super) fn player_move(
    keys: Res<ButtonInput<KeyCode>>,
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    mut query: Query<(Entity, &Transform, &mut LinearVelocity), With<Player>>,
) {
    if pause_menu.open {
        return;
    }

    if let Ok((player_entity, transform, mut velocity)) = query.single_mut() {
        let mut input = Vec3::ZERO;
        if keys.pressed(KeyCode::KeyW) {
            input.z -= 1.0;
        }
        if keys.pressed(KeyCode::KeyS) {
            input.z += 1.0;
        }
        if keys.pressed(KeyCode::KeyA) {
            input.x -= 1.0;
        }
        if keys.pressed(KeyCode::KeyD) {
            input.x += 1.0;
        }

        let forward = transform.forward();
        let right = transform.right();
        let move_dir = (forward * -input.z + right * input.x).normalize_or_zero();
        let speed = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
            DASH_SPEED
        } else {
            MOVE_SPEED
        };
        velocity.x = move_dir.x * speed;
        velocity.z = move_dir.z * speed;

        let ray_origin = transform.translation + Vec3::Y * 0.2;
        let ground_check_distance = PLAYER_HEIGHT * 0.6 + 0.4;
        let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
        let grounded = spatial_query
            .cast_ray(
                ray_origin,
                Dir3::NEG_Y,
                ground_check_distance,
                true,
                &filter,
            )
            .is_some();

        if grounded && keys.just_pressed(KeyCode::Space) {
            velocity.y = JUMP_SPEED;
        }
    }
}
