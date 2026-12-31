use super::*;

pub mod animation;
pub mod attack;
mod behavior;
pub mod crystal;
pub mod origin_glow;
pub mod presentation;
pub mod procedural_animation;
mod steering;
pub use animation::{build_dragon_animations, dragon_animation};
pub(crate) use behavior::{get_pattern_by_act, update_dragon_behavior, update_dragon_stagger};
pub use presentation::{
    DragonAmbience, PlaceholderAnimator, update_dragon_facing, update_dragon_idle_roars,
    update_placeholder_animator,
};
pub(crate) use presentation::{
    apply_dragon_skinned_mesh_clearance, ensure_dragon_skinned_mesh_bounds,
    probe_dragon_skinned_mesh_clearance,
};
pub use procedural_animation::ensure_dragon_procedural_rig;
pub(crate) use steering::{
    DragonFlightCeiling, DragonSteerPlan, apply_dragon_steering, plan_dragon_steering,
};

// ============================================================================
// ドラゴン攻撃の定数
// ============================================================================

pub const BREATH_TELEGRAPH_DURATION: f32 = 1.5;
pub const BREATH_ATTACK_DURATION: f32 = 2.0;
pub const BREATH_RECOVER_DURATION: f32 = 1.0;
pub const BREATH_COOLDOWN: f32 = 5.0;
pub const BREATH_DAMAGE: i32 = 30;
/// ブレス炎弾の最大飛距離[m]。広い闘技場の端まで届くよう長めに取る。
pub const BREATH_RANGE: f32 = 30.0;
/// ブレスの発射遅延[秒]。頭が着弾地点へ向ききるプロシージャル
/// クリップの時間に合わせ、Attack 開始からこの時間後に火球を放つ。
/// 「頭が完全に照準へ向いた瞬間に放つ」ための同期値。
pub const BREATH_FIRE_DELAY: f32 = 0.5;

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
/// 急降下の上昇量（開始原点からの高さ[m]）。この分だけ一時的に
/// 足が地面から離れてから、目標地点へ向けて急降下する。
pub const SWOOP_CLIMB_HEIGHT: f32 = 6.0;
/// 急降下の時間軸（attack_duration に対する進行度）。
/// 上昇→ピッチ→直線急降下→着地後の体勢戻しの順で進む。
pub const SWOOP_CLIMB_END: f32 = 0.22;
pub const SWOOP_PITCH_END: f32 = 0.38;
pub const SWOOP_LAND_END: f32 = 0.85;

/// ドラゴンが飛行中に到達できる最高高度（着地位置の地面からの高さ[m]）。
/// `DragonFlightCeiling` リソースとして spawn 時に設定され、
/// `apply_dragon_steering` が毎フレーム上限を適用する。
/// これより上（例：プロップの上面を地面と誤認した上昇、
/// 出現シーケンス中の高所など）には行けない。
pub const DRAGON_MAX_FLIGHT_HEIGHT: f32 = 12.0;
/// 着地ダメージを与え始める進行度（0.0〜1.0）。着地完了に合わせる。
pub const SWOOP_SLAM_PROGRESS: f32 = SWOOP_LAND_END;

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

/// Telegraph color classification (Silver Palace color language).
///
/// * `Parryable`      — yellow: clear windup + synced glint; R_Click parry works.
/// * `Unparryable`    — red: heavy/grab attacks; only dodge/just-evade works.
/// * `Interruptible`  — blue: taking a hit during the telegraph staggers
///   the dragon before the attack is released.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TelegraphKind {
    Parryable,
    Unparryable,
    Interruptible,
}

impl DragonAct {
    /// Silver Palace attack attribute: parryable (yellow telegraph)?
    /// Only the close-range swings (Bite/TailSweep) are parryable.
    pub fn is_parryable(self) -> bool {
        matches!(self, DragonAct::Bite | DragonAct::TailSweep)
    }

    /// Blue telegraph: the attack can be interrupted by a hit landed
    /// during its telegraph phase.
    pub fn is_interruptible(self) -> bool {
        matches!(self, DragonAct::Breath | DragonAct::Charge)
    }

    /// Telegraph color classification for this act.
    /// Non-attack states map to `Unparryable` (never displayed anyway).
    pub fn telegraph_kind(self) -> TelegraphKind {
        match self {
            DragonAct::Bite | DragonAct::TailSweep => TelegraphKind::Parryable,
            DragonAct::Breath | DragonAct::Charge => TelegraphKind::Interruptible,
            _ => TelegraphKind::Unparryable,
        }
    }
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

/// 地上技が終わってから再び飛び立つまでの余韻時間[秒]。
/// テレグラフ開始時に「テレグラフ〜回復の全工程＋この時間」分だけ
/// `grounded_timer` を積むため、回復中と直後の待機中も地上に留まり、
/// プレイヤーが反撃する隙になる。0 にすると着地時間は従来通り最小。
pub const DRAGON_GROUNDED_DWELL: f32 = 2.5;

/// このドラゴン固有の立ち回り調整値。スポーン時に個体ごとに変更できる。
#[derive(Clone, Debug)]
pub struct DragonBehaviorProfile {
    pub preferred_min_distance: f32,
    pub preferred_max_distance: f32,
    pub approach_speed: f32,
    pub orbit_speed: f32,
    pub retreat_speed: f32,
    pub orbit_turn_period: f32,
    pub orbit_inward_bias: f32,
    pub orbit_inward_variation: f32,
    pub preferred_flight_height: f32,
    pub flight_height_bob: f32,
    pub grounded_dwell: f32,
    pub ground_attack_bias: f32,
    pub aerial_attack_bias: f32,
    pub moving_player_speed_threshold: f32,
    pub obstacle_probe_distance: f32,
    pub obstacle_probe_half_angle: f32,
    pub arena_edge_lookahead: f32,
    pub phase_aggression: [f32; 3],
    /// 待機・移動中の旋回速度[rad/s]。緩やかな自然な方向変化に使う。
    pub turn_speed: f32,
    /// テレグラフ・攻撃中の旋回速度[rad/s]。的確な攻撃照準に使う。
    pub turn_speed_combat: f32,
    /// 回復・怯み中の旋回速度[rad/s]。急な方向転換を避ける。
    pub turn_speed_recover: f32,
}

impl Default for DragonBehaviorProfile {
    fn default() -> Self {
        Self {
            preferred_min_distance: 4.0,
            preferred_max_distance: 7.5,
            approach_speed: 7.0,
            orbit_speed: 2.6,
            retreat_speed: 3.2,
            orbit_turn_period: 10.0,
            orbit_inward_bias: 0.25,
            orbit_inward_variation: 0.2,
            preferred_flight_height: 5.0,
            flight_height_bob: 0.8,
            grounded_dwell: DRAGON_GROUNDED_DWELL,
            ground_attack_bias: 1.0,
            aerial_attack_bias: 1.0,
            moving_player_speed_threshold: 5.6,
            obstacle_probe_distance: 3.0,
            obstacle_probe_half_angle: 0.7,
            arena_edge_lookahead: 6.0,
            phase_aggression: [1.0, 1.15, 1.3],
            // 状態別旋回速度。
            // Idle/Recover は緩やかに、Telegraph/Attack は素早く照準、
            // Stagger/Recover 末期は不必要な急旋転を避ける。
            turn_speed: 2.0,
            turn_speed_combat: 3.5,
            turn_speed_recover: 1.5,
        }
    }
}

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
    /// 最近使った技（最新順）。連続同技を避ける選択重みに使う。
    pub recent_acts: [Option<DragonAct>; 2],
    /// 個体ごとに調整可能な距離・飛行・攻撃性プロファイル。
    pub profile: DragonBehaviorProfile,
    /// 直前フレームのHP。減少を検出して怯み（Stagger）を発生させる。
    pub last_hp: i32,
    /// 怯みの再発動クールダウン[秒]。
    pub stagger_cooldown: f32,
    /// 地上に留まるべき残り時間[秒]。
    /// 地上技のテレグラフ開始時に全工程分＋`DRAGON_GROUNDED_DWELL` を積み、
    /// 毎フレーム減算する。残っている間は Idle/Recover でも接地を維持する
    /// （steering.rs の高度目標が参照）。ブレス選択時は 0。
    pub grounded_timer: f32,
    /// 軌道周回の位相タイマー[秒]。
    /// `time.elapsed_secs()` の代わりに使い、ポーズ中は進まない。
    /// これにより、ポーズ解除後も旋回方向が突然切り替わらない。
    pub orbit_phase: f32,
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
    /// テレグラフ終盤（攻撃発動の少し前）に予告音を出したか。
    pub attack_cue_done: bool,
    /// テレグラフ開始時点で固定した対象位置。
    /// 全アクション共通: 攻撃の照準・予兆マーカー・正面追従はこの値を使い、
    /// プレイヤーがテレグラフ中に動いても誘導しない（回避可能性の担保）。
    pub locked_target: Option<Vec3>,
}

/// 出現シーケンス中のドラゴン。空の出現点から闘技場へ
/// `duration` 秒かけて滑空・着地する。付いている間は
/// 行動・ステアリング・攻撃生成を全て停止する
/// （各システムの `Without<DragonSpawnIntro>` で除外）。
#[derive(Component)]
pub struct DragonSpawnIntro {
    /// 出現時の位置（空中）。
    pub from: Vec3,
    /// 着地位置（闘技場）。
    pub to: Vec3,
    pub elapsed: f32,
    pub duration: f32,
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
            recent_acts: [None, None],
            profile: DragonBehaviorProfile::default(),
            last_hp: 0,
            stagger_cooldown: STAGGER_WARMUP,
            grounded_timer: 0.0,
            orbit_phase: 0.0,
        }
    }
}

// ============================================================================
// 地面スナップ用レイのドラゴン除外
// ============================================================================

/// ドラゴン（ルート＋全子孫のコライダー）を除外する `SpatialQueryFilter` を作る。
///
/// 氷・クリスタルの地面スナップは真上からの下向きレイで地面を探すが、
/// 空を飛ぶドラゴンの当たり判定に当たるとドラゴンの背中を「地面」と
/// 誤認し、オブジェクトがドラゴンの上に出現してしまう。
/// ドラゴンのルートとその全子孫を除外対象に含めて防ぐ。
pub(crate) fn ground_filter_excluding_dragons(
    dragon_roots: impl IntoIterator<Item = Entity>,
    children: &Query<&Children>,
) -> SpatialQueryFilter {
    let mut excluded = Vec::new();
    let mut stack: Vec<Entity> = dragon_roots.into_iter().collect();
    while let Some(entity) = stack.pop() {
        excluded.push(entity);
        if let Ok(child_list) = children.get(entity) {
            stack.extend(child_list.iter());
        }
    }
    SpatialQueryFilter::from_excluded_entities(excluded)
}
