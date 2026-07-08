use bevy::prelude::*;

use super::*;

/// Minimum allowed pitch (radians) - looking down limit
/// Approximately -50 degrees to see the ground naturally
const PITCH_MIN: f32 = -0.9;
/// Maximum allowed pitch (radians) - looking up limit
/// Approximately 50 degrees to see the sky without losing ground
const PITCH_MAX: f32 = 0.9;
/// Minimum camera distance from player when obstructed
const CAMERA_MIN_DISTANCE: f32 = 1.5;

/// Applies pitch rotation to the camera, which is a child of the `LocalPlayer`.
/// The camera's yaw is determined by the parent player's rotation.
/// Also handles collision detection to prevent camera clipping through geometry.
pub(super) fn update_camera_pitch(
    // ParamSetでクエリを分離してSpatialQueryとの競合を防止
    mut params: ParamSet<(
        // PlayerのLookAnglesとChildrenを取得（TransformはSpatialQueryと競合するのでGlobalTransformを使用）
        Query<(&LookAngles, &Children, &GlobalTransform), With<LocalPlayer>>,
        // CameraのTransformをmutで取得
        Query<&mut Transform, With<ThirdPersonCamera>>,
    )>,
    // SpatialQueryはParamSet外で独立して受け取る（内部で&Transformを読むがGlobalTransformとは競合しない）
    spatial_query: SpatialQuery,
) {
    // p0()の借用はこのブロック内で完結させ、値を抽出後にborrowを解放する
    let (pitch, player_pos) = if let Ok((look, _, player_transform)) = params.p0().single() {
        (look.pitch, player_transform.translation())
    } else {
        return;
    };

    // p0()の借用が解放されたので、p1()を使用可能
    // カメラはLocalPlayerの子なので、ThirdPersonCameraを持つ子を直接検索
    for mut camera_transform in &mut params.p1() {
        // Clamp pitch to prevent camera from going too far up/down
        // This prevents the ground from disappearing and avoids seeing under the floor
        let clamped_pitch = pitch.clamp(PITCH_MIN, PITCH_MAX);

        // Create a rotation from the clamped pitch
        let pitch_rotation = Quat::from_rotation_x(clamped_pitch);

        // Calculate the desired camera position in local space
        let desired_local_offset = pitch_rotation * CAMERA_LOCAL_OFFSET;

        // Calculate the desired world position
        let desired_world_pos = player_pos + desired_local_offset;

        // Cast a ray from player to desired camera position to check for obstacles
        let direction = desired_world_pos - player_pos;
        let distance = direction.length();

        let mut actual_distance = distance;

        if distance > 0.01 {
            let ray_dir = direction / distance;
            // Use raycast to find obstacles between player and camera
            let filter = SpatialQueryFilter::default();
            if let Some(hit) = spatial_query.cast_ray(
                player_pos,
                Dir3::new(ray_dir).unwrap_or(Dir3::Z),
                distance,
                true,
                &filter,
            ) {
                // If we hit something, shorten the camera distance
                // Leave some padding so the camera doesn't clip into walls
                actual_distance = (hit.distance - 0.3).max(CAMERA_MIN_DISTANCE);
            }
        }

        // Apply the adjusted distance
        let adjusted_offset = if distance > 0.01 {
            let adjusted_direction = desired_local_offset / distance;
            adjusted_direction * actual_distance
        } else {
            desired_local_offset
        };

        camera_transform.translation = adjusted_offset;

        // Make the camera look back at the player's local origin (the pivot point)
        camera_transform.look_at(Vec3::ZERO, Vec3::Y);
    }
}
