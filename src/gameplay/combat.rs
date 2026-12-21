// ============================================================================
// 戦闘定数
// ============================================================================

pub const ATTACK_MAX_COOLDOWN: f32 = 0.5;
pub const MAGIC_A_MAX_COOLDOWN: f32 = 3.0;
pub const MAGIC_B_MAX_COOLDOWN: f32 = 5.0;
pub const PARRY_DAMAGE_MULTIPLIER: f32 = 1.0;

pub const GUARD_LEVEL1_REDUCTION: f32 = 0.2;
pub const GUARD_LEVEL2_REDUCTION: f32 = 0.5;
pub const GUARD_LEVEL3_REDUCTION: f32 = 1.0;

/// ガード中の移動速度倍率。盾を構えている間はゆっくりしか動けない。
pub const GUARD_MOVE_SPEED_MULTIPLIER: f32 = 0.55;

/// 攻撃中の移動速度倍率。スイングアニメーションに専念するため
/// ほぼ停止する（踏み込みは root_motion のリュージが担当）。
/// 0.0 で完全に静止、微小なドリフトを許すなら 0.1〜0.3 程度。
pub const ATTACK_MOVE_SPEED_MULTIPLIER: f32 = 0.0;

/// スキル詠唱中の移動速度倍率。
/// 移動しながらスキルを発動できるようにするため、詠唱ポーズを
/// 崩さない程度に通常より少し遅い速度で動ける。
pub const CAST_MOVE_SPEED_MULTIPLIER: f32 = 0.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatState {
    Idle,
    Attacking,
    Guarding,
    Dodging,
    CastingSkillA,
    CastingSkillB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GuardLevel {
    None,
    Level1, // ダメージ20%軽減
    Level2, // ダメージ50%軽減
    Level3, // ダメージ100%軽減
}

/// 指定したチャージ時間で到達するガードレベルを返す。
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
