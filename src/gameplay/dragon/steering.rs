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
use super::{
    DragonAct, DragonBehavior, DragonBehaviorProfile, DragonBehaviorState, DragonSpawnIntro,
};
use crate::gameplay::{Dragon, MIN_GROUND_NORMAL_Y, PauseMenuState, Player};
use avian3d::prelude::*;
use bevy::prelude::*;

/// 高度合わせ用の下向きレイの長さ。
const ALTITUDE_RAY_DEPTH: f32 = 80.0;
/// 高度を目標高さへ合わせる最大速度（m/s）。
/// 地上技のテレグラフ時間（最短でBiteの0.55秒）内に着地しきれる程度の速さ。
const ALTITUDE_SPEED: f32 = 5.0;
/// ドラゴンの飛行高度の絶対上限（ワールドY座標）。
/// `spawn_dragon` が着地位置+`DRAGON_MAX_FLIGHT_HEIGHT` を設定する。
/// デフォルトは実質無制限（セルフテスト等で未設定の場合）。
#[derive(Resource)]
pub struct DragonFlightCeiling {
    pub y: f32,
}

impl Default for DragonFlightCeiling {
    fn default() -> Self {
        Self { y: f32::MAX }
    }
}

/// 1フレーム分の移動量を受け渡すコンポーネント。
#[derive(Component, Default)]
pub(crate) struct DragonSteerPlan {
    step: Vec3,
    /// 足元が地面に接する原点高さへ向かう垂直移動量。
    vertical_step: f32,
}

impl DragonSteerPlan {
    pub(crate) fn movement_direction(&self) -> Option<Vec3> {
        let horizontal_step = Vec3::new(self.step.x, 0.0, self.step.z);
        (horizontal_step.length_squared() > 1e-4).then(|| horizontal_step.normalize())
    }
}

/// プレイヤーとの距離帯を保つ移動方向と速度を返す。
/// 遠い時は速く接近、適正距離では緩やかに周回、近い時は離脱する。
/// 戻り値は (正規化前の方向, 速度 m/s)。距離がほぼ0なら (ZERO, 0)。
fn desired_move_direction(
    dragon_pos: Vec3,
    player_pos: Vec3,
    orbit_phase: f32,
    profile: &DragonBehaviorProfile,
) -> (Vec3, f32) {
    let to_player = Vec3::new(
        player_pos.x - dragon_pos.x,
        0.0,
        player_pos.z - dragon_pos.z,
    );
    let dist = to_player.length();
    if dist < 0.01 {
        return (Vec3::ZERO, 0.0);
    }
    let to_player_dir = to_player / dist;

    if dist > profile.preferred_max_distance {
        (to_player_dir, profile.approach_speed)
    } else if dist < profile.preferred_min_distance {
        (-to_player_dir, profile.retreat_speed)
    } else {
        // 接線方向へ回り込みつつ少しずつ距離を詰め、一定半径の周回を避ける。
        // 一定間隔で旋回方向を反転して動きを読まれにくくする。
        let tangent = Vec3::new(-to_player_dir.z, 0.0, to_player_dir.x);
        let orbit_direction =
            if (orbit_phase / profile.orbit_turn_period.max(0.1)).floor() as i32 % 2 == 0 {
                1.0
            } else {
                -1.0
            };
        let inward_bias =
            profile.orbit_inward_bias + profile.orbit_inward_variation * (orbit_phase * 0.7).sin();
        let dir = (tangent * orbit_direction + to_player_dir * inward_bias).normalize_or_zero();
        (dir, profile.orbit_speed)
    }
}

fn collect_entity_and_children(
    root: Entity,
    children_query: &Query<&Children>,
    excluded: &mut Vec<Entity>,
) {
    excluded.push(root);
    if let Ok(children) = children_query.get(root) {
        excluded.extend(children.iter());
    }
}

/// 指定方向に障害物（壁・縁）があるか調べる。
/// 水平ヒゲレイ3本＋進行先の地面確認で判定する。
fn direction_blocked(
    spatial_query: &SpatialQuery,
    excluded: &[Entity],
    origin: Vec3,
    dir: Vec3,
    profile: &DragonBehaviorProfile,
) -> bool {
    let filter = SpatialQueryFilter::from_excluded_entities(excluded.iter().copied());

    // 進行方向の壁チェック（中央＋左右）。
    // 正面中央を先に調べ、壁に真正面から向かっている場合は
    // 左右のヒゲレイを撃たずに早期returnする（結果は同一）。
    for angle in [
        0.0,
        -profile.obstacle_probe_half_angle,
        profile.obstacle_probe_half_angle,
    ] {
        let whisker_dir = Quat::from_rotation_y(angle) * dir;
        let hit = spatial_query.cast_ray(
            origin + Vec3::Y * 2.0,
            Dir3::new(whisker_dir).unwrap_or(Dir3::X),
            profile.obstacle_probe_distance,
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
    // arena_edge_lookahead 以上下にしか地面がない方向は
    // 「足元の支えがない縁」とみなして進行を止める。
    let ahead = origin + dir * (profile.obstacle_probe_distance * 0.7);
    let ray_origin = ahead + Vec3::Y * 1.0;
    let max_ground_distance = dragon_feet_offset() + 1.0 + profile.arena_edge_lookahead;
    let ground = spatial_query.cast_ray(
        ray_origin,
        Dir3::NEG_Y,
        max_ground_distance + 0.5,
        true,
        &filter,
    );
    !matches!(ground, Some(hit) if hit.distance <= max_ground_distance)
}

/// 現在の行動状態で目指すべき高度オフセットを返す。
/// `Some(高さ)` = その高さへ高度合わせを行う、`None` = 高度を変えない
/// （Swoop の攻撃中は DragonSwoop が、Stagger 中は現在高度を保持する）。
/// `grounded_timer` が残っている間は Idle/Recover でも接地を維持し、
/// 地上技の着地時間を延ばしてプレイヤーの反撃隙にする。
fn altitude_target_offset(
    state: DragonBehaviorState,
    grounded_timer: f32,
    preferred_flight_height: f32,
) -> Option<f32> {
    match state {
        // 待機・回復は原則飛行。地上技の着地タイマーが残っている間だけ
        // 接地を維持する（回復後もしばらく地上に留まる）。
        // 地上技（噛みつき/尻尾払い/突進）のテレグラフと攻撃中は接地する
        // （テレグラフ中に降下＝着地の予告）。
        DragonBehaviorState::Idle | DragonBehaviorState::Recover => Some(if grounded_timer > 0.0 {
            dragon_feet_offset()
        } else {
            preferred_flight_height
        }),
        DragonBehaviorState::Telegraph(act) | DragonBehaviorState::Attack(act) => match act {
            DragonAct::Breath => Some(preferred_flight_height),
            // 急降下の攻撃中は DragonSwoop が高さを直接制御する。
            DragonAct::Swoop if matches!(state, DragonBehaviorState::Attack(_)) => None,
            DragonAct::Swoop => Some(preferred_flight_height),
            _ => Some(dragon_feet_offset()),
        },
        DragonBehaviorState::Stagger => None,
    }
}

/// 真下の地面に対して目標高さへ向かう垂直移動量を返す。
/// `target_offset` は地面からの高さ[m]（`dragon_feet_offset()` または飛行高度）。
/// 地面が見つからない場合は 0（高度を変えない）。
fn altitude_step(
    spatial_query: &SpatialQuery,
    excluded: &[Entity],
    origin: Vec3,
    dt: f32,
    target_offset: f32,
) -> f32 {
    let filter = SpatialQueryFilter::from_excluded_entities(excluded.iter().copied());
    let Some(hit) = spatial_query.cast_ray(origin, Dir3::NEG_Y, ALTITUDE_RAY_DEPTH, true, &filter)
    else {
        return 0.0;
    };
    // 壁や岩などの急な面を「地面」と誤認して這い上がらないよう、
    // 法線が十分上向きの面だけを地面として扱う。
    if hit.normal.y < MIN_GROUND_NORMAL_Y {
        return 0.0;
    }
    let ground_y = origin.y - hit.distance;
    let target_y = ground_y + target_offset;
    (target_y - origin.y).clamp(-ALTITUDE_SPEED * dt, ALTITUDE_SPEED * dt)
}

/// 非戦闘状態（Idle/Recover）での移動量を計算し、DragonSteerPlan に書き込む。
/// SpatialQuery を使うため Transform/Position の書き込みは行わない。
pub fn plan_dragon_steering(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    player_query: Query<(Entity, &GlobalTransform), (With<Player>, Without<Dragon>)>,
    children_query: Query<&Children>,
    mut dragon_query: Query<
        (Entity, &DragonBehavior, &Transform, &mut DragonSteerPlan),
        (With<Dragon>, Without<DragonSpawnIntro>),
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

    for (entity, behavior, transform, mut plan) in dragon_query.iter_mut() {
        let orbit_time = behavior.orbit_phase;
        let origin = transform.translation;
        let mut excluded = Vec::with_capacity(20);
        collect_entity_and_children(entity, &children_query, &mut excluded);
        collect_entity_and_children(player_entity, &children_query, &mut excluded);

        // 高度：行動状態に応じて飛行高度か接地かを目指す。
        // 待機・回復・ブレスは飛行し、地上技のテレグラフ/攻撃中は
        // 接地する（テレグラフ中の降下がそのまま着地の予告になる）。
        // 接地タイマーが残る間は Idle/Recover でも接地を維持し、
        // 着地時間を延ばす。Swoop の攻撃中と Stagger 中は高さを変えない。
        // 飛行中は高度目標に緩やかな上下動を載せ、一定高度の
        // 円運動に見えないようにする（位置を位相シードに使う）。
        // 振幅は direction_blocked の地面確認レイが届く範囲
        // （原点+1m から足元+arena_edge_lookahead まで）に収める。
        let phase = origin.x * 0.7 + origin.z * 1.3;
        let altitude_bob = if matches!(
            behavior.state,
            DragonBehaviorState::Idle | DragonBehaviorState::Recover
        ) && behavior.grounded_timer <= 0.0
        {
            (orbit_time * 0.6 + phase).sin() * behavior.profile.flight_height_bob
        } else {
            0.0
        };
        plan.vertical_step = altitude_target_offset(
            behavior.state,
            behavior.grounded_timer,
            behavior.profile.preferred_flight_height,
        )
        .map(|offset| altitude_step(&spatial_query, &excluded, origin, dt, offset + altitude_bob))
        .unwrap_or(0.0);

        // 戦闘行動中は水平移動しない（テレグラフ・攻撃・硬直・怯み）。
        // Swoop 中は attack 側が位置を直接制御するため、ここでは触らない。
        if !matches!(
            behavior.state,
            DragonBehaviorState::Idle | DragonBehaviorState::Recover
        ) {
            plan.step = Vec3::ZERO;
            continue;
        }

        // 接地中（地上技の着地〜余韻タイマーが残っている間）は
        // 水平移動しない。プロシージャル脚アニメには歩行サイクルが
        // 無いため、地上を滑って見えるのを防ぐ意味もある。
        // 高度合わせ（vertical_step）は上で計算済みなので接地は維持される。
        if behavior.grounded_timer > 0.0 {
            plan.step = Vec3::ZERO;
            continue;
        }

        let (mut dir, speed) =
            desired_move_direction(origin, player_pos, orbit_time, &behavior.profile);
        if dir.length_squared() < 0.001 {
            plan.step = Vec3::ZERO;
            continue;
        }
        dir = dir.normalize();
        // 障害物回避：正面が塞がれていたら、近い角度から順に
        // 空いている方位を探す。壁際で左右どちらも塞がっていても
        // さらに振れば抜け道があることが多く、完全停止を防ぐ。
        if direction_blocked(&spatial_query, &excluded, origin, dir, &behavior.profile) {
            let to_player = Vec3::new(player_pos.x - origin.x, 0.0, player_pos.z - origin.z)
                .normalize_or_zero();
            // 候補角を「プレイヤー側を向く順」に並べて試す。
            let mut candidates: Vec<(f32, Vec3)> = [
                behavior.profile.obstacle_probe_half_angle * 1.6,
                -behavior.profile.obstacle_probe_half_angle * 1.6,
                behavior.profile.obstacle_probe_half_angle * 2.6,
                -behavior.profile.obstacle_probe_half_angle * 2.6,
                behavior.profile.obstacle_probe_half_angle * 3.6,
                -behavior.profile.obstacle_probe_half_angle * 3.6,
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
                if !direction_blocked(
                    &spatial_query,
                    &excluded,
                    origin,
                    candidate,
                    &behavior.profile,
                ) {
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

        // 速度を緩やかに増減させ（surge and glide）、
        // 等速の単調な動きに見えないようにする。
        let speed_var = 0.85 + 0.3 * (orbit_time * 0.8 + phase).sin();
        plan.step = dir * speed * speed_var * dt;
    }
}

/// 計画された移動量を Transform/Position に適用する。
/// SpatialQuery を使わないため `&mut Position` を安全に書ける。
pub fn apply_dragon_steering(
    pause_menu: Res<PauseMenuState>,
    ceiling: Option<Res<DragonFlightCeiling>>,
    mut dragon_query: Query<
        (&DragonSteerPlan, &mut Transform, &mut Position),
        (With<Dragon>, Without<DragonSpawnIntro>),
    >,
) {
    if pause_menu.open {
        return;
    }

    for (plan, mut transform, mut position) in dragon_query.iter_mut() {
        let mut new_pos = transform.translation + plan.step;
        new_pos.y += plan.vertical_step;
        // 飛行高度の上限：これより上には行けない
        // （Swoop の弧・スタッガー・誤検出した地面への上昇を含む）。
        // 移動量がゼロでも既に上限超過なら引き戻す。
        // リソース未設定（テスト等）の場合は実質無制限。
        let ceiling_y = ceiling.as_ref().map_or(f32::MAX, |c| c.y);
        new_pos.y = new_pos.y.min(ceiling_y);
        if new_pos == transform.translation {
            continue;
        }
        transform.translation = new_pos;
        position.0 = new_pos;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gameplay::PauseMenuState;
    use avian3d::prelude::PhysicsPlugins;
    use bevy::MinimalPlugins;
    use bevy::asset::{AssetApp, AssetPlugin};
    use bevy::ecs::system::RunSystemOnce;

    /// 平らな床の上で、ドラゴンがプレイヤーへ実際に近づき、
    /// 飛行高度へ移ることを検証する。
    /// かつて地面確認レイがドラゴン原点から届かず全方向「縁」判定に
    /// なり永久に動かなかった不具合の回帰テスト。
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
        let dragon_entity = app
            .world_mut()
            .spawn((
                Dragon,
                DragonSteerPlan::default(),
                DragonBehavior::default(),
                RigidBody::Static,
                Transform::from_xyz(0.0, 9.5, 0.0).with_scale(Vec3::splat(0.5)),
                GlobalTransform::from(
                    Transform::from_xyz(0.0, 9.5, 0.0).with_scale(Vec3::splat(0.5)),
                ),
                Position(Vec3::new(0.0, 9.5, 0.0)),
                Rotation::IDENTITY,
            ))
            .id();
        // 実際のドラゴンと同じ腹部・脚の子コライダーを置く。
        // ステアリングレイはこの内側から始まるため、子も除外しないと移動を妨げる。
        app.world_mut().spawn((
            Collider::cuboid(6.0, 7.0, 12.0),
            Transform::from_xyz(0.0, 3.5, 0.5),
            GlobalTransform::default(),
            ChildOf(dragon_entity),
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
        // 2秒で約14m降下/上昇するので飛行高度へ届く。
        let flight_height = DragonBehaviorProfile::default().preferred_flight_height;
        assert!(
            (dragon_pos.y - flight_height).abs() < 1.5,
            "ドラゴンが飛行高度へ移っていない: y={}",
            dragon_pos.y
        );
    }

    /// 適正距離（4〜9m）では回り込み、遠い時は接近する純粋関数の検証。
    #[test]
    fn desired_move_direction_respects_distance_bands() {
        let dragon = Vec3::new(0.0, 10.0, 0.0);
        let profile = DragonBehaviorProfile::default();

        // 遠い → プレイヤー方向へ接近速度。
        let (dir, speed) = desired_move_direction(dragon, Vec3::new(20.0, 0.0, 0.0), 0.0, &profile);
        assert!(dir.x > 0.9 && (speed - profile.approach_speed).abs() < 0.001);

        // 近い → 逆方向へ離脱。
        let (dir, speed) = desired_move_direction(dragon, Vec3::new(2.0, 0.0, 0.0), 0.0, &profile);
        assert!(dir.x < -0.9 && speed > profile.orbit_speed);

        // 適正距離 → 速度は周回用で、進行方向はプレイヤー方向と垂直成分を持つ。
        let (dir, speed) = desired_move_direction(dragon, Vec3::new(7.0, 0.0, 0.0), 1.0, &profile);
        assert!((speed - profile.orbit_speed).abs() < 0.001);
        assert!(dir.length() > 0.5);

        let mut patient_profile = profile.clone();
        patient_profile.preferred_max_distance = 12.0;
        let (_, speed) =
            desired_move_direction(dragon, Vec3::new(10.0, 0.0, 0.0), 1.0, &patient_profile);
        assert!((speed - patient_profile.orbit_speed).abs() < 0.001);
    }

    #[test]
    fn dragon_orbit_reverses_and_keeps_closing_pressure() {
        let dragon = Vec3::new(0.0, 10.0, 0.0);
        let player = Vec3::new(7.0, 0.0, 0.0);
        let profile = DragonBehaviorProfile::default();

        // orbit_turn_period = 10.0s なので、0〜10s が第1区間（方向A）、
        // 10〜20s が第2区間（方向B）。1.0 と 11.0 で反転を確認する。
        let (first_dir, _) = desired_move_direction(dragon, player, 1.0, &profile);
        let (reversed_dir, _) = desired_move_direction(dragon, player, 11.0, &profile);

        assert!(first_dir.z * reversed_dir.z < 0.0);
        assert!(first_dir.x > 0.0 && reversed_dir.x > 0.0);
    }

    #[test]
    fn dragon_faces_its_movement_direction_with_a_bounded_turn() {
        let mut app = App::new();
        app.insert_resource(PauseMenuState::default())
            .insert_resource(Time::<()>::default());
        app.world_mut().spawn((
            Player,
            GlobalTransform::from_translation(Vec3::new(0.0, 0.0, 10.0)),
        ));
        app.world_mut().spawn((
            Dragon,
            super::super::DragonActCues::default(),
            // update_dragon_facing には DragonBehavior が必要（状態別旋回速度）。
            super::super::DragonBehavior::default(),
            DragonSteerPlan {
                step: Vec3::X,
                vertical_step: 0.0,
            },
            Transform::default(),
        ));

        app.world_mut()
            .resource_mut::<Time<()>>()
            .advance_by(std::time::Duration::from_millis(100));
        app.world_mut()
            .run_system_once(super::super::presentation::update_dragon_facing)
            .unwrap();

        let rotation = {
            let world = app.world_mut();
            let mut query = world.query_filtered::<&Transform, With<Dragon>>();
            query.single(world).unwrap().rotation
        };
        let forward = rotation * Vec3::Z;
        let turned_angle = Quat::IDENTITY.angle_between(rotation);

        assert!(forward.x > 0.1 && forward.z > 0.8);
        assert!(turned_angle <= DRAGON_TURN_TEST_MAX_ANGLE);
    }

    // turn_speed=2.0 rad/s、dt=100ms の場合の最大旋回量。
    // t = dt * turn_speed / angle_diff = 0.1 * 2.0 / 1.57 ≈ 0.127
    // 実際の回転 ≈ 0.2 rad。0.25 に余裕を持たせる。
    const DRAGON_TURN_TEST_MAX_ANGLE: f32 = 0.25;
}
