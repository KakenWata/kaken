use bevy::prelude::*;

use super::*;

// プレイヤーの姿勢からTPSカメラを更新する
pub(super) fn update_third_person_camera(
    player_query: Query<(&Transform, &LookAngles), With<Player>>,
    mut camera_query: Query<&mut Transform, (With<ThirdPersonCamera>, Without<Player>)>,
) {
    if let (Ok((player_transform, look)), Ok(mut camera_transform)) =
        (player_query.single(), camera_query.single_mut())
    {
        let yaw_rotation = Quat::from_rotation_y(look.yaw);
        let pitch_rotation = Quat::from_rotation_x(look.pitch * 0.7);
        let camera_offset = yaw_rotation * (pitch_rotation * TPS_CAMERA_OFFSET);

        let focus = player_transform.translation + Vec3::new(0.0, 1.0, 0.0);
        camera_transform.translation = focus + camera_offset;
        camera_transform.look_at(focus, Vec3::Y);
    }
}

