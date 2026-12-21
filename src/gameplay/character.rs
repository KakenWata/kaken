use bevy::prelude::*;
pub mod damage;

// 後方互換のため戦闘型を再エクスポート
pub use super::combat::{
    ATTACK_MAX_COOLDOWN, CombatState, GuardLevel, MAGIC_A_MAX_COOLDOWN, MAGIC_B_MAX_COOLDOWN,
    PARRY_DAMAGE_MULTIPLIER, calculate_guard_damage_reduction,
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
    /// パリィ反射ダメージが次の damage_detection で適用される予約フラグ。
    /// ダメージ数値を「パリィ」として強調表示するために使う。
    pub parry_reflect_pending: bool,

    // 戦闘システム用フィールド
    pub combat_state: CombatState,
    pub guard_level: GuardLevel,
    pub guard_charge_time: f32,
    pub attack_cooldown: f32,
    pub attack_max_cooldown: f32,
    pub combo_step: u8,
    pub combo_timer: f32,
    /// 攻撃中に通常攻撃ボタンが押されたか（次の振りへ繋げるバッファ）。
    pub attack_input_buffered: bool,
    /// 現在の連撃チェインで繰り出した攻撃の回数（新規クリックで1に戻る）。
    pub attack_chain_count: u8,
    pub magic_a_cooldown: f32,
    pub magic_a_max_cooldown: f32,
    pub magic_b_cooldown: f32,
    pub magic_b_max_cooldown: f32,
    pub guard_cooldown: f32,
    pub sprint_cooldown: f32,
    pub dodge_cooldown: f32,
    pub dodge_direction: Option<Vec3>,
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
            parry_reflect_pending: false,

            // 戦闘システムの初期化
            combat_state: CombatState::Idle,
            guard_level: GuardLevel::None,
            guard_charge_time: 0.0,
            attack_cooldown: 0.0,
            attack_max_cooldown: ATTACK_MAX_COOLDOWN,
            combo_step: 0,
            combo_timer: 0.0,
            attack_input_buffered: false,
            attack_chain_count: 0,
            magic_a_cooldown: 0.0,
            magic_a_max_cooldown: MAGIC_A_MAX_COOLDOWN,
            magic_b_cooldown: 0.0,
            magic_b_max_cooldown: MAGIC_B_MAX_COOLDOWN,
            guard_cooldown: 0.0,
            sprint_cooldown: 0.0,
            dodge_cooldown: 0.0,
            dodge_direction: None,
        }
    }
}

pub struct SkillCondition {
    pub time: f64,
    pub skill_index: Option<usize>,
}
