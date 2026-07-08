use avian3d::prelude::*;
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;

pub mod skill;

use super::*;

pub(super) fn player_look(
    mut mouse_motion_events: MessageReader<MouseMotion>,
    pause_menu: Res<PauseMenuState>,
    mut player_query: Query<(&mut Transform, &mut LookAngles), With<LocalPlayer>>,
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
        apply_player_look(delta, &mut player_transform, &mut look);
        player_transform.rotation = Quat::from_rotation_y(look.yaw);
    }
}

pub(super) fn player_move(
    keys: Res<ButtonInput<KeyCode>>,
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    mut query: Query<(Entity, &mut Transform, &mut LinearVelocity, &mut LookAngles), With<Player>>,
) {
    if pause_menu.open {
        return;
    }

    for (player_entity, mut transform, mut velocity, mut look) in &mut query {
        let input = PlayerNetworkInput {
            forward: keys.pressed(KeyCode::KeyW),
            backward: keys.pressed(KeyCode::KeyS),
            left: keys.pressed(KeyCode::KeyA),
            right: keys.pressed(KeyCode::KeyD),
            dash: keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight),
            jump: keys.just_pressed(KeyCode::Space),
            skill: keys.just_pressed(KeyCode::KeyG),
            look_yaw_delta: 0.0,
            look_pitch_delta: 0.0,
        };

        apply_network_input(
            player_entity,
            &mut transform,
            &mut velocity,
            &mut look,
            input,
            &spatial_query,
        );
        transform.rotation = Quat::from_rotation_y(look.yaw);
    }
}

pub fn apply_player_look(delta: Vec2, _player_transform: &mut Transform, look: &mut LookAngles) {
    look.yaw -= delta.x * MOUSE_SENSITIVITY;
    look.pitch = (look.pitch - delta.y * MOUSE_SENSITIVITY).clamp(-1.54, 1.54);
}

pub fn apply_network_input(
    player_entity: Entity,
    transform: &mut Transform,
    velocity: &mut LinearVelocity,
    look: &mut LookAngles,
    input: PlayerNetworkInput,
    spatial_query: &SpatialQuery,
) {
    if input.look_yaw_delta != 0.0 || input.look_pitch_delta != 0.0 {
        look.yaw -= input.look_yaw_delta;
        look.pitch = (look.pitch - input.look_pitch_delta).clamp(-1.54, 1.54);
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

    let forward = transform.forward();
    let right = transform.right();
    let move_dir = (forward * -move_input.z + right * move_input.x).normalize_or_zero();

    let speed = if input.dash { DASH_SPEED } else { MOVE_SPEED };

    let current_y_velocity = velocity.y;
    let target_x = move_dir.x * speed;
    let target_z = move_dir.z * speed;

    velocity.x = velocity.x * 0.2 + target_x * 0.8;
    velocity.z = velocity.z * 0.2 + target_z * 0.8;
    velocity.y = current_y_velocity;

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

    if grounded && input.jump {
        velocity.y = JUMP_SPEED;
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
