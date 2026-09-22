use crate::AppState;

use bevy::prelude::*;
use bevy_third_person_camera::*;

// ---------------------------------------------------------------------------
// Camera Plugin & Configuration (powered by bevy_third_person_camera)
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
        app.add_plugins(ThirdPersonCameraPlugin)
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
        ThirdPersonCamera {
            offset_enabled: true,
            offset: Offset::new(1.1, 1.25),
            cursor_lock_toggle_enabled: true,
            cursor_lock_active: true,
            cursor_lock_key: KeyCode::Tab, // Changed from Space to avoid conflict with jump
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
