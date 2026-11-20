use bevy::prelude::*;

use crate::gameplay::constants::PLAYER_COLLIDER_HALF_HEIGHT;

pub(crate) const ELEVATOR_START_VISUAL: &str = "elevator";
pub(crate) const ELEVATOR_END_VISUAL: &str = "goal";
pub(crate) const ELEVATOR_PLATFORM_COLLIDER: &str = "elevator";

pub(crate) const ELEVATOR_SPEED: f32 = 2.0;
pub(crate) const HEIGHT_OFFSET: f32 = 20.0;
pub(crate) const ACTIVATION_RADIUS: f32 = 8.0;
pub(crate) const ARRIVAL_DISTANCE: f32 = 0.25;
pub(crate) const GUIDE_PARTICLE_SPACING: f32 = 5.0;
pub(crate) const GUIDE_PARTICLE_MAX_COUNT: usize = 48;
pub(crate) const GUIDE_PARTICLE_RADIUS: f32 = 0.14;
pub(crate) const GUIDE_PARTICLE_GROUND_OFFSET: f32 = 0.65;
pub(crate) const GUIDE_DISMISS_DISTANCE: f32 = 2.8;
// The GLB elevator collider's highest local vertex is Y=1.0 and its Y scale is
// 0.101197585, so the walkable top is about 0.1012m above the transport origin.
// Keep this separate from the collider's lower skirt/shaft geometry.
pub(crate) const PLATFORM_TOP_OFFSET: f32 = 0.101197585;
pub(crate) const PLATFORM_RADIUS: f32 = 2.0;
pub(crate) const PLAYER_HALF_EXTENT: f32 = 0.3;
pub(crate) const PLAYER_HALF_HEIGHT: f32 = PLAYER_COLLIDER_HALF_HEIGHT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevatorPhase {
    Idle,
    Moving,
    Arrived,
}

#[derive(Resource, Default)]
pub struct ElevatorState {
    pub start: Option<Vec3>,
    pub destination: Option<Vec3>,
    pub platform: Option<Entity>,
    pub phase: Option<ElevatorPhase>,
    pub(crate) rider: Option<Entity>,
    pub(crate) last_platform_position: Option<Vec3>,
    pub(crate) init_complete: bool,
    pub(crate) missing_nodes_logged: bool,
    pub(crate) colliders_logged: bool,
    pub(crate) moving_log_timer: f32,
}

#[derive(Resource, Default)]
pub struct ElevatorGuideState {
    pub(crate) created: bool,
    pub(crate) dismissed: bool,
    pub(crate) mesh: Option<Handle<Mesh>>,
    pub(crate) material: Option<Handle<StandardMaterial>>,
}

#[derive(Resource, Default)]
pub struct ElevatorDestinationGuideState {
    pub(crate) created: bool,
    pub(crate) mesh: Option<Handle<Mesh>>,
    pub(crate) material: Option<Handle<StandardMaterial>>,
}

#[derive(Component)]
pub(crate) struct ElevatorGuideParticle;

#[derive(Component)]
pub(crate) struct ElevatorDestinationParticle {
    pub(crate) base_position: Vec3,
    pub(crate) phase: f32,
}

#[derive(Component)]
pub struct ElevatorTransport;

/// Marks the GLB collider mesh reparented onto the moving platform.
#[derive(Component)]
pub(crate) struct ElevatorPlatformCollider;

pub fn reset_elevator(
    mut state: ResMut<ElevatorState>,
    guide: Option<ResMut<ElevatorGuideState>>,
    dest_guide: Option<ResMut<ElevatorDestinationGuideState>>,
) {
    *state = ElevatorState::default();
    if let Some(mut guide) = guide {
        *guide = ElevatorGuideState::default();
    }
    if let Some(mut dest_guide) = dest_guide {
        *dest_guide = ElevatorDestinationGuideState::default();
    }
}
