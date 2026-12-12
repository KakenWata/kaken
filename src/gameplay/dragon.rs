use super::*;

pub mod animation;
pub mod attack;
mod behavior;
pub mod presentation;
pub mod procedural_animation;
mod steering;
pub(crate) use behavior::{
    get_pattern_by_act, update_dragon_behavior, update_dragon_stagger,
};
pub(crate) use steering::{
    apply_dragon_steering, plan_dragon_steering, DragonSteerPlan,
};
pub use animation::{build_dragon_animations, dragon_animation};
pub use presentation::{
    DragonAmbience, PlaceholderAnimator, update_dragon_facing, update_dragon_idle_roars,
    update_placeholder_animator,
};
pub use procedural_animation::ensure_dragon_procedural_rig;

// ============================================================================
// ドラゴン攻撃の定数
// ============================================================================

pub const BREATH_TELEGRAPH_DURATION: f32 = 1.5;
pub const BREATH_ATTACK_DURATION: f32 = 2.0;
pub const BREATH_RECOVER_DURATION: f32 = 1.0;
pub const BREATH_COOLDOWN: f32 = 5.0;
pub const BREATH_DAMAGE: i32 = 30;
pub const BREATH_RANGE: f32 = 15.0;

pub const CHARGE_TELEGRAPH_DURATION: f32 = 1.0;
pub const CHARGE_ATTACK_DURATION: f32 = 1.5;
pub const CHARGE_RECOVER_DURATION: f32 = 2.0;
pub const CHARGE_COOLDOWN: f32 = 8.0;
pub const CHARGE_DAMAGE: i32 = 40;
pub const CHARGE_RANGE: f32 = 20.0;

pub const TAIL_SWEEP_TELEGRAPH_DURATION: f32 = 0.8;
pub const TAIL_SWEEP_ATTACK_DURATION: f32 = 1.0;
pub const TAIL_SWEEP_RECOVER_DURATION: f32 = 1.5;
pub const TAIL_SWEEP_COOLDOWN: f32 = 4.0;
pub const TAIL_SWEEP_DAMAGE: i32 = 25;
pub const TAIL_SWEEP_RANGE: f32 = 8.0;

/// 怯み（Stagger）の持続時間[秒]。この間ドラゴンは行動せず隙になる。
pub const STAGGER_DURATION: f32 = 0.9;
/// 被弾ごとに怯みへ移る確率。
pub const STAGGER_CHANCE: f32 = 0.35;
/// 怯み後の再発動クールダウン[秒]。
pub const STAGGER_COOLDOWN: f32 = 5.0;
/// 出現直後は怯まないようにする初期クールダウン[秒]。
pub const STAGGER_WARMUP: f32 = 3.0;

/// 激昂時（phase 3 = HP25%以下）のブレス拡散角[rad]。
/// この角度で左右にずれた弾を追加で吐く。
pub const BREATH_ENRAGE_SPREAD_ANGLE: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragonAct {
    Idle,
    Telegraph,
    Breath,
    Charge,
    TailSweep,
    Stagger,
    Recover,
}

// ============================================================================
// 攻撃パターン
// ============================================================================

#[derive(Clone, Debug)]
pub struct AttackPattern {
    pub name: &'static str,
    pub telegraph_duration: f32, // 予兆時間（秒）
    pub attack_duration: f32,    // 攻撃発生時間（秒）
    pub recover_duration: f32,   // 硬直時間（秒）
    pub cooldown: f32,           // クールダウン（秒）
    pub damage: i32,             // ダメージ量
    pub range: f32,              // 攻撃範囲
}

impl AttackPattern {
    pub fn breath() -> Self {
        Self {
            name: "Breath",
            telegraph_duration: BREATH_TELEGRAPH_DURATION,
            attack_duration: BREATH_ATTACK_DURATION,
            recover_duration: BREATH_RECOVER_DURATION,
            cooldown: BREATH_COOLDOWN,
            damage: BREATH_DAMAGE,
            range: BREATH_RANGE,
        }
    }

    pub fn charge() -> Self {
        Self {
            name: "Charge",
            telegraph_duration: CHARGE_TELEGRAPH_DURATION,
            attack_duration: CHARGE_ATTACK_DURATION,
            recover_duration: CHARGE_RECOVER_DURATION,
            cooldown: CHARGE_COOLDOWN,
            damage: CHARGE_DAMAGE,
            range: CHARGE_RANGE,
        }
    }

    pub fn tail_sweep() -> Self {
        Self {
            name: "TailSweep",
            telegraph_duration: TAIL_SWEEP_TELEGRAPH_DURATION,
            attack_duration: TAIL_SWEEP_ATTACK_DURATION,
            recover_duration: TAIL_SWEEP_RECOVER_DURATION,
            cooldown: TAIL_SWEEP_COOLDOWN,
            damage: TAIL_SWEEP_DAMAGE,
            range: TAIL_SWEEP_RANGE,
        }
    }
}

// ============================================================================
// DragonBehavior：状態機械
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DragonBehaviorState {
    #[default]
    Idle,
    Telegraph(DragonAct),
    Attack(DragonAct),
    Recover,
    Stagger,
}

#[derive(Component)]
pub struct DragonBehavior {
    pub state: DragonBehaviorState,
    pub state_timer: f32,
    pub cooldown_timer: f32,
    pub phase: u32, // 1: 通常, 2: HP50%以下, 3: HP25%以下
    pub attack_patterns: Vec<AttackPattern>,
    /// 直前フレームのHP。減少を検出して怯み（Stagger）を発生させる。
    pub last_hp: i32,
    /// 怯みの再発動クールダウン[秒]。
    pub stagger_cooldown: f32,
}

/// 1つのアクションにつき「テレグラフ」「攻撃の実体」を1回だけ出すためのフラグ。
///
/// [C1] の Behavior / Presentation 分離のための仲介役:
/// 挙動側（`update_dragon_behavior`）が状態遷移時に false にリセットし、
/// 表現・攻撃生成側（`attack::spawn_dragon_attacks`）が true に立てる。
/// これにより「アニメーションの無い現状」でも、
/// リギング後に RiggedAnimator へ差し替えても、この仕組みはそのまま使える。
#[derive(Component, Default)]
pub struct DragonActCues {
    /// この Telegraph で地面マーカー・予兆音を出したか。
    pub telegraph_done: bool,
    /// この Attack で攻撃エンティティ・攻撃音を出したか。
    pub attack_done: bool,
    /// Breath のテレグラフ開始時に固定した着弾位置。
    pub locked_target: Option<Vec3>,
}

impl Default for DragonBehavior {
    fn default() -> Self {
        Self {
            state: DragonBehaviorState::Idle,
            state_timer: 0.0,
            cooldown_timer: 0.0,
            phase: 1,
            attack_patterns: vec![
                AttackPattern::breath(),
                AttackPattern::charge(),
                AttackPattern::tail_sweep(),
            ],
            last_hp: 0,
            stagger_cooldown: STAGGER_WARMUP,
        }
    }
}
