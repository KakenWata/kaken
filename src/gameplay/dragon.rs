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

pub const BITE_TELEGRAPH_DURATION: f32 = 0.55;
pub const BITE_ATTACK_DURATION: f32 = 0.45;
pub const BITE_RECOVER_DURATION: f32 = 1.3;
pub const BITE_COOLDOWN: f32 = 5.0;
pub const BITE_DAMAGE: i32 = 35;
/// Bite が選択されるプレイヤーとの最大距離。
/// 遠い時は絶対に選ばれない（近づいてきた時だけ差し込まれる近接技）。
/// 実効射程（attack::BITE_REACH + attack::BITE_HIT_RADIUS）と一致させ、
/// 「選ばれたのに必ず空振りする」距離帯を作らない。
pub const BITE_SELECT_RANGE: f32 = attack::BITE_REACH + attack::BITE_HIT_RADIUS;

// 急降下（Swoop）：テレグラフ後にドラゴンが宙を弧を描いて飛び、
// ロック地点の上空から地面へ叩きつける。着地位置はプレイヤーへ
// 最大 SWOOP_TRAVEL まで近づくため「近づいてくる」圧迫感がある。
pub const SWOOP_TELEGRAPH_DURATION: f32 = 0.9;
pub const SWOOP_ATTACK_DURATION: f32 = 1.1;
pub const SWOOP_RECOVER_DURATION: f32 = 1.8;
pub const SWOOP_COOLDOWN: f32 = 7.0;
pub const SWOOP_DAMAGE: i32 = 45;
/// 着地判定の半径。
pub const SWOOP_HIT_RADIUS: f32 = 4.0;
/// ロック地点へ水平に進める最大距離。
pub const SWOOP_TRAVEL: f32 = 10.0;
/// 弧の高さ（原点の上昇量[m]）。この分だけ一時的に足が地面から離れる。
pub const SWOOP_ARC_HEIGHT: f32 = 6.0;
/// 着地ダメージを与え始める進行度（0.0〜1.0）。
pub const SWOOP_SLAM_PROGRESS: f32 = 0.7;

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
    /// 近接の噛みつき。テレグラフが短く、ガード/回避の判断を迫る。
    Bite,
    /// 急降下。宙を弧を描いて飛び、ロック地点へ着地する接近技。
    Swoop,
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

    pub fn bite() -> Self {
        Self {
            name: "Bite",
            telegraph_duration: BITE_TELEGRAPH_DURATION,
            attack_duration: BITE_ATTACK_DURATION,
            recover_duration: BITE_RECOVER_DURATION,
            cooldown: BITE_COOLDOWN,
            damage: BITE_DAMAGE,
            range: BITE_SELECT_RANGE,
        }
    }

    pub fn swoop() -> Self {
        Self {
            name: "Swoop",
            telegraph_duration: SWOOP_TELEGRAPH_DURATION,
            attack_duration: SWOOP_ATTACK_DURATION,
            recover_duration: SWOOP_RECOVER_DURATION,
            cooldown: SWOOP_COOLDOWN,
            damage: SWOOP_DAMAGE,
            range: SWOOP_TRAVEL,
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
    /// テレグラフ開始時点で固定した対象位置。
    /// 全アクション共通: 攻撃の照準・予兆マーカー・正面追従はこの値を使い、
    /// プレイヤーがテレグラフ中に動いても誘導しない（回避可能性の担保）。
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
                AttackPattern::bite(),
                AttackPattern::swoop(),
            ],
            last_hp: 0,
            stagger_cooldown: STAGGER_WARMUP,
        }
    }
}
