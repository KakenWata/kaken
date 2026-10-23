use bevy::prelude::*;

// ============================================================================
// Gameplay Constants
// ============================================================================

// Movement Constants
pub const MOVE_SPEED: f32 = 8.0;
pub const DASH_SPEED: f32 = 14.0;
pub const JUMP_SPEED: f32 = 6.0;
pub const PLAYER_HEIGHT: f32 = 10.0;
pub const PITCH_MIN: f32 = -0.9;
pub const PITCH_MAX: f32 = 0.9;

// Asset Paths
pub const SKY_PMREM_EXR: &str = "sky/belfast_sunset_puresky_4k.exr";
pub const SKY_DOME_ROTATION: Vec3 = Vec3::new(
    std::f32::consts::FRAC_PI_6,
    std::f32::consts::FRAC_PI_6,
    -std::f32::consts::FRAC_PI_3,
);
pub const MAP_GLB: &str = "3d/map/mainMap.glb";
pub const MAP_COL_GLB: &str = "3d/map/mainMap_col.glb";
pub const DRAGON_GLTF: &str = "dragon/Dragon_Baked_Actions.glb";
pub const PLAYER_GLB: &str = "player/SiroinoSotai.glb"; // player.glb
pub const SWORD_GLB: &str = "3d/sword.glb";
pub const UI_FONT: &str = "fonts/Orbitron-VariableFont_wght.ttf";
pub const JP_FONT: &str = "fonts/NotoSansJP-VariableFont_wght.ttf";
