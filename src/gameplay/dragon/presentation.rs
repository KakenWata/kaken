use super::attack::DragonLunge;
use super::{DragonAct, DragonActCues, DragonBehavior, DragonBehaviorState};
use crate::gameplay::sound::{SoundAssets, SoundSettings, play_dragon_roar};
use crate::gameplay::{Dragon, PauseMenuState, Player};
use bevy::prelude::*;
use rand::Rng;

/// アイドル時の咆哮（ambient roar）の間隔タイマー。
/// 戦闘中は鳴らさず、Idle に戻ってからランダム間隔で鳴らす。
#[derive(Component)]
pub struct DragonAmbience {
    pub roar_timer: Timer,
}

impl Default for DragonAmbience {
    fn default() -> Self {
        Self {
            // 出現直後ではなく、少し落ち着いてから最初の咆哮を鳴らす。
            roar_timer: Timer::from_seconds(6.0, TimerMode::Once),
        }
    }
}

#[derive(Component)]
pub struct PlaceholderAnimator {
    pub current_act: Option<super::DragonAct>,
    pub flash_timer: f32,
    pub scale_pulse_timer: f32,
}

impl Default for PlaceholderAnimator {
    fn default() -> Self {
        Self {
            current_act: None,
            flash_timer: 0.0,
            scale_pulse_timer: 0.0,
        }
    }
}

pub fn update_placeholder_animator(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut dragon_query: Query<
        (&mut PlaceholderAnimator, &DragonBehavior, &mut Transform),
        With<Dragon>,
    >,
) {
    if pause_menu.open {
        return;
    }

    for (mut animator, behavior, mut transform) in dragon_query.iter_mut() {
        let dt = time.delta_secs();

        match behavior.state {
            DragonBehaviorState::Telegraph(act) => {
                if animator.current_act != Some(act) {
                    animator.current_act = Some(act);
                    animator.flash_timer = 0.5;
                    animator.scale_pulse_timer = behavior.state_timer;
                }
            }
            DragonBehaviorState::Attack(_) => {
                animator.current_act = None;
            }
            _ => {
                animator.current_act = None;
            }
        }

        // パルスなしの基準スケールは 0.5。フラッシュ/脈動があれば上書きする。
        let mut uniform_scale = 0.5f32;
        if animator.flash_timer > 0.0 {
            animator.flash_timer -= dt;
            let flash_intensity = (animator.flash_timer / 0.5).sin().abs();
            uniform_scale = 0.5 * (1.0 + flash_intensity * 0.1);
        }
        if animator.current_act.is_some() && animator.scale_pulse_timer > 0.0 {
            animator.scale_pulse_timer -= dt;
            uniform_scale = 0.5 * (1.0 + (animator.scale_pulse_timer * 3.0).sin() * 0.05);
        }

        // 毎フレーム同じスケールを書き込むと change detection が立ち、
        // ドラゴンのボーン配下（約100エンティティ）の GlobalTransform 伝播が
        // 毎フレーム走る。値が変わる時だけ書き込む。
        let target_scale = Vec3::splat(uniform_scale);
        if transform.scale != target_scale {
            transform.scale = target_scale;
        }
    }
}

/// アイドル中のドラゴンが時折咆哮する（存在感の演出）。
/// 戦闘行動中は鳴らさず、タイマーだけ進めて Idle 復帰後に鳴らす。
/// サウンド系リソースはテスト環境でも動くよう Option で受け取る。
pub fn update_dragon_idle_roars(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut dragon_query: Query<(&DragonBehavior, &mut DragonAmbience), With<Dragon>>,
    sound_assets: Option<Res<SoundAssets>>,
    sound_settings: Option<Res<SoundSettings>>,
    audio: Option<Res<bevy_kira_audio::Audio>>,
) {
    if pause_menu.open {
        return;
    }
    let (Some(assets), Some(settings), Some(audio)) =
        (sound_assets.as_ref(), sound_settings.as_ref(), audio.as_ref())
    else {
        return;
    };

    let mut rng = rand::thread_rng();
    for (behavior, mut ambience) in dragon_query.iter_mut() {
        ambience.roar_timer.tick(time.delta());
        if !ambience.roar_timer.is_finished() {
            continue;
        }
        if behavior.state == DragonBehaviorState::Idle {
            play_dragon_roar(assets, settings, audio);
        }
        // 次の咆哮までの間隔は 7〜14 秒のランダム。
        ambience
            .roar_timer
            .set_duration(std::time::Duration::from_secs_f32(rng.gen_range(7.0..14.0)));
        ambience.roar_timer.reset();
    }
}

/// ドラゴンモデルの正面が +Z を向いている前提のヨー補正。
/// モデルが逆を向いている場合は `PI` にする。
const DRAGON_MODEL_YAW_OFFSET: f32 = 0.0;

/// 向きの追従速度（rad/秒相当の補間係数）。テレグラフ中は素早く正面を取る。
const DRAGON_FACING_TURN_SPEED: f32 = 8.0;

/// ドラゴンの正面（yaw）を状況に応じたターゲットへ滑らかに向ける。
///
/// アニメーション無しでも「実際と同じ向きの変化」をさせるための
/// プレゼンテーション層。移動は `update_dragon_lunge`（突進）が担当し、
/// ここでは rotation のみを書く（scale は PlaceholderAnimator が担当）。
///
/// * 突進中        : 突進方向
/// * ブレス        : テレグラフで固定した着弾地点
/// * それ以外      : プレイヤー
pub fn update_dragon_facing(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    player_query: Query<&GlobalTransform, (With<Player>, Without<Dragon>)>,
    mut dragon_query: Query<
        (&DragonBehavior, &DragonActCues, Option<&DragonLunge>, &mut Transform),
        With<Dragon>,
    >,
) {
    if pause_menu.open {
        return;
    }

    let dt = time.delta_secs();
    let player_position = player_query.single().ok().map(|t| t.translation());

    for (behavior, cues, lunge, mut transform) in dragon_query.iter_mut() {
        let origin = transform.translation;

        let target = if let Some(lunge) = lunge {
            Some(origin + lunge.direction)
        } else {
            match behavior.state {
                DragonBehaviorState::Telegraph(DragonAct::Breath)
                | DragonBehaviorState::Attack(DragonAct::Breath) => {
                    cues.locked_target.or(player_position)
                }
                _ => player_position,
            }
        };

        let Some(target) = target else {
            continue;
        };

        let to_target = Vec3::new(target.x - origin.x, 0.0, target.z - origin.z);
        if to_target.length_squared() < f32::EPSILON {
            continue;
        }
        let direction = to_target.normalize();

        // +Z を direction に向けるヨー角。
        let target_yaw = direction.x.atan2(direction.z) + DRAGON_MODEL_YAW_OFFSET;
        let target_rotation = Quat::from_rotation_y(target_yaw);

        // 既に目標へ十分近い場合は書き込まない。slerp は収束後も微小な
        // 回転を書き続け、Transform の change detection 経由でボーン配下へ
        // 伝播コストが毎フレーム発生するのを防ぐ。
        if transform.rotation.angle_between(target_rotation) < 0.001 {
            continue;
        }
        let t = (dt * DRAGON_FACING_TURN_SPEED).clamp(0.0, 1.0);
        transform.rotation = transform.rotation.slerp(target_rotation, t);
    }
}
