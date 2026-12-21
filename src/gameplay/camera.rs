use crate::AppState;
use crate::gameplay::{Dragon, Player};
use crate::menu::settings::GameSettings;

use avian3d::spatial_query::*;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;

// ---------------------------------------------------------------------------
// カメラプラグインと設定
// ---------------------------------------------------------------------------

pub struct GameCameraPlugin;

#[derive(Resource, Default)]
pub struct ScreenShake {
    pub remaining: f32,
    pub strength: f32,
    pub time: f32,
}

impl Plugin for GameCameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ScreenShake>()
            .add_systems(
                Update,
                camera_orbit_and_follow.run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                OnEnter(AppState::InGame),
                spawn_camera.after(super::scene::setup_game),
            )
            .add_systems(
                Update,
                apply_screen_shake.run_if(in_state(AppState::InGame)),
            )
            .add_systems(OnExit(AppState::InGame), despawn_camera);
    }
}

// ---------------------------------------------------------------------------
// スポーン / デスポーン
// ---------------------------------------------------------------------------

/// ゲーム内3Dカメラに適用するトーンマッピング。
/// `constants::BLENDER_AGX_TONEMAPPING` で Blender AgX / Bevy既定を切替。
fn game_tonemapping() -> Tonemapping {
    if super::constants::BLENDER_AGX_TONEMAPPING {
        Tonemapping::AgX
    } else {
        Tonemapping::TonyMcMapface
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::default(),
        Projection::default(),
        TpsCamera {
            focus: Vec3::new(0.0, 5.5, 5.0),
            ..default()
        },
        game_tonemapping(),
    ));
}

fn despawn_camera(mut commands: Commands, cameras: Query<Entity, With<TpsCamera>>) {
    for camera in &cameras {
        commands.entity(camera).despawn();
    }
}

// ---------------------------------------------------------------------------
// 画面シェイク
// ---------------------------------------------------------------------------

pub(super) fn apply_screen_shake(
    time: Res<Time>,
    mut shake: ResMut<ScreenShake>,
    mut cameras: Query<&mut Transform, With<TpsCamera>>,
) {
    if shake.remaining <= 0.0 {
        return;
    }

    let dt = time.delta_secs();

    shake.remaining = (shake.remaining - dt).max(0.0);
    shake.time += dt;

    let fade = (shake.remaining / 0.18).clamp(0.0, 1.0);
    let oscillation = shake.time * 70.0;

    let offset = Vec3::new(
        oscillation.sin() * shake.strength * fade,
        (oscillation * 1.37).cos() * shake.strength * 0.7 * fade,
        0.0,
    );

    for mut transform in &mut cameras {
        transform.translation += offset;
    }
}

pub fn trigger_screen_shake(shake: &mut ScreenShake, strength: f32) {
    shake.remaining = shake.remaining.max(0.18);
    shake.strength = shake.strength.max(strength);
    shake.time = 0.0;
}

// ---------------------------------------------------------------------------
// サードパーソンカメラコンポーネント
// ---------------------------------------------------------------------------

#[derive(Component)]
pub struct TpsCamera {
    pub focus: Vec3,
    pub radius: f32,
    pub pitch: f32,
    pub yaw: f32,
    pub follow_smoothness: f32,
    pub cursor_lock_active: bool,
}

const CAMERA_BASE_RADIUS: f32 = 7.0;
const DRAGON_CAMERA_MAX_EXTRA_RADIUS: f32 = 5.0;
const DRAGON_CAMERA_START_DISTANCE: f32 = 6.0;
const DRAGON_CAMERA_END_DISTANCE: f32 = 18.0;
const DRAGON_CAMERA_ZOOM_SMOOTHNESS: f32 = 2.0;

impl Default for TpsCamera {
    fn default() -> Self {
        Self {
            focus: Vec3::ZERO,
            radius: CAMERA_BASE_RADIUS,
            pitch: 0.0,
            yaw: 0.0,
            follow_smoothness: 7.0,
            cursor_lock_active: false,
        }
    }
}

// ---------------------------------------------------------------------------
// カメラの回転 / フォロー / 衝突
// ---------------------------------------------------------------------------

/*
fn camera_orbit_and_follow(
    time: Res<Time>,
    mut mouse_motion_events: MessageReader<MouseMotion>,
    player_query: Query<(&Transform, Entity), (With<Player>, Without<TpsCamera>)>,
    settings: Res<GameSettings>,
    mut camera_query: Query<(&mut Transform, &mut TpsCamera), With<Camera3d>>,
    spatial_query: SpatialQuery,
) {
    let Ok((player_transform, player_entity)) = player_query.single() else {
        return;
    };

    let Ok((mut camera_transform, mut tps_camera)) = camera_query.single_mut() else {
        return;
    };

    if tps_camera.cursor_lock_active {
        return;
    }

    let sensitivity = settings.sanitized_mouse_sensitivity();

    let mut mouse_delta = Vec2::ZERO;

    for event in mouse_motion_events.read() {
        mouse_delta += event.delta;
    }

    tps_camera.yaw -= mouse_delta.x * sensitivity;
    tps_camera.pitch -= mouse_delta.y * sensitivity;

    let max_pitch = 89.0_f32.to_radians();

    tps_camera.pitch = tps_camera.pitch.clamp(-max_pitch, max_pitch);

    let target_position = player_transform.translation + Vec3::Y * 1.5;

    let lerp_factor = (time.delta_secs() * tps_camera.follow_smoothness).min(1.0);

    tps_camera.focus = tps_camera.focus.lerp(target_position, lerp_factor);

    let rotation = Quat::from_euler(EulerRot::YXZ, tps_camera.yaw, tps_camera.pitch, 0.0);

    let desired_offset = rotation * Vec3::new(0.0, 0.0, tps_camera.radius);

    let desired_distance = desired_offset.length();

    let camera_direction = Dir3::new(desired_offset).unwrap_or(Dir3::Z);

    let hit = spatial_query.cast_ray(
        tps_camera.focus,
        camera_direction,
        desired_distance,
        true,
        &SpatialQueryFilter::from_excluded_entities([player_entity]),
    );

    let camera_distance = hit
        .map(|hit| (hit.distance - 0.2).max(0.5))
        .unwrap_or(desired_distance);

    let camera_position = tps_camera.focus + *camera_direction * camera_distance;

    camera_transform.translation = camera_position;
    camera_transform.look_at(tps_camera.focus, Vec3::Y);
}
*/

pub(super) fn camera_orbit_and_follow(
    time: Res<Time>,
    mut mouse_motion_events: MessageReader<MouseMotion>,
    player_query: Query<
        (&Transform, Entity),
        (With<Player>, Without<TpsCamera>, Without<Dragon>),
    >,
    dragon_query: Query<&Transform, (With<Dragon>, Without<TpsCamera>, Without<Player>)>,
    settings: Res<GameSettings>,
    capture_lock: Res<crate::gameplay::CaptureInputLock>,
    mut camera_query: Query<
        (&mut Transform, &mut TpsCamera),
        (With<Camera3d>, Without<Player>, Without<Dragon>),
    >,
    spatial_query: SpatialQuery,
) {
    let Ok((player_transform, player_entity)) = player_query.single() else {
        return;
    };

    let Ok((mut camera_transform, mut tps_camera)) = camera_query.single_mut() else {
        return;
    };

    if tps_camera.cursor_lock_active {
        return;
    }

    let sensitivity = settings.sanitized_mouse_sensitivity();
    let mut mouse_delta = Vec2::ZERO;

    for event in mouse_motion_events.read() {
        mouse_delta += event.delta;
    }

    // キャプチャ中はユーザーのマウス視点入力だけを無効化する。
    // プレイヤー追従・衝突回避などの自動カメラ制御は止めない
    // （止めるとカメラがスポーン時のまま固定され、撮影が成立しない）。
    if !capture_lock.is_locked() {
        tps_camera.yaw -= mouse_delta.x * sensitivity;
        tps_camera.pitch -= mouse_delta.y * sensitivity;

        let max_pitch = 89.0_f32.to_radians();

        tps_camera.pitch = tps_camera.pitch.clamp(-max_pitch, max_pitch);
    }

    let dt = time.delta_secs();
    let player_focus = player_transform.translation + Vec3::Y * 1.5;
    let dragon = dragon_query.iter().min_by(|a, b| {
        let distance = |transform: &&Transform| {
            Vec2::new(
                transform.translation.x - player_transform.translation.x,
                transform.translation.z - player_transform.translation.z,
            )
            .length_squared()
        };
        distance(a).total_cmp(&distance(b))
    });
    let dragon_weight = dragon
        .map(|dragon| {
            let horizontal_distance = Vec2::new(
                dragon.translation.x - player_transform.translation.x,
                dragon.translation.z - player_transform.translation.z,
            )
            .length();
            dragon_camera_weight(horizontal_distance)
        })
        .unwrap_or(0.0);
    let target_radius = CAMERA_BASE_RADIUS + dragon_weight * DRAGON_CAMERA_MAX_EXTRA_RADIUS;
    let zoom_lerp = 1.0 - (-DRAGON_CAMERA_ZOOM_SMOOTHNESS * dt).exp();
    tps_camera.radius += (target_radius - tps_camera.radius) * zoom_lerp;

    let target_position = dragon.map_or(player_focus, |dragon| {
        player_focus.lerp(
            dragon.translation + Vec3::Y * 3.5,
            dragon_weight * 0.4,
        )
    });
    let focus_delta = target_position - tps_camera.focus;
    let horizontal_offset = Vec2::new(focus_delta.x, focus_delta.z).length();
    let horizontal_follow_speed = horizontal_follow_speed(
        horizontal_offset,
        tps_camera.radius,
        tps_camera.follow_smoothness,
    );
    let horizontal_lerp = 1.0 - (-horizontal_follow_speed * dt).exp();
    let vertical_lerp = (dt * tps_camera.follow_smoothness).min(1.0);

    tps_camera.focus.x += focus_delta.x * horizontal_lerp;
    tps_camera.focus.z += focus_delta.z * horizontal_lerp;
    tps_camera.focus.y += focus_delta.y * vertical_lerp;

    let rotation = Quat::from_euler(EulerRot::YXZ, tps_camera.yaw, tps_camera.pitch, 0.0);
    let desired_offset = rotation * Vec3::new(0.0, 0.0, tps_camera.radius);
    let desired_distance = desired_offset.length();
    let camera_direction = Dir3::new(desired_offset).unwrap_or(Dir3::Z);

    let hit = super::ray_debug::cast_ray(
        &spatial_query,
        tps_camera.focus,
        camera_direction,
        desired_distance,
        true,
        &SpatialQueryFilter::from_excluded_entities([player_entity]),
    );

    let camera_distance = hit
        .map(|hit| (hit.distance - 0.2).max(0.5))
        .unwrap_or(desired_distance);

    let camera_position = tps_camera.focus + *camera_direction * camera_distance;
    camera_transform.translation = camera_position;
    camera_transform.look_at(tps_camera.focus, Vec3::Y);
}

fn horizontal_follow_speed(offset: f32, radius: f32, follow_smoothness: f32) -> f32 {
    let slow_zone = (radius * 0.08).max(0.2);
    let fast_zone = (radius * 0.2).max(0.5);
    let progress = ((offset - slow_zone) / fast_zone).clamp(0.0, 1.0);
    let eased_progress = progress * progress * (3.0 - 2.0 * progress);
    follow_smoothness * (0.3 + eased_progress * 2.7)
}

fn dragon_camera_weight(distance: f32) -> f32 {
    let progress = ((DRAGON_CAMERA_END_DISTANCE - distance)
        / (DRAGON_CAMERA_END_DISTANCE - DRAGON_CAMERA_START_DISTANCE))
        .clamp(0.0, 1.0);
    progress * progress * (3.0 - 2.0 * progress)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_follow_speed_increases_smoothly_with_player_offset() {
        let slow_zone = (5.0_f32 * 0.08).max(0.2);
        let just_before = horizontal_follow_speed(slow_zone - 0.001, 5.0, 5.0);
        let at_boundary = horizontal_follow_speed(slow_zone, 5.0, 5.0);
        let just_after = horizontal_follow_speed(slow_zone + 0.001, 5.0, 5.0);

        assert!(just_before <= at_boundary);
        assert!(at_boundary <= just_after);
        assert!((just_after - at_boundary) < 0.001);
    }

    #[test]
    fn dragon_camera_zoom_and_focus_blend_smoothly_with_distance() {
        assert_eq!(dragon_camera_weight(DRAGON_CAMERA_END_DISTANCE), 0.0);
        assert_eq!(dragon_camera_weight(DRAGON_CAMERA_START_DISTANCE), 1.0);
        assert!(dragon_camera_weight(10.0) > dragon_camera_weight(14.0));

        let before_start = dragon_camera_weight(DRAGON_CAMERA_START_DISTANCE + 0.001);
        assert!((1.0 - before_start) < 0.001);
        let before_end = dragon_camera_weight(DRAGON_CAMERA_END_DISTANCE - 0.001);
        assert!(before_end < 0.001);
    }
}
