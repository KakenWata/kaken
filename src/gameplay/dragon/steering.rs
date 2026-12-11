//! ドラゴンの非戦闘時の移動（簡易経路探索）。
//!
//! 完全なナビメッシュではなく、プレイヤーとの距離帯を保ちながら
//! 低速で立ち回る「ステアリング＋障害物回避」。
//! 前方のヒゲレイ（whisker）で壁・縁を検出し、進行方向を
//! 障害物の少ない側へ曲げる。戦闘行動（テレグラフ/攻撃/硬直）中は
//! 一切動かさない。
//!
//! `SpatialQuery` は内部で `&Position` を読むため、ドラゴンの
//! `&mut Position` を書くクエリと同じシステムに置けない（B0001）。
//! そのため「移動量の計算」（SpatialQuery 使用・読み取りのみ）と
//! 「Transform/Position への適用」（SpatialQuery 不使用）を
//! 2つのシステムに分けている。

use super::{DragonBehavior, DragonBehaviorState};
use crate::gameplay::{Dragon, PauseMenuState, Player};
use avian3d::prelude::*;
use bevy::prelude::*;

/// 立ち回りの移動速度（m/s）。ボスらしくゆっくり。
const STEER_SPEED: f32 = 1.6;
/// この距離より遠いと近づき、近いと離れる。
const PREFERRED_MIN_DIST: f32 = 5.0;
const PREFERRED_MAX_DIST: f32 = 10.0;
/// 障害物検出レイの長さ。
const WHISKER_LENGTH: f32 = 3.0;
/// 左右のヒゲレイの角度（ラジアン）。
const WHISKER_ANGLE: f32 = 0.7;
/// 足元の地面確認レイの深さ。
const GROUND_CHECK_DEPTH: f32 = 6.0;

/// 1フレーム分の移動量を受け渡すコンポーネント。
#[derive(Component, Default)]
pub(crate) struct DragonSteerPlan {
    step: Vec3,
}

/// プレイヤーとの距離帯を保つ移動方向を返す。
/// 距離が適正なら緩やかな周回、外なら近づく/離れる。
fn desired_move_direction(
    dragon_pos: Vec3,
    player_pos: Vec3,
    orbit_phase: f32,
) -> Vec3 {
    let to_player = Vec3::new(player_pos.x - dragon_pos.x, 0.0, player_pos.z - dragon_pos.z);
    let dist = to_player.length();
    if dist < 0.01 {
        return Vec3::ZERO;
    }
    let to_player_dir = to_player / dist;

    if dist > PREFERRED_MAX_DIST {
        to_player_dir
    } else if dist < PREFERRED_MIN_DIST {
        -to_player_dir
    } else {
        // 適正距離ではゆっくり周回する（orbit_phase で方向が時間と共に変わる）。
        let angle = orbit_phase * 0.35;
        let cos = angle.cos();
        let sin = angle.sin();
        // to_player_dir を垂直方向へ少し回転させた方向。
        Vec3::new(
            to_player_dir.x * cos - to_player_dir.z * sin,
            0.0,
            to_player_dir.x * sin + to_player_dir.z * cos,
        )
        .normalize_or_zero()
    }
}

/// 指定方向に障害物（壁・縁）があるか調べる。
/// 水平ヒゲレイ3本＋進行先の地面確認で判定する。
fn direction_blocked(
    spatial_query: &SpatialQuery,
    excluded: [Entity; 2],
    origin: Vec3,
    dir: Vec3,
) -> bool {
    let filter = SpatialQueryFilter::from_excluded_entities(excluded);

    // 進行方向の壁チェック（中央＋左右）。
    // 正面中央を先に調べ、壁に真正面から向かっている場合は
    // 左右のヒゲレイを撃たずに早期returnする（結果は同一）。
    for angle in [0.0, -WHISKER_ANGLE, WHISKER_ANGLE] {
        let whisker_dir = Quat::from_rotation_y(angle) * dir;
        let hit = spatial_query.cast_ray(
            origin + Vec3::Y * 2.0,
            Dir3::new(whisker_dir).unwrap_or(Dir3::X),
            WHISKER_LENGTH,
            true,
            &filter,
        );
        if hit.is_some() {
            return true;
        }
    }

    // 進行先に地面があるか（島や橋の縁から落ちないように）。
    let ahead = origin + dir * (WHISKER_LENGTH * 0.7);
    let ground = spatial_query.cast_ray(
        ahead + Vec3::Y * 1.0,
        Dir3::NEG_Y,
        GROUND_CHECK_DEPTH,
        true,
        &filter,
    );
    ground.is_none()
}

/// 非戦闘状態（Idle/Recover）での移動量を計算し、DragonSteerPlan に書き込む。
/// SpatialQuery を使うため Transform/Position の書き込みは行わない。
pub fn plan_dragon_steering(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    player_query: Query<(Entity, &GlobalTransform), (With<Player>, Without<Dragon>)>,
    mut dragon_query: Query<
        (Entity, &DragonBehavior, &Transform, &mut DragonSteerPlan),
        With<Dragon>,
    >,
) {
    if pause_menu.open {
        return;
    }
    let Ok((player_entity, player_transform)) = player_query.single() else {
        return;
    };
    let player_pos = player_transform.translation();
    let dt = time.delta_secs();
    let orbit_time = time.elapsed_secs();

    for (entity, behavior, transform, mut plan) in dragon_query.iter_mut() {
        // 戦闘行動中は動かさない（テレグラフ・攻撃・硬直・怯み）。
        if !matches!(
            behavior.state,
            DragonBehaviorState::Idle | DragonBehaviorState::Recover
        ) {
            plan.step = Vec3::ZERO;
            continue;
        }

        let origin = transform.translation;
        let mut dir = desired_move_direction(origin, player_pos, orbit_time);
        if dir.length_squared() < 0.001 {
            plan.step = Vec3::ZERO;
            continue;
        }
        dir = dir.normalize();

        let excluded = [entity, player_entity];
        // 障害物回避：正面が塞がれていたら左右どちらか空いている側へ。
        if direction_blocked(&spatial_query, excluded, origin, dir) {
            let left = Quat::from_rotation_y(WHISKER_ANGLE * 1.6) * dir;
            let right = Quat::from_rotation_y(-WHISKER_ANGLE * 1.6) * dir;
            let left_free = !direction_blocked(&spatial_query, excluded, origin, left);
            let right_free = !direction_blocked(&spatial_query, excluded, origin, right);
            dir = match (left_free, right_free) {
                (true, false) => left,
                (false, true) => right,
                (true, true) => {
                    // 両方空いているならプレイヤー側を優先。
                    let to_player = Vec3::new(
                        player_pos.x - origin.x,
                        0.0,
                        player_pos.z - origin.z,
                    )
                    .normalize_or_zero();
                    if left.dot(to_player) > right.dot(to_player) {
                        left
                    } else {
                        right
                    }
                }
                (false, false) => {
                    plan.step = Vec3::ZERO;
                    continue;
                }
            };
        }

        plan.step = dir * STEER_SPEED * dt;
    }
}

/// 計画された移動量を Transform/Position に適用する。
/// SpatialQuery を使わないため `&mut Position` を安全に書ける。
pub fn apply_dragon_steering(
    pause_menu: Res<PauseMenuState>,
    mut dragon_query: Query<
        (&DragonSteerPlan, &mut Transform, &mut Position),
        With<Dragon>,
    >,
) {
    if pause_menu.open {
        return;
    }

    for (plan, mut transform, mut position) in dragon_query.iter_mut() {
        if plan.step.length_squared() < f32::EPSILON {
            continue;
        }
        let new_pos = transform.translation + plan.step;
        transform.translation = new_pos;
        position.0 = new_pos;
    }
}
