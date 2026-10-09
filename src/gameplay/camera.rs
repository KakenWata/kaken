use crate::AppState;

use crate::gameplay::Player;
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;

use crate::menu::settings::GameSettings;

// ---------------------------------------------------------------------------
// Camera Plugin & Configuration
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
        app.add_systems(Update, camera_orbit_and_follow)
            .init_resource::<ScreenShake>()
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

/// Spawns the third-person camera entity with proper configuration.
fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        TpsCamera {
            focus: Vec3 {
                x: 0.0,
                y: 5.5,
                z: 5.0,
            },
            ..default()
        },
    ));
}
/// Despawns the third-person camera when exiting the game state.
fn despawn_camera(mut commands: Commands, cameras: Query<Entity, With<Camera3d>>) {
    for camera in cameras.iter() {
        commands.entity(camera).despawn();
    }
}

fn apply_screen_shake(
    time: Res<Time>,
    mut shake: ResMut<ScreenShake>,
    mut cameras: Query<&mut Transform, With<Camera3d>>,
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
#[derive(Component)]
pub struct TpsCamera {
    pub focus: Vec3,
    pub radius: f32,
    pub pitch: f32,
    pub yaw: f32,
    pub follow_smoothness: f32,
    pub cursor_lock_active: bool,
}
impl Default for TpsCamera {
    fn default() -> Self {
        Self {
            focus: Vec3::ZERO,
            radius: 10.0,
            pitch: 0.0,
            yaw: 0.0,
            follow_smoothness: 8.0,
            cursor_lock_active: false,
        }
    }
}

fn camera_orbit_and_follow(
    time: Res<Time>,
    mut mouse_motion_events: MessageReader<MouseMotion>,
    player_query: Query<&Transform, (With<Player>, Without<TpsCamera>)>,
    settings: Res<GameSettings>,
    mut camera_query: Query<(&mut Transform, &mut TpsCamera), With<Camera3d>>,
    // collider_query: Query<&Collider, With<RigitBody::Static>>,
) {
    let Ok(player_transform) = player_query.single() else {
        return;
    };
    let Ok((mut camera_transform, mut tps_camera)) = camera_query.single_mut() else {
        return;
    };
    if tps_camera.cursor_lock_active {
        return;
    };
    let sensitivity = settings.sanitized_mouse_sensitivity();

    let mut mouse_delta = Vec2::ZERO;
    for event in mouse_motion_events.read() {
        mouse_delta += event.delta;
    }

    tps_camera.yaw -= mouse_delta.x * sensitivity;
    tps_camera.pitch -= mouse_delta.y * sensitivity;

    let max_pitch = (89.0_f32).to_radians();
    tps_camera.pitch = tps_camera.pitch.clamp(-max_pitch, max_pitch);

    let target_position = player_transform.translation + Vec3::Y * 0.5;

    let lerp_factor = (time.delta_secs() * tps_camera.follow_smoothness).min(1.0);
    tps_camera.focus = tps_camera.focus.lerp(target_position, lerp_factor);

    let rotation = Quat::from_euler(EulerRot::YXZ, tps_camera.yaw, tps_camera.pitch, 0.0);

    // let raycast = RayCast3d::new(tps.camera.focus, Dir3A::new(rotation.to_scaled_axis()), tps_camera.radius);
    // for collider in collider_query {

    // }

    let camera_position = tps_camera.focus + rotation * Vec3::new(0.0, 0.0, tps_camera.radius);

    camera_transform.translation = camera_position;
    camera_transform.look_at(tps_camera.focus, Vec3::Y)
}
