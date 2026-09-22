use bevy::prelude::*;

// ============================================================================
// Combat Constants
// ============================================================================

pub const ATTACK_MAX_COOLDOWN: f32 = 0.5;
pub const MAGIC_A_MAX_COOLDOWN: f32 = 3.0;
pub const MAGIC_B_MAX_COOLDOWN: f32 = 5.0;
pub const GUARD_MAX_COOLDOWN: f32 = 0.0;
pub const SPRINT_MAX_COOLDOWN: f32 = 0.0;
pub const DODGE_MAX_COOLDOWN: f32 = 1.0;
pub const PARRY_DAMAGE_MULTIPLIER: f32 = 1.0;

pub const GUARD_LEVEL1_REDUCTION: f32 = 0.2;
pub const GUARD_LEVEL2_REDUCTION: f32 = 0.5;
pub const GUARD_LEVEL3_REDUCTION: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatState {
    Idle,
    Attacking,
    Guarding,
    Dodging,
    CastingSkillA,
    CastingSkillB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardLevel {
    None,
    Level1, // 20% damage reduction
    Level2, // 50% damage reduction
    Level3, // 100% damage reduction
}

pub fn calculate_guard_damage_reduction(guard_level: GuardLevel) -> f32 {
    match guard_level {
        GuardLevel::None => 0.0,
        GuardLevel::Level1 => GUARD_LEVEL1_REDUCTION,
        GuardLevel::Level2 => GUARD_LEVEL2_REDUCTION,
        GuardLevel::Level3 => GUARD_LEVEL3_REDUCTION,
    }
}
