use super::attack::{DragonLunge, DragonSwoop, dragon_head_position, probe_ground_y};
use super::{
    DragonActCues, DragonBehavior, DragonBehaviorState, DragonSpawnIntro, DragonSteerPlan,
};
use crate::gameplay::sound::{SoundAssets, SoundSettings, play_dragon_roar};
use crate::gameplay::{Dragon, PauseMenuState, Player};
use avian3d::prelude::{Position, SpatialQuery};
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

/// 頭が地面から最低でもこの高さ[m]を保つための余白。
/// 頭ボーンは頭蓋骨のほぼ中心にあるため、顎・牙・トサカ等の
/// メッシュがボーンより下に張り出す分を見込んで大きめに取る。
const HEAD_GROUND_MARGIN: f32 = 0.8;
/// 1フレームで持ち上げる量の上限[m]（異常時の吹き飛び防止）。
const HEAD_LIFT_MAX: f32 = 4.0;

/// `update_dragon_head_clearance_probe` が算出した持ち上げ量。
/// SpatialQuery（Position の読み取り）と Transform/Position の
/// 書き込みを同じシステムに入れると B0001 になるため、
/// 計測と適用を2システムに分けてこのコンポーネントで受け渡す。
#[derive(Component, Default)]
pub struct DragonHeadLift(pub f32);

/// ドラゴンの頭ボーン直下の地面を計測し、頭が地面+余白を
/// 下回る分の持ち上げ量を `DragonHeadLift` に書き込む。
///
/// 地上技（噛みつき/尻尾払い/突進）ではドラゴン原点が地面すれすれ
/// （`dragon_feet_offset` ≈ 0.05m）まで降りるため、ボーンアニメの
/// 首・頭の前傾が大きいと頭メッシュが地面の下へ潜り込んでしまう。
/// 頭のワールド座標の真下へレイを飛ばして地面高を取り、
/// 不足分を `apply_dragon_head_lift` へ渡す。
pub fn update_dragon_head_clearance_probe(
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    // 地面プローブでドラゴン／プレイヤー自身のコライダーを除外するための一覧。
    anchors: Query<Entity, Or<(With<Dragon>, With<Player>)>>,
    children_query: Query<&Children>,
    named_query: Query<(&Name, &GlobalTransform)>,
    mut dragon_query: Query<
        (Entity, Option<&mut DragonHeadLift>),
        (With<Dragon>, Without<DragonSpawnIntro>),
    >,
    origin_query: Query<&GlobalTransform>,
    mut commands: Commands,
) {
    if pause_menu.open {
        return;
    }

    let excluded: Vec<Entity> = anchors.iter().collect();


    for (entity, lift) in dragon_query.iter_mut() {
        // 頭ボーンのワールド座標。ボーン未展開の間はスキップ。
        let Some(head) = dragon_head_position(entity, &children_query, &named_query) else {
            continue;
        };
        // ドラゴンのヒットボックス等の子コライダーも除外対象に加える
        // （自分の胴体を「地面」と誤認しないため）。
        let mut excluded = excluded.clone();
        if let Ok(children) = children_query.get(entity) {
            let mut stack: Vec<Entity> = children.iter().collect();
            while let Some(child) = stack.pop() {
                excluded.push(child);
                if let Ok(grandchildren) = children_query.get(child) {
                    stack.extend(grandchildren.iter());
                }
            }
        }
        // 頭の真下の地面を探す。
        let Some(ground_y) =
            probe_ground_y(&spatial_query, &excluded, head.x, head.z, head.y)
        else {
            continue;
        };
        let deficit = ((ground_y + HEAD_GROUND_MARGIN) - head.y).max(0.0);
        let lift_amount = deficit.min(HEAD_LIFT_MAX);
        if lift_amount > 0.0 {
            debug!(
                "[DragonHeadClearance] lift={lift_amount:.2} head={head:?} origin={:?} ground_y={ground_y:.2}",
                origin_query.get(entity).map(|g| g.translation()).unwrap_or(Vec3::ZERO)
            );
        }
        match lift {
            Some(mut lift) => lift.0 = lift_amount,
            None => {
                commands.entity(entity).insert(DragonHeadLift(lift_amount));
            }
        }
    }
}

/// `DragonHeadLift` の量だけドラゴンを持ち上げる。
/// 移動・飛行システムの後に実行すること（毎フレーム再計測される）。
pub fn apply_dragon_head_lift(
    pause_menu: Res<PauseMenuState>,
    mut dragon_query: Query<
        (&DragonHeadLift, &mut Transform, &mut Position),
        (With<Dragon>, Without<DragonSpawnIntro>),
    >,
) {
    if pause_menu.open {
        return;
    }
    for (lift, mut transform, mut position) in dragon_query.iter_mut() {
        if lift.0 <= 0.0 {
            continue;
        }
        let new_y = transform.translation.y + lift.0;
        transform.translation.y = new_y;
        position.0.y = new_y;
    }
}

/// ドラゴンモデルの正面が +Z を向いている前提のヨー補正。
/// モデルが逆を向いている場合は `PI` にする。
const DRAGON_MODEL_YAW_OFFSET: f32 = 0.0;

/// 向きの最大旋回速度[rad/s]。急な方向転換で姿勢が跳ねないよう制限する。
const DRAGON_FACING_TURN_SPEED: f32 = 3.0;

/// ドラゴンの正面（yaw）を状況に応じたターゲットへ滑らかに向ける。
///
/// アニメーション無しでも「実際と同じ向きの変化」をさせるための
/// プレゼンテーション層。移動は `update_dragon_lunge`（突進）が担当し、
/// ここでは rotation のみを書く（scale は PlaceholderAnimator が担当）。
///
/// * 突進中        : 突進方向
/// * ブレス        : テレグラフで固定した着弾地点
/// * 移動中        : ステアリングの移動方向
/// * 停止中        : ロック地点またはプレイヤー
pub fn update_dragon_facing(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    player_query: Query<&GlobalTransform, (With<Player>, Without<Dragon>)>,
    mut dragon_query: Query<
        (
            &DragonActCues,
            Option<&DragonLunge>,
            Option<&DragonSwoop>,
            Option<&DragonSteerPlan>,
            &mut Transform,
        ),
        With<Dragon>,
    >,
) {
    if pause_menu.open {
        return;
    }

    let dt = time.delta_secs();
    let player_position = player_query.single().ok().map(|t| t.translation());

    for (cues, lunge, swoop, steer_plan, mut transform) in dragon_query.iter_mut() {
        // 急降下中は update_dragon_swoop がヨー＋ピッチを直接制御する。
        // ここで yaw のみへ slerp するとピッチが消えるためスキップする。
        if swoop.is_some() {
            continue;
        }
        let origin = transform.translation;

        // テレグラフで固定した地点があればそちらを向く
        // （攻撃がどこに出るかをドラゴンの姿勢で予告する）。
        // 突進中は進行方向を向く。
        let target = if let Some(lunge) = lunge {
            Some(origin + lunge.direction)
        } else if let Some(direction) = steer_plan.and_then(DragonSteerPlan::movement_direction) {
            Some(origin + direction)
        } else {
            cues.locked_target.or(player_position)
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
        let t = ((dt * DRAGON_FACING_TURN_SPEED) / transform.rotation.angle_between(target_rotation))
            .clamp(0.0, 1.0);
        transform.rotation = transform.rotation.slerp(target_rotation, t);
    }
}
