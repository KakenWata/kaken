use bevy::prelude::*;
pub mod damage;

// Backward-compatibility re-exports for combat types.
pub use super::combat::{
    ATTACK_MAX_COOLDOWN, BREAK_GAUGE_DECAY_PER_SEC, BREAK_GAUGE_MAX, COMBAT_STAMINA_MAX,
    COMBAT_STAMINA_REGEN_DELAY, COMBAT_STAMINA_REGEN_PER_SEC, CombatState, DODGE_ACTIVE_SECS,
    DODGE_COOLDOWN_SECS, DODGE_COUNTER_DAMAGE_MULTIPLIER, DODGE_COUNTER_WINDOW_SECS,
    DODGE_IFRAME_SECS, DODGE_STAMINA_COST, DefenseResultKind, EXECUTION_DAMAGE_MULTIPLIER,
    INTERRUPT_BREAK_GAIN, JUST_DODGE_REACTOR_GAIN, JUST_DODGE_WINDOW_SECS, MAGIC_A_MAX_COOLDOWN,
    MAGIC_B_MAX_COOLDOWN, PARRY_BREAK_GAIN, PARRY_COOLDOWN_SECS, PARRY_COUNTER_DAMAGE_MULTIPLIER,
    PARRY_COUNTER_WINDOW_SECS, PARRY_DAMAGE_MULTIPLIER, PARRY_REACTOR_GAIN, PARRY_STAMINA_COST,
    PARRY_STAMINA_MAX, PARRY_STAMINA_REFUND, PARRY_STAMINA_REGEN_PER_SEC,
    PARRY_WHIFF_RECOVERY_SECS, PARRY_WINDOW_SECS, REACTOR_SKILL_COST, STAMINA_FLASH_SECS,
};

#[derive(Component)]
pub struct Character {
    pub hp: i32,
    pub max_hp: i32,
    pub skill_cooltimes_sec: Vec<f32>,
    pub skill_condition: SkillCondition,
    pub damage_detection_scale: Vec3,
    pub team: damage::Team,
    pub invincibility_timer: Timer,
    pub damage_detection_total: i32, // ダメージ検出へのヒットによる累計ダメージ。
    /// 最後に検出した攻撃のワールド座標。ダメージ数値の起点に使う。
    pub damage_detection_position: Option<Vec3>,
    /// 直近の攻撃元エンティティ（パリィ反射先の正確な特定用）。
    pub last_hit_source: Option<Entity>,
    /// パリィ反射ダメージが次の damage_detection で適用される予約フラグ。
    /// ダメージ数値を「パリィ」として強調表示するために使う。
    pub parry_reflect_pending: bool,

    // ---- パリィ（タイミング勝負） ----
    /// パリィ判定窓の残り秒。右クリックのタップで開き、
    /// 窓が開いている間に「パリィ可能」な攻撃が命中すると成功する。
    pub parry_window: f32,
    /// パリィの再入力クールダウン残り秒。
    pub parry_cooldown: f32,
    /// パリィ成功後の反撃窓の残り秒。この間の攻撃は威力上昇。
    pub parry_counter_timer: f32,
    /// JUST回避成功後の回避反撃窓の残り秒。この間の攻撃は威力上昇。
    pub dodge_counter_timer: f32,
    /// 反撃の強化初撃が準備済みか（パリィ/JUST回避成功で true、初撃発動で消費）。
    pub counter_strike_ready: bool,
    /// Accumulated damage contains an unparryable (red/blue) attack.
    /// Mixed hits fail the parry (safe side).
    pub pending_unparryable: bool,
    /// Unified combat stamina [0..COMBAT_STAMINA_MAX].
    /// Shared by parry and dodge rolls; Q/E skills remain cooldown-only.
    pub parry_stamina: f32,
    /// Delay before stamina regeneration resumes [seconds].
    pub parry_stamina_delay: f32,
    /// Remaining duration [seconds] of the "stamina depleted" flash feedback.
    pub stamina_flash_timer: f32,
    /// Recovery frames after a whiffed parry window [seconds].
    /// While > 0, attacks/dodges/skills/parries are locked out.
    pub parry_recovery: f32,
    /// Reactor gauge [0..∞). Successful parries/just-dodges charge it; spending
    /// REACTOR_SKILL_COST empowers the next skill cast (cooldown halved).
    pub reactor_gauge: f32,
    /// Break gauge [0..BREAK_GAUGE_MAX]. Parry reflects and blue interrupts fill it;
    /// a full gauge forces the dragon into a long Break/Execution window.
    /// Only meaningful on the dragon (player side stays 0).
    pub break_gauge: f32,
    /// Remaining duration [seconds] while the dragon is in Broken (Execution bonus) state.
    pub dragon_broken_timer: f32,

    /// Developer diagnostics counters.
    pub parry_success_count: u32,
    pub parry_fail_count: u32,
    pub just_dodge_success_count: u32,
    pub dodge_fail_count: u32,
    pub stamina_depleted_count: u32,

    /// World-space direction from the player toward the last damage
    /// source. Drives the screen-edge direction indicator; meaningful
    /// only on the player.
    pub last_damage_dir: Option<Vec3>,
    /// 背中に剣をしまっている状態か。
    /// スラッシュ攻撃はこのフラグが false のみ発動可能。
    pub sheathed_sword: bool,
    /// Remaining lifetime [seconds] of `last_damage_dir`.
    pub last_damage_dir_timer: f32,

    // Combat system fields
    pub combat_state: CombatState,
    pub attack_cooldown: f32,
    pub attack_max_cooldown: f32,
    pub combo_step: u8,
    pub combo_timer: f32,
    /// 攻撃中に通常攻撃ボタンが押されたか（次の振りへ繋げるバッファ）。
    /// ???????????????????0????????
    pub attack_input_buffer_remaining: f32,
    /// ??????????????????/HUD???
    pub attack_input_buffer_last_event: crate::gameplay::combat::AttackBufferEvent,
    /// 現在の連撃チェインで繰り出した攻撃の回数（新規クリックで1に戻る）。
    pub attack_chain_count: u8,
    pub magic_a_cooldown: f32,
    pub magic_a_max_cooldown: f32,
    pub magic_b_cooldown: f32,
    pub magic_b_max_cooldown: f32,
    pub sprint_cooldown: f32,
    pub dodge_cooldown: f32,
    pub dodge_direction: Option<Vec3>,
    /// Remaining dodge i-frame window [seconds] (just-dodge active
    /// time). Set on dodge start, ticks down in damage.rs; drives the
    /// HUD timing bar.
    pub dodge_timer: f32,
    /// 最後の防御判定結果（パリィ成功/空振り/不可攻撃/ジャスト回避/
    /// 通常回避/被弾）。デバッグHUD表示用に一定時間保持する。
    pub last_defense_result: Option<DefenseResultKind>,
    /// `last_defense_result` の残り表示秒。
    pub last_defense_timer: f32,
}

impl Character {
    pub fn new(
        hp: i32,
        max_hp: i32,
        _mp: i32,
        _max_mp: i32,
        skill_num: usize,
        damage_detection_scale: Vec3,
        team: damage::Team,
    ) -> Character {
        Character {
            hp,
            max_hp,
            skill_cooltimes_sec: vec![0.0; skill_num],
            skill_condition: SkillCondition {
                time: 0.0,
                skill_index: None,
            },
            damage_detection_scale,
            team,
            invincibility_timer: Timer::new(std::time::Duration::new(0, 0), TimerMode::Once),
            damage_detection_total: 0,
            damage_detection_position: None,
            last_hit_source: None,
            parry_reflect_pending: false,
            parry_window: 0.0,
            parry_cooldown: 0.0,
            parry_counter_timer: 0.0,
            dodge_counter_timer: 0.0,
            counter_strike_ready: false,
            pending_unparryable: false,
            parry_stamina: super::combat::COMBAT_STAMINA_MAX,
            parry_stamina_delay: 0.0,
            stamina_flash_timer: 0.0,
            parry_recovery: 0.0,
            reactor_gauge: 0.0,
            break_gauge: 0.0,
            dragon_broken_timer: 0.0,
            parry_success_count: 0,
            parry_fail_count: 0,
            just_dodge_success_count: 0,
            dodge_fail_count: 0,
            stamina_depleted_count: 0,
            last_damage_dir: None,
            last_damage_dir_timer: 0.0,
            sheathed_sword: false,

            // Combat system init
            combat_state: CombatState::Idle,
            attack_cooldown: 0.0,
            attack_max_cooldown: ATTACK_MAX_COOLDOWN,
            combo_step: 0,
            combo_timer: 0.0,
            attack_input_buffer_remaining: 0.0,
            attack_input_buffer_last_event: crate::gameplay::combat::AttackBufferEvent::None,
            attack_chain_count: 0,
            magic_a_cooldown: 0.0,
            magic_a_max_cooldown: MAGIC_A_MAX_COOLDOWN,
            magic_b_cooldown: 0.0,
            magic_b_max_cooldown: MAGIC_B_MAX_COOLDOWN,
            sprint_cooldown: 0.0,
            dodge_cooldown: 0.0,
            dodge_direction: None,
            dodge_timer: 0.0,
            last_defense_result: None,
            last_defense_timer: 0.0,
        }
    }
}

pub struct SkillCondition {
    pub time: f64,
    pub skill_index: Option<usize>,
}
