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

use super::attack::dragon_feet_offset;
use super::{DragonBehavior, DragonBehaviorState};
use crate::gameplay::{Dragon, PauseMenuState, Player};
use avian3d::prelude::*;
use bevy::prelude::*;

/// 遠い時の接近速度（m/s）。プレイヤーを追いかけて距離を詰める。
const APPROACH_SPEED: f32 = 4.5;
/// 適正距離での周回速度（m/s）。威嚇しつつ位置取りする速さ。
const CRUISE_SPEED: f32 = 2.4;
/// 近すぎる時の離脱速度（m/s）。Bite 圏内に留まり続けないよう後退する。
const RETREAT_SPEED: f32 = 3.2;
/// この距離より遠いと近づき、近いと離れる。
const PREFERRED_MIN_DIST: f32 = 4.0;
const PREFERRED_MAX_DIST: f32 = 9.0;
/// 障害物検出レイの長さ。
const WHISKER_LENGTH: f32 = 3.0;
/// 左右のヒゲレイの角度（ラジアン）。
const WHISKER_ANGLE: f32 = 0.7;
/// 足元の地面確認レイの深さ。
const GROUND_CHECK_DEPTH: f32 = 6.0;
/// 高度合わせ用の下向きレイの長さ。
const ALTITUDE_RAY_DEPTH: f32 = 80.0;
/// 高度を足元高さへ合わせる最大速度（m/s）。
/// 「飛んでいるドラゴンが降りてくる」動きが見える程度の緩やかさ。
const ALTITUDE_SPEED: f32 = 4.0;

/// 1フレーム分の移動量を受け渡すコンポーネント。
#[derive(Component, Default)]
pub(crate) struct DragonSteerPlan {
    step: Vec3,
    /// 足元が地面に接する原点高さへ向かう垂直移動量。
    vertical_step: f32,
}

/// プレイヤーとの距離帯を保つ移動方向と速度を返す。
/// 遠い時は速く接近、適正距離では緩やかに周回、近い時は離脱する。
/// 戻り値は (正規化前の方向, 速度 m/s)。距離がほぼ0なら (ZERO, 0)。
fn desired_move_direction(
    dragon_pos: Vec3,
    player_pos: Vec3,
    orbit_phase: f32,
) -> (Vec3, f32) {
    let to_player = Vec3::new(player_pos.x - dragon_pos.x, 0.0, player_pos.z - dragon_pos.z);
    let dist = to_player.length();
    if dist < 0.01 {
        return (Vec3::ZERO, 0.0);
    }
    let to_player_dir = to_player / dist;

    if dist > PREFERRED_MAX_DIST {
        (to_player_dir, APPROACH_SPEED)
    } else if dist < PREFERRED_MIN_DIST {
        (-to_player_dir, RETREAT_SPEED)
    } else {
        // 適正距離ではゆっくり周回する（orbit_phase で方向が時間と共に変わる）。
        let angle = orbit_phase * 0.35;
        let cos = angle.cos();
        let sin = angle.sin();
        // to_player_dir を垂直方向へ少し回転させた方向。
        let dir = Vec3::new(
            to_player_dir.x * cos - to_player_dir.z * sin,
            0.0,
            to_player_dir.x * sin + to_player_dir.z * cos,
        )
        .normalize_or_zero();
        (dir, CRUISE_SPEED)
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
    // ドラゴン原点は足元より DRAGON_FEET_OFFSET 上にあるため、
    // レイはその分深く届かせる必要がある。足元より
    // GROUND_CHECK_DEPTH 以上下にしか地面がない方向は
    // 「足元の支えがない縁」とみなして進行を止める。
    let ahead = origin + dir * (WHISKER_LENGTH * 0.7);
    let ray_origin = ahead + Vec3::Y * 1.0;
    let max_ground_distance = dragon_feet_offset() + 1.0 + GROUND_CHECK_DEPTH;
    let ground = spatial_query.cast_ray(
        ray_origin,
        Dir3::NEG_Y,
        max_ground_distance + 0.5,
        true,
        &filter,
    );
    !matches!(ground, Some(hit) if hit.distance <= max_ground_distance)
}

/// 足元が地面に接する原点高さへ向かう垂直移動量を返す。
/// ドラゴンの真下へレイを飛ばし、命中点 + `dragon_feet_offset()` を
/// 目標高さとする。地面が見つからない場合は 0（高度を変えない）。
fn altitude_step(
    spatial_query: &SpatialQuery,
    excluded: [Entity; 2],
    origin: Vec3,
    dt: f32,
) -> f32 {
    let filter = SpatialQueryFilter::from_excluded_entities(excluded);
    let Some(hit) = spatial_query.cast_ray(
        origin,
        Dir3::NEG_Y,
        ALTITUDE_RAY_DEPTH,
        true,
        &filter,
    ) else {
        return 0.0;
    };
    let ground_y = origin.y - hit.distance;
    let target_y = ground_y + dragon_feet_offset();
    (target_y - origin.y).clamp(-ALTITUDE_SPEED * dt, ALTITUDE_SPEED * dt)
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
        // Swoop 中は attack 側が高さを直接制御するため、ここでは触らない。
        if !matches!(
            behavior.state,
            DragonBehaviorState::Idle | DragonBehaviorState::Recover
        ) {
            plan.step = Vec3::ZERO;
            plan.vertical_step = 0.0;
            continue;
        }

        let origin = transform.translation;
        let excluded = [entity, player_entity];

        // 高度：足元が地面に接する高さへ滑らかに降りる/上がる。
        // スポーン直後の宙吊り状態からの降下もこれで実現する。
        plan.vertical_step = altitude_step(&spatial_query, excluded, origin, dt);

        let (mut dir, speed) = desired_move_direction(origin, player_pos, orbit_time);
        if dir.length_squared() < 0.001 {
            plan.step = Vec3::ZERO;
            continue;
        }
        dir = dir.normalize();
        // 障害物回避：正面が塞がれていたら、近い角度から順に
        // 空いている方位を探す。壁際で左右どちらも塞がっていても
        // さらに振れば抜け道があることが多く、完全停止を防ぐ。
        if direction_blocked(&spatial_query, excluded, origin, dir) {
            let to_player = Vec3::new(
                player_pos.x - origin.x,
                0.0,
                player_pos.z - origin.z,
            )
            .normalize_or_zero();
            // 候補角を「プレイヤー側を向く順」に並べて試す。
            let mut candidates: Vec<(f32, Vec3)> = [
                WHISKER_ANGLE * 1.6,
                -WHISKER_ANGLE * 1.6,
                WHISKER_ANGLE * 2.6,
                -WHISKER_ANGLE * 2.6,
                WHISKER_ANGLE * 3.6,
                -WHISKER_ANGLE * 3.6,
            ]
            .into_iter()
            .map(|angle| {
                let candidate = Quat::from_rotation_y(angle) * dir;
                (candidate.dot(to_player), candidate)
            })
            .collect();
            candidates.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

            let mut found = None;
            for (_, candidate) in candidates {
                if !direction_blocked(&spatial_query, excluded, origin, candidate) {
                    found = Some(candidate);
                    break;
                }
            }
            match found {
                Some(candidate) => dir = candidate,
                None => {
                    plan.step = Vec3::ZERO;
                    continue;
                }
            }
        }

        plan.step = dir * speed * dt;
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
        if plan.step.length_squared() < f32::EPSILON
            && plan.vertical_step.abs() < f32::EPSILON
        {
            continue;
        }
        let mut new_pos = transform.translation + plan.step;
        new_pos.y += plan.vertical_step;
        transform.translation = new_pos;
        position.0 = new_pos;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gameplay::PauseMenuState;
    use avian3d::prelude::PhysicsPlugins;
    use bevy::asset::{AssetApp, AssetPlugin};
    use bevy::ecs::system::RunSystemOnce;
    use bevy::MinimalPlugins;

    /// 平らな床の上で、ドラゴンがプレイヤーへ実際に近づくことを検証する。
    /// かつて地面確認レイがドラゴン原点（足元より約9.5m上）から
    /// 届かず全方向「縁」判定になり、永久に動かなかった不具合の回帰テスト。
    #[test]
    fn dragon_steers_toward_player_over_flat_ground() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            PhysicsPlugins::default(),
        ))
        .insert_resource(PauseMenuState::default())
        .init_resource::<Time<()>>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>();

        // 地面：天面が y=0 の大きな静的キューブ。
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(60.0, 2.0, 60.0),
            Transform::from_xyz(0.0, -1.0, 0.0),
            GlobalTransform::from_xyz(0.0, -1.0, 0.0),
            Position(Vec3::new(0.0, -1.0, 0.0)),
            Rotation::IDENTITY,
        ));

        // プレイヤー：ドラゴンの +X 方向 15m 先（適正帯 4〜9m より遠い）。
        app.world_mut().spawn((
            Player,
            Transform::from_xyz(15.0, 1.0, 0.0),
            GlobalTransform::from_xyz(15.0, 1.0, 0.0),
        ));

        // ドラゴン：原点は宙に浮いた状態から開始する。
        // 高度スナップにより足元高さ（地面+dragon_feet_offset）へ降りることを検証する。
        app.world_mut().spawn((
            Dragon,
            DragonSteerPlan::default(),
            DragonBehavior::default(),
            Transform::from_xyz(0.0, 9.5, 0.0),
            GlobalTransform::from_xyz(0.0, 9.5, 0.0),
            Position(Vec3::new(0.0, 9.5, 0.0)),
            Rotation::IDENTITY,
        ));

        // 物理の初期化と空間クエリの構築を数フレーム待つ。
        for _ in 0..5 {
            app.update();
        }

        // 約2秒分進める（16ms × 125フレーム）。
        // app.update() を使うと time_system が Time<()> を
        // Time<Real> 基準で上書きしてしまうため、システムを
        // 直接1回ずつ実行し、Time<()> を手動で進める。
        for _ in 0..125 {
            app.world_mut()
                .resource_mut::<Time<()>>()
                .advance_by(std::time::Duration::from_millis(16));
            let _ = app.world_mut().run_system_once(plan_dragon_steering);
            let _ = app.world_mut().run_system_once(apply_dragon_steering);
        }

        let dragon_pos = {
            let world = app.world_mut();
            let mut query = world.query_filtered::<&Transform, With<Dragon>>();
            query.single(world).unwrap().translation
        };

        // プレイヤーへ近づいていること（水平距離が初期15mより縮んでいる）。
        let horizontal = Vec2::new(dragon_pos.x - 15.0, dragon_pos.z).length();
        assert!(
            horizontal < 12.0,
            "ドラゴンがプレイヤーへ近づいていない: pos={dragon_pos:?}, dist={horizontal}"
        );
        // 宙吊りから降りて、足元が地面近くまで下がっていること。
        // （床の上面は y≈1、目標原点高さは約1.3。2秒で8m降りる。）
        assert!(
            dragon_pos.y < 3.0,
            "ドラゴンが地面へ降りていない: y={}",
            dragon_pos.y
        );
    }

    /// 適正距離（4〜9m）では回り込み、遠い時は接近する純粋関数の検証。
    #[test]
    fn desired_move_direction_respects_distance_bands() {
        let dragon = Vec3::new(0.0, 10.0, 0.0);

        // 遠い → プレイヤー方向へ接近速度。
        let (dir, speed) = desired_move_direction(dragon, Vec3::new(20.0, 0.0, 0.0), 0.0);
        assert!(dir.x > 0.9 && speed > CRUISE_SPEED);

        // 近い → 逆方向へ離脱。
        let (dir, speed) = desired_move_direction(dragon, Vec3::new(2.0, 0.0, 0.0), 0.0);
        assert!(dir.x < -0.9 && speed > CRUISE_SPEED);

        // 適正距離 → 速度は周回用で、進行方向はプレイヤー方向と垂直成分を持つ。
        let (dir, speed) = desired_move_direction(dragon, Vec3::new(7.0, 0.0, 0.0), 1.0);
        assert!((speed - CRUISE_SPEED).abs() < 0.001);
        assert!(dir.length() > 0.5);
    }
}
