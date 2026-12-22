//! 称号（実績）システム。
//!
//! クリア時の戦績から称号を評価し、未獲得のものを
//! `achievements.txt` に永続化する。リザルト画面に
//! 新規獲得分を表示する。セーブ形式は1行1IDのテキストで、
//! `best_time.txt` と同じくGit管理外のローカルファイル。

use bevy::prelude::*;

use crate::gameplay::run_stats::{RunRank, RunStats};

const ACHIEVEMENTS_FILE_NAME: &str = "achievements.txt";

/// 称号の定義。`check` はクリア戦績から獲得可否を返す。
struct Achievement {
    id: &'static str,
    /// リザルト表示名。
    name: &'static str,
    /// 獲得条件の短い説明（デバッグ・将来の図鑑用）。
    #[allow(dead_code)]
    desc: &'static str,
    check: fn(&RunStats, u32, RunRank, f32) -> bool,
}

const ACHIEVEMENTS: &[Achievement] = &[
    Achievement {
        id: "flawless",
        name: "FLAWLESS",
        desc: "ドラゴン戦で一度も被弾せずクリア",
        check: |stats, _, _, _| stats.damage_taken == 0,
    },
    Achievement {
        id: "parry_ace",
        name: "PARRY ACE",
        desc: "1ランで5回以上パリィ成功",
        check: |stats, _, _, _| stats.parry_count >= 5,
    },
    Achievement {
        id: "parry_prodigy",
        name: "PARRY PRODIGY",
        desc: "パリィ試行の50%以上を成功（3回以上）",
        check: |stats, _, _, _| {
            stats.parry_attempts >= 3 && stats.parry_success_rate() >= 0.5
        },
    },
    Achievement {
        id: "combo_king",
        name: "COMBO KING",
        desc: "最大コンボを上限まで伸ばす",
        check: |stats, _, _, _| {
            stats.max_combo >= crate::gameplay::player::attack::COMBO_MAX_STEP
        },
    },
    Achievement {
        id: "evade_ace",
        name: "EVADE ACE",
        desc: "1ランで10回以上ジャスト回避",
        check: |stats, _, _, _| stats.dodge_count >= 10,
    },
    Achievement {
        id: "speed_demon",
        name: "SPEED DEMON",
        desc: "Sランクでクリア",
        check: |_, _, rank, _| rank == RunRank::S,
    },
    Achievement {
        id: "iron_wall",
        name: "IRON WALL",
        desc: "被ダメージを合計100以下に抑えてクリア",
        check: |stats, _, _, _| stats.damage_taken > 0 && stats.damage_taken <= 100,
    },
];

fn load_unlocked() -> Vec<String> {
    std::fs::read_to_string(ACHIEVEMENTS_FILE_NAME)
        .map(|text| {
            text.lines()
                .map(|line| line.trim().to_string())
                .filter(|line| !line.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn save_unlocked(ids: &[String]) {
    let mut text = ids.join("\n");
    text.push('\n');
    let _ = std::fs::write(ACHIEVEMENTS_FILE_NAME, text);
}

/// クリア戦績を評価し、新規獲得した称号名を返す。
/// 獲得済みIDは `achievements.txt` に追記保存する。
pub fn unlock_for_run(
    stats: &RunStats,
    score: u32,
    rank: RunRank,
    clear_time_secs: f32,
) -> Vec<&'static str> {
    let mut unlocked = load_unlocked();
    let mut newly: Vec<&'static str> = Vec::new();

    for achievement in ACHIEVEMENTS {
        if unlocked.iter().any(|id| id == achievement.id) {
            continue;
        }
        if (achievement.check)(stats, score, rank, clear_time_secs) {
            unlocked.push(achievement.id.to_string());
            newly.push(achievement.name);
        }
    }

    if !newly.is_empty() {
        save_unlocked(&unlocked);
        info!("[Achievements] new titles: {:?}", newly);
    }
    newly
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flawless_requires_zero_damage_taken() {
        let mut stats = RunStats::default();
        stats.start_tracking();
        assert!((ACHIEVEMENTS[0].check)(&stats, 0, RunRank::C, 100.0));
        stats.record_damage_taken(1);
        assert!(!(ACHIEVEMENTS[0].check)(&stats, 0, RunRank::C, 100.0));
    }

    #[test]
    fn parry_ace_needs_five_successes() {
        let mut stats = RunStats::default();
        stats.start_tracking();
        for _ in 0..4 {
            stats.record_parry_success();
        }
        assert!(!(ACHIEVEMENTS[1].check)(&stats, 0, RunRank::C, 100.0));
        stats.record_parry_success();
        assert!((ACHIEVEMENTS[1].check)(&stats, 0, RunRank::C, 100.0));
    }

    #[test]
    fn speed_demon_requires_s_rank() {
        let stats = RunStats::default();
        assert!((ACHIEVEMENTS[5].check)(&stats, 11_000, RunRank::S, 60.0));
        assert!(!(ACHIEVEMENTS[5].check)(&stats, 10_999, RunRank::A, 60.0));
    }
}
