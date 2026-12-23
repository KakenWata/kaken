//! タイムアタック計測。
//!
//! `AppState::InGame` 突入で計測開始。`GameClear`/`GameOver` へ遷移すると
//! tick が止まるため `elapsed_secs` がそのまま確定タイムになる。
//! リトライ（GameOver → Loading → InGame）やタイトル復帰後の再開でも
//! OnEnter(InGame) が走るため自動的にリセットされる。
//! ベストタイムは `best_time.txt` に永続化し、GameClear画面構築時に更新する。

use bevy::prelude::*;

use crate::gameplay::PauseMenuState;

const BEST_TIME_FILE_NAME: &str = "best_time.txt";

/// 1ランの計測状態。InGameを抜けると `elapsed_secs` は確定値として残る。
#[derive(Resource, Default)]
pub struct RunTimer {
    /// InGame中の経過秒。ポーズメニュー中は停止する。
    pub elapsed_secs: f32,
}

/// InGame突入時にタイマーをリセットして計測を開始する。
pub fn start_run_timer(mut timer: ResMut<RunTimer>) {
    timer.elapsed_secs = 0.0;
}

/// InGame中だけ経過時間を積算する。ポーズ中はゲーム時間と同様に止める。
pub fn tick_run_timer(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut timer: ResMut<RunTimer>,
) {
    if pause_menu.open {
        return;
    }
    timer.elapsed_secs += time.delta_secs();
}

pub fn load_best_clear_time() -> Option<f32> {
    let text = std::fs::read_to_string(BEST_TIME_FILE_NAME).ok()?;
    text.trim()
        .parse::<f32>()
        .ok()
        .filter(|t| t.is_finite() && *t > 0.0)
}

pub fn save_best_clear_time(secs: f32) {
    let _ = std::fs::write(BEST_TIME_FILE_NAME, format!("{secs:.3}\n"));
}

/// `125.5` → `"2:05.50"` 形式に整形する。
pub fn format_time(secs: f32) -> String {
    let total = secs.max(0.0);
    let minutes = (total / 60.0) as u32;
    let seconds = total - minutes as f32 * 60.0;
    format!("{minutes}:{seconds:05.2}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_time_renders_minutes_and_seconds() {
        assert_eq!(format_time(0.0), "0:00.00");
        assert_eq!(format_time(9.876), "0:09.88");
        assert_eq!(format_time(125.5), "2:05.50");
    }
}
