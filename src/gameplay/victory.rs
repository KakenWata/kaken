//! ドラゴン撃破時の勝利シーケンス。
//!
//! ドラゴンがHP0になった瞬間に即座にリザルトへ飛ばず、
//! `VICTORY_DELAY_SECS` 秒だけゲーム内で演出を見せてから
//! `AppState::GameClear` へ遷移する。
//!
//! - 発動は `damage_detection` が `commands.insert_resource`
//!   で `PendingVictory` を差し替える形（リソースは常駐）。
//! - 発動と同時に残っているクリスタル・ウェーブ・リンクビームを
//!   全て片付ける（ドラゴンがいないのに回復リンクが残るのを防ぐ）。
//! - ポーズ中はタイマーを止める（他のゲームシステムと同じ方式）。

use bevy::prelude::*;

use crate::AppState;
use crate::gameplay::dragon::crystal::{BreakableCrystal, CrystalLinkBeam, CrystalWave};
use crate::gameplay::{GameplayEntity, PauseMenuState};

/// 撃破演出を見せてからリザルトへ遷移するまでの秒数。
pub const VICTORY_DELAY_SECS: f32 = 2.5;

/// リザルト遷移待ちのタイマー。`None` = 待機していない。
#[derive(Resource)]
pub struct PendingVictory {
    /// 残り時間。`Some` の間だけシーケンス進行中。
    pub timer: Option<Timer>,
    /// クリスタル類の掃除を済ませたか（1回だけ実行するフラグ）。
    cleaned: bool,
}

impl Default for PendingVictory {
    fn default() -> Self {
        Self {
            timer: None,
            cleaned: false,
        }
    }
}

impl PendingVictory {
    /// 撃破時にリソースを差し替えてシーケンスを開始する。
    pub fn start() -> Self {
        Self {
            timer: Some(Timer::from_seconds(VICTORY_DELAY_SECS, TimerMode::Once)),
            cleaned: false,
        }
    }
}

/// `PendingVictory` を進め、時間切れで `GameClear` へ遷移する。
/// あわせて、ドラゴン撃破後に残ったクリスタル関連エンティティを
/// 一度だけ掃除する。
pub fn update_victory_sequence(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut pending: ResMut<PendingVictory>,
    mut next_state: ResMut<NextState<AppState>>,
    crystals: Query<Entity, (With<BreakableCrystal>, With<GameplayEntity>)>,
    waves: Query<Entity, (With<CrystalWave>, With<GameplayEntity>)>,
    beams: Query<Entity, (With<CrystalLinkBeam>, With<GameplayEntity>)>,
) {
    if pending.timer.is_none() || pause_menu.open {
        return;
    }

    // 残っているクリスタル・ウェーブ・リンクビームを一度だけ消す。
    if !pending.cleaned {
        pending.cleaned = true;
        for entity in crystals.iter() {
            commands.entity(entity).despawn();
        }
        for entity in waves.iter() {
            commands.entity(entity).despawn();
        }
        for entity in beams.iter() {
            commands.entity(entity).despawn();
        }
        info!(
            "[Victory] dragon defeated: cleared crystals, entering result in {VICTORY_DELAY_SECS}s"
        );
    }

    let timer = pending.timer.as_mut().expect("checked above");
    timer.tick(time.delta());
    if timer.is_finished() {
        pending.timer = None;
        next_state.set(AppState::GameClear);
        info!("[Victory] entering GameClear");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_victory_starts_with_timer() {
        let pending = PendingVictory::start();
        assert!(pending.timer.is_some());
        assert!(!pending.cleaned);
    }

    #[test]
    fn pending_victory_default_is_idle() {
        let pending = PendingVictory::default();
        assert!(pending.timer.is_none());
    }
}
