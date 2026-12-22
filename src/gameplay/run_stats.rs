//! ドラゴン戦のラン統計とリザルトスコア。
//!
//! `RunTimer` と同じく `AppState::InGame` 突入でリセットするが、
//! 集計自体はドラゴンが出現して戦闘が始まってから有効になる。
//! エレベーター移動中やボス出現前の被弾・攻撃を戦績に含めないため。

use bevy::prelude::*;

use crate::gameplay::Dragon;

/// ドラゴン戦開始後の戦績。リザルト画面の表示とスコア計算に使う。
#[derive(Resource, Default, Debug, Clone, PartialEq, Eq)]
pub struct RunStats {
    /// ドラゴン出現後だけ true。各 record 系はこの間だけ値を蓄積する。
    tracking: bool,
    /// プレイヤーが実際に失ったHP合計（ガード軽減・パリィ反射後の値）。
    pub damage_taken: i32,
    /// ドラゴン戦中に到達した最大コンボ段数。
    pub max_combo: u8,
    /// 敵攻撃をJUST回避で躱した回数。
    pub dodge_count: u32,
    /// パリィ判定窓で黄色（パリィ可能）攻撃を防いだ回数。
    pub parry_count: u32,
    /// パリィを試行した回数（スタミナが足りた入力のみ）。
    /// 成功率 = parry_count / parry_attempts。
    pub parry_attempts: u32,
}

impl RunStats {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn is_tracking(&self) -> bool {
        self.tracking
    }

    pub fn start_tracking(&mut self) {
        self.tracking = true;
    }

    pub fn record_damage_taken(&mut self, damage: i32) {
        if self.tracking && damage > 0 {
            self.damage_taken = self.damage_taken.saturating_add(damage);
        }
    }

    pub fn record_max_combo(&mut self, combo_step: u8) {
        if self.tracking {
            self.max_combo = self.max_combo.max(combo_step);
        }
    }

    pub fn record_dodge_successes(&mut self, count: u32) {
        if self.tracking && count > 0 {
            self.dodge_count = self.dodge_count.saturating_add(count);
        }
    }

    pub fn record_parry_success(&mut self) {
        if self.tracking {
            self.parry_count = self.parry_count.saturating_add(1);
        }
    }

    pub fn record_parry_attempt(&mut self) {
        if self.tracking {
            self.parry_attempts = self.parry_attempts.saturating_add(1);
        }
    }

    /// パリィ成功率 [0..1]。試行が無い場合は 0。
    pub fn parry_success_rate(&self) -> f32 {
        if self.parry_attempts == 0 {
            0.0
        } else {
            self.parry_count as f32 / self.parry_attempts as f32
        }
    }
}

/// ラン開始時に戦績をリセットする。
pub fn reset_run_stats(mut stats: ResMut<RunStats>) {
    stats.reset();
}

/// ドラゴンがワールドに出現した時点で集計を開始する。
/// スポーンコマンドの反映後に検出されるため、出現フレームの一部を
/// 逃す可能性はあるが、エレベーター中の誤集計は確実に防げる。
pub fn start_run_stats_tracking(
    dragon_query: Query<(), With<Dragon>>,
    mut stats: ResMut<RunStats>,
) {
    if !dragon_query.is_empty() && !stats.is_tracking() {
        stats.start_tracking();
        info!("[RunStats] ドラゴン戦の集計を開始");
    }
}

// ============================================================================
// スコア（暫定バランス。実プレイ計測後に調整する）
// ============================================================================

const SCORE_BASE_POINTS: i64 = 8_000;
const SCORE_TIME_TARGET_SECS: f32 = 180.0;
const SCORE_TIME_BONUS_MAX: i64 = 4_000;
const SCORE_TIME_PENALTY_PER_SEC: i64 = 15;
const SCORE_TIME_PENALTY_MAX: i64 = 4_000;
const SCORE_DAMAGE_PENALTY_PER_POINT: i64 = 20;
const SCORE_DAMAGE_PENALTY_MAX: i64 = 3_000;
const SCORE_MAX_COMBO_POINTS: [i64; 4] = [0, 400, 800, 1_200];
/// 4段目以降は1段ごとに加算するコンボスコア。
const SCORE_COMBO_STEP_BONUS: i64 = 150;

/// 最大コンボ段数をスコアポイントに変換する。
/// 3段まではテーブル、それ以降は1段ごとの加点（コンボ上限で頭打ち）。
fn combo_score_points(max_combo: u8) -> i64 {
    let combo = usize::from(max_combo.min(crate::gameplay::player::attack::COMBO_MAX_STEP));
    SCORE_MAX_COMBO_POINTS[combo.min(3)]
        + combo.saturating_sub(3) as i64 * SCORE_COMBO_STEP_BONUS
}

const SCORE_DODGE_POINTS: i64 = 40;
const SCORE_DODGE_MAX_COUNT: u32 = 20;
const SCORE_PARRY_POINTS: i64 = 120;
const SCORE_PARRY_MAX_COUNT: u32 = 10;
const SCORE_MAX_POINTS: i64 = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunRank {
    S,
    A,
    B,
    C,
}

impl RunRank {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::S => "S",
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
        }
    }
}

/// クリアタイムとドラゴン戦の戦績からスコアを算出する。
///
/// ベースポイントに、目標タイム(180秒)との差分ボーナス/ペナルティ、
/// 被ダメージペナルティ、最大コンボ・回避・パリィのボーナスを加える。
pub fn calculate_run_score(stats: &RunStats, clear_time_secs: f32) -> u32 {
    let clear_time = clear_time_secs.max(0.0);
    let time_component = if clear_time <= SCORE_TIME_TARGET_SECS {
        let ratio = 1.0 - clear_time / SCORE_TIME_TARGET_SECS;
        (SCORE_TIME_BONUS_MAX as f32 * ratio).round() as i64
    } else {
        let overtime = clear_time - SCORE_TIME_TARGET_SECS;
        let penalty = ((overtime * SCORE_TIME_PENALTY_PER_SEC as f32).round() as i64)
            .min(SCORE_TIME_PENALTY_MAX);
        -penalty
    };

    let damage_penalty = (stats.damage_taken.max(0) as i64)
        .saturating_mul(SCORE_DAMAGE_PENALTY_PER_POINT)
        .min(SCORE_DAMAGE_PENALTY_MAX);
    let dodge_bonus = i64::from(stats.dodge_count.min(SCORE_DODGE_MAX_COUNT)) * SCORE_DODGE_POINTS;
    let parry_bonus = i64::from(stats.parry_count.min(SCORE_PARRY_MAX_COUNT)) * SCORE_PARRY_POINTS;

    let score = SCORE_BASE_POINTS
        + time_component
        + combo_score_points(stats.max_combo)
        + dodge_bonus
        + parry_bonus
        - damage_penalty;

    score.clamp(0, SCORE_MAX_POINTS) as u32
}

/// スコアをS/A/B/Cの4段階に変換する。
pub fn rank_for_score(score: u32) -> RunRank {
    match score {
        11_000.. => RunRank::S,
        8_000..=10_999 => RunRank::A,
        5_500..=7_999 => RunRank::B,
        _ => RunRank::C,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracked_stats() -> RunStats {
        let mut stats = RunStats::default();
        stats.start_tracking();
        stats
    }

    #[test]
    fn stats_are_ignored_until_dragon_tracking_starts() {
        let mut stats = RunStats::default();

        stats.record_damage_taken(30);
        stats.record_max_combo(3);
        stats.record_dodge_successes(2);
        stats.record_parry_success();

        assert_eq!(stats.damage_taken, 0);
        assert_eq!(stats.max_combo, 0);
        assert_eq!(stats.dodge_count, 0);
        assert_eq!(stats.parry_count, 0);

        stats.start_tracking();
        stats.record_damage_taken(30);
        stats.record_max_combo(3);
        stats.record_dodge_successes(2);
        stats.record_parry_success();
        stats.record_parry_attempt();

        assert_eq!(stats.damage_taken, 30);
        assert_eq!(stats.max_combo, 3);
        assert_eq!(stats.dodge_count, 2);
        assert_eq!(stats.parry_count, 1);
        assert_eq!(stats.parry_attempts, 1);

        stats.reset();
        assert_eq!(stats, RunStats::default());
        assert!(!stats.is_tracking());
    }

    #[test]
    fn tracking_starts_only_after_a_dragon_exists() {
        let mut app = App::new();
        app.insert_resource(RunStats::default())
            .add_systems(Update, start_run_stats_tracking);

        app.update();
        assert!(!app.world().resource::<RunStats>().is_tracking());

        app.world_mut().spawn(Dragon);
        app.update();
        assert!(app.world().resource::<RunStats>().is_tracking());
    }

    #[test]
    fn score_rewards_fast_low_damage_high_aggression_runs() {
        let mut stats = tracked_stats();
        stats.max_combo = 3;
        stats.dodge_count = 20;
        stats.parry_count = 10;

        assert_eq!(calculate_run_score(&stats, SCORE_TIME_TARGET_SECS), 11_200);
        assert_eq!(
            rank_for_score(calculate_run_score(&stats, SCORE_TIME_TARGET_SECS)),
            RunRank::S
        );

        assert_eq!(calculate_run_score(&stats, 420.0), 7_600);
        assert_eq!(
            rank_for_score(calculate_run_score(&stats, 420.0)),
            RunRank::B
        );
    }

    #[test]
    fn damage_taken_lowers_score() {
        let mut stats = tracked_stats();
        stats.max_combo = 3;
        stats.dodge_count = 20;
        stats.parry_count = 10;

        let no_damage = calculate_run_score(&stats, SCORE_TIME_TARGET_SECS);
        stats.damage_taken = 200;
        let damaged = calculate_run_score(&stats, SCORE_TIME_TARGET_SECS);

        assert_eq!(no_damage - damaged, 3_000);
        assert_eq!(rank_for_score(damaged), RunRank::A);
    }

    #[test]
    fn rank_boundaries_are_s_a_b_c() {
        assert_eq!(rank_for_score(10_999), RunRank::A);
        assert_eq!(rank_for_score(11_000), RunRank::S);
        assert_eq!(rank_for_score(7_999), RunRank::B);
        assert_eq!(rank_for_score(8_000), RunRank::A);
        assert_eq!(rank_for_score(5_499), RunRank::C);
        assert_eq!(rank_for_score(5_500), RunRank::B);
    }
}
