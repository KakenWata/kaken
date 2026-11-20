use bevy::prelude::*;

// ============================================================================
// Gameplay Constants
// ============================================================================

// Movement Constants
pub const MOVE_SPEED: f32 = 6.0;
pub const DASH_SPEED: f32 = 10.0;
pub const JUMP_SPEED: f32 = 6.0;
pub const PLAYER_HEIGHT: f32 = 2.0;
pub const PLAYER_COLLIDER_HALF_HEIGHT: f32 = 0.546;
pub const PLAYER_GROUND_PROBE_START: f32 = 0.1;
pub const PLAYER_GROUND_PROBE_DISTANCE: f32 = 0.4;
pub const MIN_GROUND_NORMAL_Y: f32 = 0.5;

/// When true, the shared ground probe in `ground_probe.rs` casts the downward
/// player ray once per frame for IK, animation, and footsteps. Set to `false`
/// to restore the original per-system raycasts.
pub const SHARED_GROUND_PROBE: bool = true;
pub const PITCH_MIN: f32 = -0.9;
pub const PITCH_MAX: f32 = 0.9;

pub fn player_ground_ray_origin(position: Vec3) -> Vec3 {
    position - Vec3::Y * (PLAYER_COLLIDER_HALF_HEIGHT - PLAYER_GROUND_PROBE_START)
}

// Asset Paths
pub const SKY_PMREM_EXR: &str = "sky/belfast_sunset_puresky_4k.exr";
pub const SKY_DOME_ROTATION: Vec3 = Vec3::new(
    std::f32::consts::FRAC_PI_6,
    std::f32::consts::FRAC_PI_6,
    -std::f32::consts::FRAC_PI_3,
);
pub const MAP_GLB: &str = "3d/map/mainMap.glb";
pub const MAP_COL_GLB: &str = "3d/map/mainMap.glb"; // mainMap_col.glb For Weight Reduction
pub const DRAGON_GLTF: &str = "dragon/dragon.glb";
pub const PLAYER_GLB: &str = "player/panime.glb"; // Siroino PC mesh with Mixamo-compatible animation targets.
pub const PLAYER_IDLE_ANIMATION_GLB: &str = "player/animations/converted/idle.glb";
pub const PLAYER_WALK_ANIMATION_GLB: &str = "player/animations/converted/walk.glb";
pub const PLAYER_SPRINT_ANIMATION_GLB: &str = "player/animations/converted/sprint.glb";
pub const PLAYER_SPRINT_LEFT_ANIMATION_GLB: &str = "player/animations/converted/sprint_left.glb";
pub const PLAYER_JOG_DIAGONAL_ANIMATION_GLB: &str = "player/animations/converted/jog_diagonal.glb";
pub const PLAYER_SIDE_STEP_ANIMATION_GLB: &str = "player/animations/converted/side_step.glb";
pub const PLAYER_JUMP_ANIMATION_GLB: &str = "player/animations/converted/jump.glb";
pub const PLAYER_ROLL_ANIMATION_GLB: &str = "player/animations/converted/roll.glb";
pub const PLAYER_GUARD_ANIMATION_GLB: &str = "player/animations/converted/guard.glb";
pub const PLAYER_CAST_ANIMATION_GLB: &str = "player/animations/converted/cast.glb";
pub const PLAYER_ANIMATION_GLBS: [&str; 10] = [
    PLAYER_IDLE_ANIMATION_GLB,
    PLAYER_WALK_ANIMATION_GLB,
    PLAYER_SPRINT_ANIMATION_GLB,
    PLAYER_SPRINT_LEFT_ANIMATION_GLB,
    PLAYER_JOG_DIAGONAL_ANIMATION_GLB,
    PLAYER_SIDE_STEP_ANIMATION_GLB,
    PLAYER_JUMP_ANIMATION_GLB,
    PLAYER_ROLL_ANIMATION_GLB,
    PLAYER_GUARD_ANIMATION_GLB,
    PLAYER_CAST_ANIMATION_GLB,
];
pub const SWORD_GLB: &str = "3d/sword.glb";
pub const UI_FONT: &str = "fonts/Orbitron-VariableFont_wght.ttf";
pub const JP_FONT: &str = "fonts/NotoSansJP-VariableFont_wght.ttf";
