use bevy::prelude::*;

// ============================================================================
// Gameplay Components
// ============================================================================

#[derive(Component)]
pub(crate) struct GameplayEntity;

#[derive(Component)]
pub struct Player;

#[derive(Component)]
pub struct LocalPlayer;

#[derive(Component)]
pub struct ThirdPersonCamera;

#[derive(Component)]
pub struct Dragon;

#[derive(Component)]
pub struct LookAngles {
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Resource, Default)]
pub struct PauseMenuState {
    pub open: bool,
}

#[derive(Component)]
pub struct PauseMenuRoot;

#[derive(Component)]
pub struct PauseResumeButton;

#[derive(Component)]
pub struct PauseQuitButton;

#[derive(Component)]
pub struct PauseHomeButton;

#[derive(Component)]
pub struct PauseSettingsButton;

#[derive(Component)]
pub struct PauseBackButton;

#[derive(Component)]
pub struct PauseSettingsRoot;
