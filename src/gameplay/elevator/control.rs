use avian3d::prelude::*;
use bevy::prelude::*;

use crate::gameplay::quest::QuestState;
use crate::gameplay::{PauseMenuState, Player};
use crate::menu::hud::quest::quest_allows_elevator;

use super::state::*;

/// 上昇・下降の両方で、確保済みライダーをプラットフォームに合わせ続ける。
/// このシステムは物理シミュレーションの後に実行し、ずれを補正する。
pub(crate) fn sync_elevator_rider(
    mut state: ResMut<ElevatorState>,
    mut platforms: Query<(&Position, &LinearVelocity), With<ElevatorTransport>>,
    mut players: Query<
        (Entity, &mut Position, &mut Transform, &mut LinearVelocity),
        (With<Player>, Without<ElevatorTransport>),
    >,
) {
    let Some(platform_entity) = state.platform else {
        return;
    };
    let Ok((platform_position, platform_velocity)) = platforms.get_mut(platform_entity) else {
        return;
    };
    let platform_position = platform_position.0;
    let platform_velocity = platform_velocity.0;

    let Ok((player_entity, mut player_position, mut player_transform, mut player_velocity)) =
        players.single_mut()
    else {
        state.rider = None;
        state.last_platform_position = None;
        return;
    };

    let ride_in_progress = state.phase == Some(ElevatorPhase::Moving);
    if !ride_in_progress {
        // エレベーター到着時はライダーを完全に解放し、自由にジャンプできるようにする
        state.rider = None;
        state.last_platform_position = None;
        return;
    }

    let offset = player_position.0 - platform_position;
    let horizontal_offset = Vec2::new(offset.x, offset.z);
    let horizontal_distance = horizontal_offset.length();
    let feet_gap =
        player_position.0.y - PLAYER_HALF_HEIGHT - (platform_position.y + PLATFORM_TOP_OFFSET);

    // 一度確保したら、乗車中は同じプレイヤーを付け続ける。
    // 素早いステップや衝突で、プラットフォーム面に拘束する前に
    // ライダーが外れてしまうのを防ぐ。
    let already_riding = state.rider == Some(player_entity);
    let is_riding = already_riding
        || (horizontal_distance <= PLATFORM_RADIUS + PLAYER_HALF_EXTENT
            && (-0.25..=0.5).contains(&feet_gap));

    if !is_riding {
        state.rider = None;
        state.last_platform_position = None;
        return;
    }

    state.rider = Some(player_entity);

    // プレイヤー自身の移動速度をブレンドして消すのではなく、
    // プラットフォームの実際のフレーム間変位で運ぶ。
    // これにより、上昇中や横移動中でもプレイヤーはプラットフォーム上を歩ける。
    if let Some(previous_platform_position) = state.last_platform_position {
        let platform_delta = platform_position - previous_platform_position;
        player_position.0.x += platform_delta.x;
        player_position.0.z += platform_delta.z;
    }
    state.last_platform_position = Some(platform_position);

    // X/Z移動を保ったまま、プレイヤーの足をプラットフォーム天面に合わせる。
    // 許容される中心半径にはプレイヤーコライダー半分の余裕があり、
    // コライダーがプラットフォーム縁を越えられないようにしている。
    let max_center_distance = (PLATFORM_RADIUS - PLAYER_HALF_EXTENT).max(0.0);
    let current_offset = Vec2::new(
        player_position.0.x - platform_position.x,
        player_position.0.z - platform_position.z,
    );
    let current_distance = current_offset.length();
    if current_distance > max_center_distance {
        let direction = current_offset.normalize_or_zero();
        player_position.0.x = platform_position.x + direction.x * max_center_distance;
        player_position.0.z = platform_position.z + direction.y * max_center_distance;

        // 縁の外へ向かう速度成分だけを打ち消す。
        // 接線方向と内向きの移動はプレイヤーが使えるよう残す。
        let outward_speed = player_velocity.0.x * direction.x + player_velocity.0.z * direction.y;
        if outward_speed > 0.0 {
            player_velocity.0.x -= direction.x * outward_speed;
            player_velocity.0.z -= direction.y * outward_speed;
        }
    }

    player_position.0.y = platform_position.y + PLATFORM_TOP_OFFSET + PLAYER_HALF_HEIGHT;
    // BevyのTransformビューをAvianの権威ある位置と同期させる。
    // スキル発動中はプレイヤーの移動更新が一時的に抑制されるため、
    // エレベーターがライダーを運んでいる間このTransformの更新を
    // それらに依存することはできない。
    player_transform.translation = player_position.0;
    // エレベーターの鉛直速度だけを合わせる。
    // プレイヤーの水平速度はそのまま残し、通常の移動操作を使えるようにする。
    player_velocity.0.y = platform_velocity.y;
}

/// キネマティックプラットフォームを経路上で直接位置積分して駆動し、
/// 物理速度の遅れで動きが止まらないようにする。
pub(crate) fn elevator_system(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    // クエスト未完了時の起動ゲート用。テスト等で未挿入なら従来通り動く。
    quest: Option<Res<QuestState>>,
    mut state: ResMut<ElevatorState>,
    mut blocked_log_timer: Local<f32>,
    mut platforms: Query<
        (&mut Transform, &mut Position, &mut LinearVelocity),
        With<ElevatorTransport>,
    >,
    players: Query<(Entity, &Position), (With<Player>, Without<ElevatorTransport>)>,
) {
    if !state.init_complete {
        return;
    }

    let (Some(_start), Some(destination), Some(platform_entity)) =
        (state.start, state.destination, state.platform)
    else {
        return;
    };

    let Some(phase) = state.phase else {
        return;
    };

    let Ok(platform) = platforms.get_mut(platform_entity) else {
        warn!("[Elevator] Platform entity missing elevator disabled");
        state.init_complete = false;
        state.platform = None;
        state.phase = None;
        return;
    };

    let (mut transform, mut position, mut linear_velocity) = platform;
    let platform_position = position.0;

    // ポーズメニュー中はプラットフォームの物理速度を凍結する。
    // 現在のフェーズと位置は変えず、メニューを閉じた後は
    // 下の通常のフェーズロジックが同じ目標への速度を計算する。
    if pause_menu.open {
        *linear_velocity = LinearVelocity::ZERO;
        return;
    }

    // デバッグ用にMovingフェーズ中のプラットフォーム位置をログ出力（1秒ごと）
    if state.phase == Some(ElevatorPhase::Moving) {
        state.moving_log_timer += time.delta_secs();
        if state.moving_log_timer >= 1.0 {
            info!(
                "[Elevator] Moving phase - Platform pos: {:?}, Target: {:?}",
                platform_position, destination
            );
            state.moving_log_timer = 0.0;
        }
    }

    let player_for_activation = players
        .single()
        .ok()
        .map(|(entity, position)| (entity, position.0));

    if phase == ElevatorPhase::Idle {
        let Some((player_entity, player_pos)) = player_for_activation else {
            *linear_velocity = LinearVelocity::ZERO;
            return;
        };

        let offset = player_pos - platform_position;
        let horizontal_distance = Vec2::new(offset.x, offset.z).length();
        let feet_gap =
            player_pos.y - PLAYER_HALF_HEIGHT - (platform_position.y + PLATFORM_TOP_OFFSET);

        // プレイヤーの足が実際にプラットフォームの高さに達してから開始する。
        // 以前の5m起動半径では、Avianがプラットフォームと安定して
        // 接触する前にエレベーターが動き始めることがあった。
        let is_standing_on_platform = horizontal_distance <= PLATFORM_RADIUS + PLAYER_HALF_EXTENT
            && (-0.25..=0.5).contains(&feet_gap);

        // クエストの「歩き回る」「木箱を壊す」が未完了の間は起動しない。
        // 先に進めてしまうと木箱ステップが永遠に未完了になり、
        // クエストが進行しなくなるため。
        let quest_unlocked = quest
            .as_ref()
            .is_none_or(|quest| quest_allows_elevator(quest));
        if is_standing_on_platform && !quest_unlocked {
            *blocked_log_timer += time.delta_secs();
            if *blocked_log_timer >= 3.0 {
                info!("[Elevator] quest steps incomplete; elevator stays idle");
                *blocked_log_timer = 0.0;
            }
            *linear_velocity = LinearVelocity::ZERO;
            return;
        }

        if is_standing_on_platform {
            // プラットフォーム速度を設定する「前に」ライダーを確保する。
            // 物理後のライダー検出がプレイヤーを拾うのを待つ間に
            // 最初の移動フレームを失うのを防ぐ。
            state.rider = Some(player_entity);
            state.last_platform_position = Some(platform_position);
            state.phase = Some(ElevatorPhase::Moving);
            info!("[Elevator] Rider acquired; started moving to destination");
        } else {
            *linear_velocity = LinearVelocity::ZERO;
            return;
        }
    }

    if state.phase == Some(ElevatorPhase::Arrived) {
        *linear_velocity = LinearVelocity::ZERO;
        // 行き過ぎを防ぐため目的地へ位置をスナップする
        if let Some(dest) = state.destination {
            let dist = position.0.distance(dest);
            if dist > 0.01 {
                transform.translation = dest;
                position.0 = dest;
            }
        }
        return;
    }

    let phase = state.phase.unwrap_or(ElevatorPhase::Idle);

    let target = match phase {
        ElevatorPhase::Moving => destination,
        ElevatorPhase::Idle | ElevatorPhase::Arrived => return,
    };

    let current = position.0;
    let offset = target - current;
    let distance = offset.length();
    let dt = time.delta_secs().max(f32::EPSILON);
    // 1フレームの移動量に上限を設け、delta-timeの急増で
    // プラットフォームがライダーの中へテレポートしないようにする。
    let step = (ELEVATOR_SPEED * dt).min(ARRIVAL_DISTANCE);

    // 残り距離が1回の移動ステップに収まる場合のみ到着とする。
    // ARRIVAL_DISTANCE以内からスナップするとプラットフォームが
    // ライダーの中へテレポートし、到着時にプレイヤーが床に
    // めり込んだままになることがあった。
    if distance <= step {
        transform.translation = target;
        position.0 = target;
        *linear_velocity = LinearVelocity::ZERO;
        state.phase = Some(ElevatorPhase::Arrived);
        info!("[Elevator] Arrived at {:?}", destination);
        return;
    }

    // 経路全体を直接の位置積分で駆動する。
    // LinearVelocityに頼ると物理が目的地付近で停滞した：
    // エンジンの速度→位置変換の遅れでプラットフォームが数フレーム
    // 凍結し（プレイヤーの移動だけが再開したように見える急停止）、
    // Position/Transformへ直接書き込む方が決定的であり、
    // かつての停滞回復パスと同じ仕組みである。
    let next_position = current + offset.normalize_or_zero() * step.min(distance);
    position.0 = next_position;
    transform.translation = next_position;
    *linear_velocity = LinearVelocity::ZERO;
}

