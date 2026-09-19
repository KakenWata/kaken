use crate::AppState;


























































use bevy::prelude::*;
use bevy_third_person_camera::*;

// ---------------------------------------------------------------------------
// Camera Plugin & Configuration (powered by bevy_third_person_camera)
// ---------------------------------------------------------------------------

pub struct GameCameraPlugin;

impl Plugin for GameCameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ThirdPersonCameraPlugin)
            .add_systems(
                OnEnter(AppState::InGame),
                spawn_camera.after(super::scene::setup_game),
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
            cursor_lock_key: KeyCode::Space,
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
