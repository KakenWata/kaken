//! ヒットストップ（一瞬の時間停止）＋スローモーション（JUST回避演出）。
//!
//! `Time<Virtual>` の relative_speed を一時的に 0（ヒットストップ）または
//! 低速（スローモーション）にしてゲームワールドを制御する。
//! 実時間(`Time<Real>`)で残り時間を減らすため、停止中も確実に解除される。
//! ポーズ中は減算しない（ポーズ解除後に残り時間がそのまま続く）。

use bevy::prelude::*;

/// 残りのヒットストップ時間およびスローモーション時間（実時間秒）。
#[derive(Resource, Default)]
pub struct HitStop {
    pub remaining_secs: f32,
    pub slowmo_remaining_secs: f32,
    pub slowmo_speed: f32,
}

/// 敵にヒットが入ったときの標準停止時間。
pub const HIT_STOP_ON_HIT_SECS: f32 = 0.07;
/// プレイヤーが被弾したときの停止時間（短め）。
pub const HIT_STOP_ON_HURT_SECS: f32 = 0.045;
/// パリィ成功時の停止時間（参照仕様 40〜80ms に合わせ 60ms）。
pub const HIT_STOP_ON_PARRY_SECS: f32 = 0.06;
/// ブレイク発動時の停止時間（パリィより重厚）。
pub const HIT_STOP_ON_BREAK_SECS: f32 = 0.14;
/// JUST回避成功時の従来停止時間（`ENABLE_SLOWMO_ON_JUST_DODGE=false` 時）。
pub const HIT_STOP_ON_DODGE_SECS: f32 = 0.18;
/// JUST回避成功時のスローモーション時間 [実時間秒]。
pub const JUST_DODGE_SLOWMO_SECS: f32 = 0.34;
/// JUST回避成功時のワールド時間倍率（0.22倍速）。
pub const JUST_DODGE_SLOWMO_SPEED: f32 = 0.22;

/// ヒットストップを発動する。既に発動中なら長い方を採用する。
pub fn trigger_hit_stop(hit_stop: &mut HitStop, duration_secs: f32) {
    hit_stop.remaining_secs = hit_stop.remaining_secs.max(duration_secs);
}

/// スローモーションを発動する。既に発動中なら長い時間・遅い倍率を採用する。
pub fn trigger_slow_mo(hit_stop: &mut HitStop, duration_secs: f32, speed: f32) {
    let clamped_speed = speed.clamp(0.05, 1.0);
    if hit_stop.slowmo_remaining_secs > 0.0 {
        hit_stop.slowmo_remaining_secs = hit_stop.slowmo_remaining_secs.max(duration_secs);
        hit_stop.slowmo_speed = hit_stop.slowmo_speed.min(clamped_speed);
    } else {
        hit_stop.slowmo_remaining_secs = duration_secs;
        hit_stop.slowmo_speed = clamped_speed;
    }
}

/// JUST回避成功時の時間効果を発動する。
/// `ENABLE_SLOWMO_ON_JUST_DODGE` が有効なら完全停止ではなく
/// スローモーション（白銀の城式）を使い、無効なら従来のヒットストップに倒す。
pub fn trigger_just_dodge(hit_stop: &mut HitStop) {
    if crate::gameplay::combat::ENABLE_SLOWMO_ON_JUST_DODGE {
        info!(
            "[HitStop] just-dodge slow-mo: {:.2}s @ {:.2}x",
            JUST_DODGE_SLOWMO_SECS, JUST_DODGE_SLOWMO_SPEED
        );
        trigger_slow_mo(hit_stop, JUST_DODGE_SLOWMO_SECS, JUST_DODGE_SLOWMO_SPEED);
    } else {
        trigger_hit_stop(hit_stop, HIT_STOP_ON_DODGE_SECS);
    }
}

/// 残り時間がある間 `Time<Virtual>` を停止/減速し、実時間でカウントダウンする。
/// ポーズ中はカウントダウンを止め、復帰後に自然に再開する。
pub fn apply_hit_stop(
    real_time: Res<Time<Real>>,
    pause_menu: Option<Res<crate::gameplay::PauseMenuState>>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut hit_stop: ResMut<HitStop>,
) {
    if pause_menu.is_some_and(|p| p.open) {
        return;
    }
    let real_dt = real_time.delta_secs();
    if hit_stop.remaining_secs > 0.0 {
        virtual_time.set_relative_speed(0.0);
        hit_stop.remaining_secs = (hit_stop.remaining_secs - real_dt).max(0.0);
    } else if hit_stop.slowmo_remaining_secs > 0.0 {
        let speed = hit_stop.slowmo_speed.clamp(0.05, 1.0);
        virtual_time.set_relative_speed(speed);
        hit_stop.slowmo_remaining_secs = (hit_stop.slowmo_remaining_secs - real_dt).max(0.0);
    } else if virtual_time.relative_speed() != 1.0 {
        virtual_time.set_relative_speed(1.0);
    }
}

/// InGame離脱時にヒットストップ・スローモーションと時間速度を確実に戻す。
pub fn reset_hit_stop_on_exit(
    mut virtual_time: ResMut<Time<Virtual>>,
    mut hit_stop: ResMut<HitStop>,
) {
    hit_stop.remaining_secs = 0.0;
    hit_stop.slowmo_remaining_secs = 0.0;
    hit_stop.slowmo_speed = 1.0;
    if virtual_time.relative_speed() != 1.0 {
        virtual_time.set_relative_speed(1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_stop_takes_the_longer_duration() {
        let mut hit_stop = HitStop::default();
        trigger_hit_stop(&mut hit_stop, 0.05);
        trigger_hit_stop(&mut hit_stop, 0.1);
        assert_eq!(hit_stop.remaining_secs, 0.1);
        trigger_hit_stop(&mut hit_stop, 0.02);
        assert_eq!(hit_stop.remaining_secs, 0.1);
    }

    #[test]
    fn slow_mo_takes_longer_duration_and_slower_speed() {
        let mut hit_stop = HitStop::default();
        trigger_slow_mo(&mut hit_stop, 0.2, 0.35);
        trigger_slow_mo(&mut hit_stop, 0.35, 0.2);
        assert_eq!(hit_stop.slowmo_remaining_secs, 0.35);
        assert_eq!(hit_stop.slowmo_speed, 0.2);
    }

    #[test]
    fn just_dodge_uses_slow_mo_when_enabled() {
        let mut hit_stop = HitStop::default();
        trigger_just_dodge(&mut hit_stop);
        if crate::gameplay::combat::ENABLE_SLOWMO_ON_JUST_DODGE {
            assert!(hit_stop.slowmo_remaining_secs > 0.0);
            assert_eq!(hit_stop.slowmo_speed, JUST_DODGE_SLOWMO_SPEED);
            assert_eq!(hit_stop.remaining_secs, 0.0);
        } else {
            assert_eq!(hit_stop.remaining_secs, HIT_STOP_ON_DODGE_SECS);
        }
    }
}
