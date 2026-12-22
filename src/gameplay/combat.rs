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
/// Equivalent to Silver Palace's "press just before impact" window.
pub const PARRY_WINDOW_SECS: f32 = 0.22;
/// Re-input cooldown after a parry attempt (success or whiff) [seconds].
pub const PARRY_COOLDOWN_SECS: f32 = 0.9;
/// Counter-attack window after a successful parry [seconds].
/// Player attacks during this window deal bonus damage.
pub const PARRY_COUNTER_WINDOW_SECS: f32 = 2.5;
/// Player damage multiplier during the counter window.
pub const PARRY_COUNTER_DAMAGE_MULTIPLIER: f32 = 1.5;

// --- Anti-mash: stamina + whiff recovery ---------------------------------
/// Maximum parry stamina.
pub const PARRY_STAMINA_MAX: f32 = 100.0;
/// Stamina consumed by each parry attempt.
pub const PARRY_STAMINA_COST: f32 = 30.0;
/// Stamina regenerated per second once the recovery delay has passed.
pub const PARRY_STAMINA_REGEN_PER_SEC: f32 = 25.0;
/// Delay after spending stamina before regeneration resumes [seconds].
pub const PARRY_STAMINA_REGEN_DELAY: f32 = 0.9;
/// Brief recovery applied when a parry window expires unused (whiff).
/// During this time attacks, dodges, skills and new parries are locked out.
pub const PARRY_WHIFF_RECOVERY_SECS: f32 = 0.45;

// --- Reactor gauge (skill-charge reward) ----------------------------------
/// Reactor gauge gained on a successful parry.
pub const PARRY_REACTOR_GAIN: f32 = 20.0;
/// Reactor gauge required to empower the next skill cast.
pub const REACTOR_SKILL_COST: f32 = 30.0;
/// Cooldown multiplier applied to a skill cast empowered by the reactor.
pub const REACTOR_COOLDOWN_MULTIPLIER: f32 = 0.5;

/// Maximum value of the dragon break gauge.
pub const BREAK_GAUGE_MAX: f32 = 100.0;
/// Break gauge gained per successful parry reflect.
pub const PARRY_BREAK_GAIN: f32 = 34.0;
/// Break gauge decay per second (forces timely follow-up pressure).
pub const BREAK_GAUGE_DECAY_PER_SEC: f32 = 3.0;

/// Duration [seconds] the dodge roll keeps the player in
/// `CombatState::Dodging`, i.e. the just-dodge window. Matches the
/// roll clip length (~1.17s) rounded slightly conservative so the HUD
/// timing bar never overstates the active frames.
pub const DODGE_ACTIVE_SECS: f32 = 1.15;

/// Just-dodge recognition window [seconds]: an evaded hit counts as a
/// "just" dodge only when the roll started within this long before the
/// impact. The whole roll still evades damage; this window gates only
/// the bonus feedback (slow-mo, score, JUST DODGE popup).
pub const JUST_DODGE_WINDOW_SECS: f32 = 0.4;

/// Last defence judgement result, surfaced on the combat debug HUD.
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
        // A full bar allows three attempts (30 each) with 10 left over.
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
