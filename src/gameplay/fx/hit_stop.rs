//! ヒットストップ（一瞬の時間停止）。
//!
//! `Time<Virtual>` の relative_speed を一時的に 0 にして
//! ゲームワールド全体を止める古典的なヒットストップ。
//! 実時間(`Time<Real>`)で残り時間を減らすため、
//! 停止中も確実に解除される。

use bevy::prelude::*;

/// 残りのヒットストップ時間（実時間秒）。
#[derive(Resource, Default)]
pub struct HitStop {
    pub remaining_secs: f32,
}

/// 敵にヒットが入ったときの標準停止時間。
pub const HIT_STOP_ON_HIT_SECS: f32 = 0.07;
/// プレイヤーが被弾したときの停止時間（短め）。
/// パリィ成功時は別途長めの値を使う。
pub const HIT_STOP_ON_HURT_SECS: f32 = 0.045;
/// パリィ成功時の停止時間。
/// 参照仕様（40〜80ms のヒットストップ）に合わせ 60ms。
pub const HIT_STOP_ON_PARRY_SECS: f32 = 0.06;
/// JUST回避（無敵時間内の攻撃を躱した）成功時の停止時間。
/// 白銀の城の「避けた瞬間のスローモーション」に相当し、
/// 反撃の余裕を演出として与える。パリィより長め。
pub const HIT_STOP_ON_DODGE_SECS: f32 = 0.18;

/// ヒットストップを発動する。既に発動中なら長い方を採用する。
pub fn trigger_hit_stop(hit_stop: &mut HitStop, duration_secs: f32) {
    hit_stop.remaining_secs = hit_stop.remaining_secs.max(duration_secs);
}

/// 残り時間がある間 `Time<Virtual>` を停止し、実時間でカウントダウンする。
/// InGame以外でも走らせて、状態遷移直後に速度0が残らないようにする。
pub fn apply_hit_stop(
    real_time: Res<Time<Real>>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut hit_stop: ResMut<HitStop>,
) {
    if hit_stop.remaining_secs > 0.0 {
        virtual_time.set_relative_speed(0.0);
        hit_stop.remaining_secs -= real_time.delta_secs();
    } else if virtual_time.relative_speed() != 1.0 {
        virtual_time.set_relative_speed(1.0);
    }
}

/// InGame離脱時にヒットストップと時間速度を確実に戻す。
pub fn reset_hit_stop_on_exit(
    mut virtual_time: ResMut<Time<Virtual>>,
    mut hit_stop: ResMut<HitStop>,
) {
    hit_stop.remaining_secs = 0.0;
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
}
