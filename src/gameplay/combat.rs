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

/// Returns the guard level reached at the given charge time.
pub fn guard_level_for_charge(charge_time: f32) -> GuardLevel {
    if charge_time < 0.5 {
        GuardLevel::None
    } else if charge_time < 1.0 {
        GuardLevel::Level1
    } else if charge_time < 2.0 {
        GuardLevel::Level2
    } else {
        GuardLevel::Level3
    }
}

pub fn calculate_guard_damage_reduction(guard_level: GuardLevel) -> f32 {
    match guard_level {
        GuardLevel::None => 0.0,
        GuardLevel::Level1 => GUARD_LEVEL1_REDUCTION,
        GuardLevel::Level2 => GUARD_LEVEL2_REDUCTION,
        GuardLevel::Level3 => GUARD_LEVEL3_REDUCTION,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_charge_advances_at_expected_thresholds() {
        assert_eq!(guard_level_for_charge(0.0), GuardLevel::None);
        assert_eq!(guard_level_for_charge(0.499), GuardLevel::None);
        assert_eq!(guard_level_for_charge(0.5), GuardLevel::Level1);
        assert_eq!(guard_level_for_charge(1.0), GuardLevel::Level2);
        assert_eq!(guard_level_for_charge(2.0), GuardLevel::Level3);
    }

    #[test]
    fn guard_levels_reduce_damage_by_their_configured_amount() {
        assert_eq!(calculate_guard_damage_reduction(GuardLevel::None), 0.0);
        assert_eq!(calculate_guard_damage_reduction(GuardLevel::Level1), 0.2);
        assert_eq!(calculate_guard_damage_reduction(GuardLevel::Level2), 0.5);
        assert_eq!(calculate_guard_damage_reduction(GuardLevel::Level3), 1.0);
    }
}
