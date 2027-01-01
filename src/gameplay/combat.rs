// ============================================================================
// Feature toggles (Silver Palace combat rework)
// ============================================================================
/// 白銀の城準拠の戦闘改修全体トグル（false で旧挙動へ戻せる）。
pub const SILVER_PALACE_COMBAT_REWORK: bool = true;
/// JUST回避後の回避反撃（Dodge Counter）を有効化するか。
pub const ENABLE_DODGE_COUNTER: bool = true;
/// JUST回避成功時に完全停止ではなくスローモーションを使うか。
pub const ENABLE_SLOWMO_ON_JUST_DODGE: bool = true;
/// ドラゴン Phase 2/3 で2段連撃チェーンを有効化するか。
pub const ENABLE_DRAGON_COMBO_CHAINS: bool = true;
/// 攻撃・スキル中からのパリィ／回避キャンセルを許可するか。
pub const ENABLE_PARRY_CANCEL: bool = true;
/// ブレイク状態のドラゴンへの致命（Execution）ダメージ倍率を有効化するか。
pub const ENABLE_EXECUTION_BONUS: bool = true;

// ============================================================================
// Combat constants (English comments per project convention for new code)
// ============================================================================

pub const ATTACK_MAX_COOLDOWN: f32 = 0.5;
pub const MAGIC_A_MAX_COOLDOWN: f32 = 3.0;
pub const MAGIC_B_MAX_COOLDOWN: f32 = 5.0;
pub const PARRY_DAMAGE_MULTIPLIER: f32 = 1.0;

/// Attack movement speed multiplier. The swing animation gets the
/// player's full attention, so movement is nearly frozen (the lunge is
/// handled by root motion).
pub const ATTACK_MOVE_SPEED_MULTIPLIER: f32 = 0.0;

/// Skill-cast movement speed multiplier. Players may move while
/// casting as long as the pose is not broken.
pub const CAST_MOVE_SPEED_MULTIPLIER: f32 = 0.6;

// ============================================================================
// Parry (Silver Palace style timing-based defense)
// ============================================================================
// Right Mouse Button is bound STRICTLY to the parry action via a
// `just_pressed` edge trigger. There is no hold-to-guard and no
// passive block: holding R_Click does nothing after the first frame.
/// Length of the parry judgement window [seconds].
/// A slightly wider window lets the player react to the parry audio cue.
pub const PARRY_WINDOW_SECS: f32 = 0.30;

/// ???????????????[?]?
/// 120-180ms???????????????????????????
pub const ATTACK_INPUT_BUFFER_SECS: f32 = 0.16;
/// Re-input cooldown after a parry attempt (success or whiff) [seconds].
pub const PARRY_COOLDOWN_SECS: f32 = 0.72;
/// Counter-attack window after a successful parry [seconds].
/// Player attacks during this window deal bonus damage.
pub const PARRY_COUNTER_WINDOW_SECS: f32 = 2.5;
/// Player damage multiplier during the parry counter window.
pub const PARRY_COUNTER_DAMAGE_MULTIPLIER: f32 = 1.6;
/// Player damage multiplier during the dodge counter window.
pub const DODGE_COUNTER_DAMAGE_MULTIPLIER: f32 = 1.4;
/// Counter-attack window after a successful JUST dodge [seconds].
pub const DODGE_COUNTER_WINDOW_SECS: f32 = 2.0;
/// Fraction of attack animation progress after which parry/dodge cancel is allowed.
pub const ATTACK_PARRY_CANCEL_PROGRESS: f32 = 0.30;
/// Seconds into a skill cast after which parry/dodge cancel is allowed.
pub const SKILL_PARRY_CANCEL_SECS: f32 = 0.35;

// --- Unified combat stamina (parry + dodge; Q/E skills stay cooldown-only) -
/// Maximum unified combat stamina.
pub const COMBAT_STAMINA_MAX: f32 = 100.0;
/// Alias kept for compatibility with existing modules/tests.
pub const PARRY_STAMINA_MAX: f32 = COMBAT_STAMINA_MAX;
/// Stamina consumed by each parry attempt.
pub const PARRY_STAMINA_COST: f32 = 28.0;
/// Stamina consumed by each dodge roll.
pub const DODGE_STAMINA_COST: f32 = 25.0;
/// Stamina refunded on a successful parry (rewards clean reads on chains).
pub const PARRY_STAMINA_REFUND: f32 = 14.0;
/// Stamina regenerated per second once the recovery delay has passed.
pub const COMBAT_STAMINA_REGEN_PER_SEC: f32 = 28.0;
/// Alias kept for compatibility with existing modules/tests.
pub const PARRY_STAMINA_REGEN_PER_SEC: f32 = COMBAT_STAMINA_REGEN_PER_SEC;
/// Delay after spending stamina before regeneration resumes [seconds].
pub const COMBAT_STAMINA_REGEN_DELAY: f32 = 0.8;
/// Alias kept for compatibility with existing modules/tests.
pub const PARRY_STAMINA_REGEN_DELAY: f32 = COMBAT_STAMINA_REGEN_DELAY;
/// Brief recovery applied when a parry window expires unused (whiff).
/// During this time attacks, dodges, skills and new parries are locked out.
pub const PARRY_WHIFF_RECOVERY_SECS: f32 = 0.45;
/// Duration of stamina-depleted flash feedback [seconds].
pub const STAMINA_FLASH_SECS: f32 = 0.45;

// --- Reactor gauge (skill-charge reward) ----------------------------------
/// Reactor gauge gained on a successful parry.
pub const PARRY_REACTOR_GAIN: f32 = 20.0;
/// Reactor gauge gained on a successful JUST dodge.
pub const JUST_DODGE_REACTOR_GAIN: f32 = 12.0;
/// Reactor gauge required to empower the next skill cast.
pub const REACTOR_SKILL_COST: f32 = 30.0;
/// Cooldown multiplier applied to a skill cast empowered by the reactor.
pub const REACTOR_COOLDOWN_MULTIPLIER: f32 = 0.5;

/// Maximum value of the dragon break gauge.
pub const BREAK_GAUGE_MAX: f32 = 100.0;
/// Break gauge gained per successful parry reflect.
pub const PARRY_BREAK_GAIN: f32 = 34.0;
/// Break gauge gained when interrupting a blue telegraph attack.
pub const INTERRUPT_BREAK_GAIN: f32 = 15.0;
/// Break gauge decay per second (forces timely follow-up pressure).
pub const BREAK_GAUGE_DECAY_PER_SEC: f32 = 3.0;
/// Damage multiplier applied to a dragon while it is in the broken state.
pub const EXECUTION_DAMAGE_MULTIPLIER: f32 = 1.5;

/// Duration [seconds] the dodge roll keeps the player in
/// `CombatState::Dodging`. Matches the roll clip length (~1.17s).
pub const DODGE_ACTIVE_SECS: f32 = 1.15;
/// Re-input cooldown for dodge rolls [seconds].
pub const DODGE_COOLDOWN_SECS: f32 = 0.55;
/// Invulnerability frame duration from the start of a dodge roll [seconds].
/// Avoids granting full-clip invincibility while staying responsive.
pub const DODGE_IFRAME_SECS: f32 = 0.45;

/// Just-dodge recognition window [seconds]: an evaded hit counts as a
/// "just" dodge only when the roll started within this long before the
/// impact.
pub const JUST_DODGE_WINDOW_SECS: f32 = 0.25;

/// Last defence judgement result, surfaced on the combat debug HUD.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AttackBufferEvent {
    #[default]
    None,
    Buffered,
    Consumed,
    Expired,
    Canceled,
    Replaced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefenseResultKind {
    /// Parry window overlapped a parryable hit.
    ParrySuccess,
    /// Parry window expired without a successful deflect.
    ParryWhiff,
    /// An unparryable (red/blue) attack landed while the window was open.
    ParryBlocked,
    /// Attack evaded during the fresh part of the roll.
    JustDodge,
    /// Attack evaded later in the roll (no just-dodge bonus).
    Dodge,
    /// Action rejected because unified combat stamina was insufficient.
    StaminaDepleted,
    /// Player interrupted a blue-telegraph attack.
    InterruptSuccess,
    /// Dragon break gauge reached full and triggered Break/Execution window.
    BreakTriggered,
    /// Counter-boosted hit landed after Parry or JUST Dodge.
    CounterHit,
    /// Player took damage.
    Hurt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatState {
    Idle,
    Attacking,
    Dodging,
    CastingSkillA,
    CastingSkillB,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parry_stamina_budget_allows_limited_attempts() {
        // A full bar (100) allows three parry attempts (28 each) with 16 left over.
        let mut stamina = PARRY_STAMINA_MAX;
        let mut attempts = 0;
        while stamina >= PARRY_STAMINA_COST {
            stamina -= PARRY_STAMINA_COST;
            attempts += 1;
        }
        assert_eq!(attempts, 3);
        assert!(stamina < PARRY_STAMINA_COST);
    }

    #[test]
    fn dodge_stamina_budget_allows_four_rolls() {
        let mut stamina = COMBAT_STAMINA_MAX;
        let mut dodges = 0;
        while stamina >= DODGE_STAMINA_COST {
            stamina -= DODGE_STAMINA_COST;
            dodges += 1;
        }
        assert_eq!(dodges, 4);
        assert_eq!(stamina, 0.0);
    }

    #[test]
    fn parry_refund_stays_below_cost() {
        assert!(PARRY_STAMINA_REFUND > 0.0);
        assert!(PARRY_STAMINA_REFUND < PARRY_STAMINA_COST);
    }

    #[test]
    fn break_gauge_requires_multiple_parries() {
        // Three parries (34 each) are needed to fill the 100 gauge.
        let mut gauge = 0.0;
        let mut parries = 0;
        while gauge < BREAK_GAUGE_MAX {
            gauge = (gauge + PARRY_BREAK_GAIN).min(BREAK_GAUGE_MAX);
            parries += 1;
        }
        assert_eq!(parries, 3);
    }
}
