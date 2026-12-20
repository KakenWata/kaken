//! ルートモーション（プロシージャル版）。
//!
//! Unity の "Apply Root Motion" 相当。変換済みのアニメーションクリップには
//! ルート（Hips/Armature）の移動カーブが含まれていないため、
//! ワンショット動作に「踏み込み」をコード側で付与する。
//!
//! - 通常攻撃：斬撃の振りかぶり〜ヒット区間に合わせて前方へ滑らかに踏み込む
//!   （距離カーブは滑らかなパルス型で、開始/終了で速度0になる）。
//! - スキル詠唱：前方へのゆるやかなドリフト。
//!
//! 移動は速度への加算で行い、物理（avian）の衝突・段差判定はそのまま効く。

use avian3d::prelude::*;
use bevy::prelude::*;
use std::collections::HashMap;

use crate::gameplay::combat::CombatState;
use crate::gameplay::constants::GREAT_SWORD_ATTACK_ANIMS;
use crate::gameplay::{PauseMenuState, Player};
use super::attack::{AttackClip, SWORD_ATTACK_DURATION, SwordAttack};
use super::weapon::HeldSword;
use crate::gameplay::fx::particles::{self, FxAssets, FxKind};
use crate::gameplay::Character;

/// 攻撃1回あたりの踏み込み距離（メートル）。
/// GREAT_SWORD_ATTACK_ANIMS 有効時は `AttackClip::lunge_distance` を使う。
const ATTACK_LUNGE_DISTANCE: f32 = 0.45;
/// 詠唱中の前進速度（m/s）。
const CAST_DRIFT_SPEED: f32 = 0.7;
/// 詠唱中の自動前進を有効にするか。現在はオフ（コードは残す）。
const CAST_DRIFT_ENABLED: bool = false;

/// 滑らかなパルス型の距離カーブ。
/// normalized_time (0..1) に対し、積分が1になる速度プロファイルを返す。
/// 6x(1-x) は [0,1] で積分1の放物線で、両端で速度0になる。
fn pulse_speed(distance: f32, duration: f32, normalized_time: f32) -> f32 {
    let x = normalized_time.clamp(0.0, 1.0);
    distance / duration * 6.0 * x * (1.0 - x)
}

/// 攻撃・詠唱などのワンショット動作に合わせてプレイヤーを前方へ進める。
/// `player_move` の後に実行し、求めた速度へフレームごとに上乗せする。
pub fn apply_root_motion(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    fx_assets: Res<FxAssets>,
    mut players: Query<(Entity, &Transform, &Character, &mut LinearVelocity), With<Player>>,
    melee_attacks: Query<(&SwordAttack, &HeldSword)>,
    mut attack_elapsed: Local<HashMap<Entity, f32>>,
) {
    if pause_menu.open {
        return;
    }
    let dt = time.delta_secs();

    // アニメーション攻撃のコンボ段階 → (クリップ尺, 踏み込み距離)。
    // 踏み込みを攻撃アニメーションの尺に合わせて終了させる。
    let attack_params: HashMap<Entity, (f32, f32)> = melee_attacks
        .iter()
        .map(|(attack, held)| {
            (
                held.player,
                (
                    attack.clip.duration(),
                    attack.clip.lunge_distance(),
                ),
            )
        })
        .collect();

    for (entity, transform, character, mut velocity) in players.iter_mut() {
        let forward = (transform.rotation * Vec3::NEG_Z)
            .with_y(0.0)
            .normalize_or_zero();
        if forward.length_squared() < 0.5 {
            continue;
        }

        let lunge_speed = match character.combat_state {
            CombatState::Attacking => {
                let (duration, distance) = if GREAT_SWORD_ATTACK_ANIMS {
                    attack_params
                        .get(&entity)
                        .copied()
                        .unwrap_or((AttackClip::Slash1.duration(), AttackClip::Slash1.lunge_distance()))
                } else {
                    (SWORD_ATTACK_DURATION, ATTACK_LUNGE_DISTANCE)
                };
                let elapsed = attack_elapsed.entry(entity).or_insert(0.0);
                if *elapsed == 0.0 {
                    // 攻撃開始の踏み込みで足元に砂埃。
                    particles::spawn_effect(
                        &mut commands,
                        &fx_assets,
                        FxKind::Dust,
                        transform.translation,
                    );
                }
                *elapsed += dt;
                pulse_speed(distance, duration, *elapsed / duration)
            }
            CombatState::CastingSkillA | CombatState::CastingSkillB
                if CAST_DRIFT_ENABLED =>
            {
                CAST_DRIFT_SPEED
            }
            _ => {
                attack_elapsed.remove(&entity);
                0.0
            }
        };

        if lunge_speed > 0.0 {
            velocity.x += forward.x * lunge_speed;
            velocity.z += forward.z * lunge_speed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulse_speed_is_zero_at_ends_and_peaks_in_middle() {
        assert_eq!(pulse_speed(0.45, 0.3, 0.0), 0.0);
        assert_eq!(pulse_speed(0.45, 0.3, 1.0), 0.0);

        let peak = pulse_speed(0.45, 0.3, 0.5);
        assert!(peak > 2.0);

        // 時間積分がおおよそ距離になることを確認（台形近似）。
        let steps = 1000;
        let mut integral = 0.0;
        for i in 0..steps {
            let t = (i as f32 + 0.5) / steps as f32;
            integral += pulse_speed(0.45, 0.3, t) * (0.3 / steps as f32);
        }
        assert!((integral - 0.45).abs() < 0.01);
    }
}
