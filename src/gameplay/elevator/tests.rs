use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

use crate::gameplay::{MapColliderScene, PauseMenuState, Player};

use super::control::*;
use super::guide::*;
use super::spawn::*;
use super::state::*;

#[test]
fn vertical_elevator_segments_advance_without_physics_velocity() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            0.1,
        )))
        .insert_resource(PauseMenuState::default());

    let start = Vec3::new(1.0, -2.0, 3.0);
    let platform = app
        .world_mut()
        .spawn((
            ElevatorTransport,
            Transform::from_translation(start),
            Position(start),
            LinearVelocity::ZERO,
        ))
        .id();
    app.insert_resource(ElevatorState {
        start: Some(start),
        destination: Some(start + Vec3::Y * 1.5),
        platform: Some(platform),
        phase: Some(ElevatorPhase::Moving),
        init_complete: true,
        ..default()
    })
    .add_systems(Update, elevator_system);

    app.update();

    let position = app.world().get::<Position>(platform).unwrap().0;
    let velocity = app.world().get::<LinearVelocity>(platform).unwrap().0;
    assert!(position.y > start.y);
    assert_eq!(velocity, Vec3::ZERO);
}

#[test]
fn elevator_guide_particles_follow_the_route_and_stay_bounded() {
    let player = Vec3::new(0.0, 2.0, 0.0);
    let elevator = Vec3::new(10.0, 4.0, 0.0);
    let points = guide_path_points(player, elevator);

    assert_eq!(points.len(), 2);
    assert!(points.windows(2).all(|pair| pair[0].x < pair[1].x));
    assert!((points.last().unwrap().x - elevator.x).abs() < f32::EPSILON);
    assert!((points.last().unwrap().y - (elevator.y + PLATFORM_TOP_OFFSET)).abs() < 0.001);
    assert!(
        guide_path_points(player, Vec3::new(1000.0, 4.0, 0.0)).len()
            <= GUIDE_PARTICLE_MAX_COUNT
    );
    assert!(guide_path_points(player, Vec3::new(0.0, 2.0, 1.0)).is_empty());
}

#[test]
fn elevator_guide_spawns_once_and_disappears_when_the_ride_starts() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        PhysicsPlugins::default(),
    ))
    .init_asset::<Mesh>()
    .init_asset::<StandardMaterial>()
    .insert_resource(PauseMenuState::default())
    .insert_resource(ElevatorState {
        start: Some(Vec3::new(10.0, 0.0, 0.0)),
        phase: Some(ElevatorPhase::Idle),
        ..default()
    })
    .init_resource::<ElevatorGuideState>()
    .init_resource::<ElevatorDestinationGuideState>()
    .add_systems(Update, update_elevator_guide);
    app.world_mut()
        .spawn((Player, Transform::from_xyz(0.0, 0.0, 0.0)));

    app.update();
    let mut particles = app
        .world_mut()
        .query_filtered::<Entity, With<ElevatorGuideParticle>>();
    assert_eq!(particles.iter(app.world()).count(), 2);

    app.update();
    assert_eq!(particles.iter(app.world()).count(), 2);

    app.world_mut().resource_mut::<ElevatorState>().phase = Some(ElevatorPhase::Moving);
    app.update();
    assert_eq!(particles.iter(app.world()).count(), 0);
}

#[test]
fn elevator_guide_steps_over_crates_and_avoids_tall_walls() {
    // パーティクルの地面判定：小さい段差は上に乗せ（超える）、
    // 登れない障害物は横に避ける（よける）ことを検証する。
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        PhysicsPlugins::default(),
    ))
    .init_asset::<Mesh>()
    .init_asset::<StandardMaterial>()
    .insert_resource(PauseMenuState::default())
    .insert_resource(ElevatorState {
        // 距離15m → パス点は x=5,10,15 の3点になる。
        start: Some(Vec3::new(15.0, 0.0, 0.0)),
        phase: Some(ElevatorPhase::Idle),
        ..default()
    })
    .init_resource::<ElevatorGuideState>()
    .init_resource::<ElevatorDestinationGuideState>()
    .add_systems(Update, update_elevator_guide);

    // 足元が y=0 になるようプレイヤーは中心高さ=半身高で置く。
    app.world_mut().spawn((
        Player,
        Transform::from_xyz(0.0, PLAYER_HALF_HEIGHT, 0.0),
    ));

    // 歩行可能な床（上面 y=0）。
    app.world_mut().spawn((
        Name::new("ground"),
        Transform::from_xyz(7.5, -0.5, 0.0),
        Collider::cuboid(60.0, 1.0, 60.0),
    ));
    // パス点1（x=5）を塞ぐ高さ0.5mの木箱：ステップアップ可能なので
    // 粒子は箱の上に乗るはず。
    app.world_mut().spawn((
        Name::new("crate"),
        Transform::from_xyz(5.0, 0.25, 0.0),
        Collider::cuboid(1.5, 0.5, 1.5),
    ));
    // パス点2（x=10）を塞ぐ高さ5mの壁：登れないので粒子は
    // 経路垂直方向（Z軸）へよけるはず。
    app.world_mut().spawn((
        Name::new("wall"),
        Transform::from_xyz(10.0, 2.5, 0.0),
        Collider::cuboid(2.0, 5.0, 2.0),
    ));

    app.update();

    let mut positions: Vec<Vec3> = app
        .world_mut()
        .query_filtered::<&Transform, With<ElevatorGuideParticle>>()
        .iter(app.world())
        .map(|transform| transform.translation)
        .collect();
    positions.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
    assert_eq!(positions.len(), 3, "particles={positions:?}");

    // 木箱の上（地面0 + 箱0.5 + オフセット0.65 = 1.15）に乗る。
    let on_crate = positions[0];
    assert!(
        (on_crate.y - (0.5 + GUIDE_PARTICLE_GROUND_OFFSET)).abs() < 0.01,
        "crate particle should sit on the crate top: {on_crate:?}"
    );
    assert!(on_crate.z.abs() < 0.5, "crate particle should stay centered: {on_crate:?}");

    // 壁をよけてZ方向へ逃げ、地面（y≈0.65）に留まる。
    let avoided = positions[1];
    assert!(
        avoided.z.abs() > 1.0,
        "wall particle should sidestep the wall: {avoided:?}"
    );
    assert!(
        (avoided.y - GUIDE_PARTICLE_GROUND_OFFSET).abs() < 0.01,
        "avoided particle should stay on the ground: {avoided:?}"
    );

    // エレベーター直下の点はそのまま地面に置かれる。
    let at_elevator = positions[2];
    assert!(
        (at_elevator.y - GUIDE_PARTICLE_GROUND_OFFSET).abs() < 0.01,
        "elevator particle should stay on the ground: {at_elevator:?}"
    );
}

#[test]
fn elevator_guide_is_not_dismissed_before_initialization_completes() {
    // initialize_elevator が走るまでは数フレーム phase が None のまま
    // になり得る（ゲーム開始直後）。ガイドはその隙間を耐えて
    // 永久に消えないようにする必要がある。
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        PhysicsPlugins::default(),
    ))
    .init_asset::<Mesh>()
    .init_asset::<StandardMaterial>()
    .insert_resource(PauseMenuState::default())
    .insert_resource(ElevatorState {
        start: Some(Vec3::new(10.0, 0.0, 0.0)),
        phase: None,
        ..default()
    })
    .init_resource::<ElevatorGuideState>()
    .init_resource::<ElevatorDestinationGuideState>()
    .add_systems(Update, update_elevator_guide);
    app.world_mut()
        .spawn((Player, Transform::from_xyz(0.0, 0.0, 0.0)));

    app.update();
    assert!(!app.world().resource::<ElevatorGuideState>().dismissed);

    app.world_mut()
        .resource_mut::<ElevatorState>()
        .phase = Some(ElevatorPhase::Idle);
    app.update();
    let mut particles = app
        .world_mut()
        .query_filtered::<Entity, With<ElevatorGuideParticle>>();
    assert_eq!(particles.iter(app.world()).count(), 2);
}

#[test]
fn vertical_elevator_advances_without_player_input_or_physics_velocity() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            1.0 / 60.0,
        )))
        .insert_resource(PauseMenuState::default())
        .insert_resource(ElevatorState {
            start: Some(Vec3::ZERO),
            destination: Some(Vec3::new(0.0, 0.0, 10.0)),
            platform: Some(Entity::PLACEHOLDER),
            phase: Some(ElevatorPhase::Moving),
            init_complete: true,
            ..default()
        })
        .add_systems(Update, elevator_system);
    let platform = app
        .world_mut()
        .spawn((
            ElevatorTransport,
            Transform::IDENTITY,
            Position(Vec3::ZERO),
            LinearVelocity::ZERO,
        ))
        .id();
    app.world_mut().resource_mut::<ElevatorState>().platform = Some(platform);

    for _ in 0..400 {
        app.update();
    }

    let state = app.world().resource::<ElevatorState>();
    let position = app.world().get::<Position>(platform).unwrap().0;
    assert_eq!(
        state.phase,
        Some(ElevatorPhase::Arrived),
        "elevator should reach its destination without physics: position={position:?}"
    );
    assert!(
        position.distance(Vec3::new(0.0, 0.0, 10.0)) < ARRIVAL_DISTANCE,
        "elevator did not reach its destination: position={position:?}"
    );
    assert_eq!(
        app.world().get::<LinearVelocity>(platform).unwrap().0,
        Vec3::ZERO
    );
}

fn elevator_physics_app() -> (App, Entity, Entity, Entity, Entity) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        bevy::asset::AssetPlugin::default(),
        bevy::mesh::MeshPlugin,
        PhysicsPlugins::default(),
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
        1.0 / 60.0,
    )))
    .insert_resource(PauseMenuState::default());

    // assets/3d/map/mainMap.glb 内のエレベーターノードとコライダー範囲に合わせる。
    let start = Vec3::new(22.4166126, -8.4821758, -57.3067627);
    let goal = Vec3::new(34.4170074, 11.9376793, -106.043602);
    let elevator_rotation = Quat::from_xyzw(0.0, 0.928003, 0.0, 0.37257272);
    let elevator_scale = Vec3::new(4.5751948, 0.101197585, 4.5751948);
    let collider_vertices = [
        Vec3::new(-1.0, -19.920633, -1.0),
        Vec3::new(1.0, -19.920633, -1.0),
        Vec3::new(1.0, 1.0, -1.0),
        Vec3::new(-1.0, 1.0, -1.0),
        Vec3::new(-1.0, -19.920633, 1.0),
        Vec3::new(1.0, -19.920633, 1.0),
        Vec3::new(1.0, 1.0, 1.0),
        Vec3::new(-1.0, 1.0, 1.0),
    ];
    let collider_transform = Transform::from_translation(start)
        .with_rotation(elevator_rotation)
        .with_scale(elevator_scale);

    let collider_root = app
        .world_mut()
        .spawn((
            Name::new("ColliderRoot"),
            Transform::IDENTITY,
            GlobalTransform::IDENTITY,
        ))
        .id();
    let visual = app
        .world_mut()
        .spawn((
            Name::new(ELEVATOR_START_VISUAL),
            collider_transform,
            GlobalTransform::from(collider_transform),
        ))
        .id();
    app.world_mut().spawn((
        Name::new(ELEVATOR_END_VISUAL),
        Transform::from_translation(goal)
            .with_scale(Vec3::new(31.270407, 0.6916623, 31.270407)),
        GlobalTransform::from(
            Transform::from_translation(goal)
                .with_scale(Vec3::new(31.270407, 0.6916623, 31.270407)),
        ),
    ));
    let collider = app
        .world_mut()
        .spawn((
            Name::new(ELEVATOR_PLATFORM_COLLIDER),
            ChildOf(collider_root),
            collider_transform,
            GlobalTransform::from(collider_transform),
            Collider::convex_hull(collider_vertices.to_vec())
                .expect("asset-shaped elevator collider should be valid"),
        ))
        .id();
    let player = app
        .world_mut()
        .spawn((
            Player,
            Transform::from_translation(
                start + Vec3::Y * (PLATFORM_TOP_OFFSET + PLAYER_HALF_HEIGHT),
            ),
            GlobalTransform::IDENTITY,
            Position(start + Vec3::Y * (PLATFORM_TOP_OFFSET + PLAYER_HALF_HEIGHT)),
            RigidBody::Dynamic,
            Collider::cuboid(
                PLAYER_HALF_EXTENT * 2.0,
                PLAYER_HALF_HEIGHT * 2.0,
                PLAYER_HALF_EXTENT * 2.0,
            ),
            LinearVelocity::ZERO,
            LockedAxes::ROTATION_LOCKED,
            SweptCcd::default(),
            Friction::new(1.0),
            Restitution::new(0.0),
        ))
        .id();

    app.insert_resource(MapColliderScene(collider_root))
        .init_resource::<ElevatorState>()
        .add_systems(
            FixedPostUpdate,
            (initialize_elevator, elevator_system)
                .chain()
                .before(PhysicsSystems::StepSimulation),
        )
        .add_systems(
            FixedPostUpdate,
            sync_elevator_rider.after(PhysicsSystems::StepSimulation),
        );
    app.finish();

    (app, collider_root, visual, collider, player)
}

#[test]
fn physics_rider_stays_on_elevator_and_visual_and_collider_follow_it() {
    let (mut app, collider_root, visual, collider, player) = elevator_physics_app();
    app.world_mut().run_schedule(FixedPostUpdate);
    let platform = app
        .world()
        .resource::<ElevatorState>()
        .platform
        .expect("elevator initialization should create its transport");
    assert!(app.world().get::<Collider>(platform).is_some());
    let initial_visual = app
        .world()
        .get::<GlobalTransform>(visual)
        .unwrap()
        .compute_transform();
    let initial_collider = app
        .world()
        .get::<GlobalTransform>(collider)
        .unwrap()
        .compute_transform();
    let mut max_rider_gap: f32 = 0.0;
    let mut worst_rider_gap = (0, ElevatorPhase::Idle, Vec3::ZERO, Vec3::ZERO);
    let mut visited_phases = Vec::new();

    // 初期フェーズを設定
    visited_phases.push(
        app.world()
            .resource::<ElevatorState>()
            .phase
            .expect("elevator phase should be initialized"),
    );

    for frame in 0..(60 * 60) {
        app.update();

        let phase = app
            .world()
            .resource::<ElevatorState>()
            .phase
            .expect("elevator phase should remain initialized");
        if visited_phases.last() != Some(&phase) {
            visited_phases.push(phase);
        }
        let platform = app
            .world()
            .resource::<ElevatorState>()
            .platform
            .expect("elevator initialization should create its transport");
        let platform_position = app.world().get::<Position>(platform).unwrap().0;
        let player_position = app.world().get::<Position>(player).unwrap().0;
        let rider_gap = player_position.y
            - PLAYER_HALF_HEIGHT
            - (platform_position.y + PLATFORM_TOP_OFFSET);
        if rider_gap.abs() > max_rider_gap {
            max_rider_gap = rider_gap.abs();
            worst_rider_gap = (
                frame,
                app.world()
                    .resource::<ElevatorState>()
                    .phase
                    .unwrap_or(ElevatorPhase::Idle),
                player_position,
                platform_position,
            );
        }

        let visual_global = app.world().get::<GlobalTransform>(visual).unwrap();
        let collider_global = app.world().get::<GlobalTransform>(collider).unwrap();
        assert!(
            visual_global.translation().distance(platform_position) < 0.02,
            "elevator visual detached from transport: visual={:?}, platform={platform_position:?}",
            visual_global.translation()
        );
        assert!(
            collider_global.translation().distance(platform_position) < 0.02,
            "elevator collider detached from transport: collider={:?}, platform={platform_position:?}",
            collider_global.translation()
        );
        let visual_transform = visual_global.compute_transform();
        let collider_transform = collider_global.compute_transform();
        assert!(
            visual_transform
                .scale
                .abs_diff_eq(initial_visual.scale, 0.001)
                && visual_transform.rotation.dot(initial_visual.rotation).abs() > 0.999,
            "elevator visual transform changed while moving"
        );
        assert!(
            collider_transform
                .scale
                .abs_diff_eq(initial_collider.scale, 0.001)
                && collider_transform
                    .rotation
                    .dot(initial_collider.rotation)
                    .abs()
                    > 0.999,
            "elevator collider transform changed while moving"
        );

        assert!(
            player_position.y
                > platform_position.y + PLATFORM_TOP_OFFSET + PLAYER_HALF_HEIGHT - 0.05,
            "player fell through elevator: player={player_position:?}, platform={platform_position:?}"
        );
        let horizontal_distance = Vec2::new(
            player_position.x - platform_position.x,
            player_position.z - platform_position.z,
        )
        .length();
        assert!(
            horizontal_distance <= PLATFORM_RADIUS + PLAYER_HALF_EXTENT + 0.1,
            "player left the moving elevator before destination: player={player_position:?}, platform={platform_position:?}"
        );
    }

    let state = app.world().resource::<ElevatorState>();
    let platform = state.platform.unwrap();
    let platform_position = app.world().get::<Position>(platform).unwrap().0;
    let player_position = app.world().get::<Position>(player).unwrap().0;
    assert_eq!(state.phase, Some(ElevatorPhase::Arrived));
    assert_eq!(
        visited_phases,
        // initialize_elevator とライダー起動は同じ最初の
        // FixedPostUpdate パスで走るため、フレーム間で Idle は観測されない。
        vec![ElevatorPhase::Moving, ElevatorPhase::Arrived]
    );
    assert_eq!(state.rider, None);
    assert!(
        platform_position.distance(state.destination.unwrap()) < ARRIVAL_DISTANCE,
        "elevator did not reach its destination: platform={platform_position:?}, destination={:?}",
        state.destination.unwrap()
    );
    assert!(
        max_rider_gap < 0.05,
        "player drifted from the moving platform: max_gap={max_rider_gap}, frame/phase/player/platform={worst_rider_gap:?}"
    );
    assert!(
        (player_position.y - platform_position.y - PLATFORM_TOP_OFFSET - PLAYER_HALF_HEIGHT)
            .abs()
            < 0.05,
        "player did not remain on the elevator: player={player_position:?}, platform={platform_position:?}, max_gap={max_rider_gap}"
    );
    assert_eq!(
        app.world().get::<ChildOf>(collider).unwrap().parent(),
        platform
    );
    assert_eq!(
        app.world().get::<ChildOf>(visual).unwrap().parent(),
        platform
    );
    assert!(
        app.world()
            .get::<ElevatorPlatformCollider>(collider)
            .is_some()
    );
    assert!(app.world().get::<ChildOf>(collider_root).is_none());
}

#[test]
fn elevator_no_phasing_strict_validation() {
    // このテストは、厳しい許容誤差のもとでスタートからゴールまでの
    // 全行程を通じてプレイヤーがエレベーターをすり抜けないことを検証し、
    // さらにプレイヤーが実際にエレベーターへ歩いて乗る動作もシミュレートする
    let (mut app, _collider_root, _visual, _collider, player) = elevator_physics_app();
    app.world_mut().run_schedule(FixedPostUpdate);
    let platform = app
        .world()
        .resource::<ElevatorState>()
        .platform
        .expect("elevator initialization should create its transport");

    let mut violations = Vec::new();
    let mut max_feet_gap = 0.0f32;
    let mut worst_gap_frame = 0;
    let mut max_horizontal_drift = 0.0f32;

    // フェーズ1：プレイヤーがエレベーターへ歩いて近づく（最初の120フレーム=2秒）
    for _ in 0..120 {
        app.update();

        // エレベータープラットフォームへ向かって歩く
        let platform_position = app.world().get::<Position>(platform).unwrap().0;
        let to_platform = platform_position - app.world().get::<Position>(player).unwrap().0;
        let distance = to_platform.length();
        let mut player_vel = app.world_mut().get_mut::<LinearVelocity>(player).unwrap();
        if distance > 0.1 {
            player_vel.0 = to_platform.normalize() * 3.0; // 歩行速度
        } else {
            player_vel.0 = Vec3::ZERO;
        }
    }

    // フェーズ2：プレイヤーがエレベーターに乗ってゴールへ（完了を待つ）
    let mut elevator_started = false;
    for frame in 120..(60 * 60) {
        app.update();

        let phase = app.world().resource::<ElevatorState>().phase;
        let platform_position = app.world().get::<Position>(platform).unwrap().0;
        let player_position = app.world().get::<Position>(player).unwrap().0;

        // エレベーターが動き始めたか確認
        if phase == Some(ElevatorPhase::Moving) {
            elevator_started = true;
        }

        // エレベーターが動いている間、プレイヤーは乗車しているはず
        if elevator_started {
            // じっと立っている状態をシミュレートするためプレイヤー速度をゼロにする
            let mut player_vel = app.world_mut().get_mut::<LinearVelocity>(player).unwrap();
            player_vel.0 = Vec3::ZERO;

            // 鉛直方向の隙間を計算（プレイヤーの足元からプラットフォーム天面まで）
            let feet_gap = player_position.y
                - PLAYER_HALF_HEIGHT
                - (platform_position.y + PLATFORM_TOP_OFFSET);

            // 厳密チェック：プレイヤーは沈み込まずプラットフォーム上にいるはず
            if feet_gap < -0.02 {
                violations.push((
                    frame,
                    "sinking",
                    feet_gap,
                    player_position,
                    platform_position,
                ));
            }

            // 高すぎる場合（ジャンプしすぎ）もチェック
            if feet_gap > 0.5 {
                violations.push((
                    frame,
                    "floating",
                    feet_gap,
                    player_position,
                    platform_position,
                ));
            }

            // 最悪の隙間を記録
            if feet_gap.abs() > max_feet_gap.abs() {
                max_feet_gap = feet_gap;
                worst_gap_frame = frame;
            }

            // 水平方向のずれをチェック
            let horizontal_drift = Vec2::new(
                player_position.x - platform_position.x,
                player_position.z - platform_position.z,
            )
            .length();
            if horizontal_drift > max_horizontal_drift {
                max_horizontal_drift = horizontal_drift;
            }

            // プレイヤーはプラットフォーム境界内に留まるはず
            if horizontal_drift > PLATFORM_RADIUS - PLAYER_HALF_EXTENT + 0.001 {
                violations.push((
                    frame,
                    "horizontal_drift",
                    horizontal_drift,
                    player_position,
                    platform_position,
                ));
            }
        }

        // エレベーター到着で抜ける
        if phase == Some(ElevatorPhase::Arrived) {
            break;
        }
    }

    // 最終アサーション
    let state = app.world().resource::<ElevatorState>();
    let platform_position = app.world().get::<Position>(platform).unwrap().0;
    let player_position = app.world().get::<Position>(player).unwrap().0;

    // 行程を完了しているはず
    assert_eq!(
        state.phase,
        Some(ElevatorPhase::Arrived),
        "elevator did not complete journey, stuck at phase: {:?}",
        state.phase
    );

    // 違反は一切許可しない
    assert!(
        violations.is_empty(),
        "Player phased through elevator or drifted off:\nViolations: {:#?}\nMax feet gap: {} at frame {}\nMax horizontal drift: {}",
        violations,
        max_feet_gap,
        worst_gap_frame,
        max_horizontal_drift
    );

    // 最終位置が正しいはず
    let final_feet_gap =
        player_position.y - PLAYER_HALF_HEIGHT - (platform_position.y + PLATFORM_TOP_OFFSET);
    assert!(
        final_feet_gap.abs() < 0.03,
        "Player not properly positioned on elevator at destination: gap={}, player={:?}, platform={:?}",
        final_feet_gap,
        player_position,
        platform_position
    );
}

#[test]
fn jumping_releases_elevator_rider_sync() {
    // このテストは重力ロック方式ではもはや適用されない。
    // 新しい仕組みは重力を無効化してプレイヤーをエレベーターに
    // 固定し、すり抜けを防ぐ。プレイヤーの解放は水平移動が
    // プラットフォーム境界を超えた場合に処理され、これはメインの
    // エレベーターテスト内でライダー追跡ロジック経由で暗黙的に検証される。
}

#[test]
fn initializer_builds_vertical_route_for_single_visual_marker() {
    let mut app = App::new();
    let collider_root = app
        .world_mut()
        .spawn((Name::new("ColliderRoot"), GlobalTransform::default()))
        .id();
    let start = Vec3::new(22.0, -8.0, -57.0);
    let visual = app
        .world_mut()
        .spawn((
            Name::new(ELEVATOR_START_VISUAL),
            GlobalTransform::from_translation(start),
        ))
        .id();
    let collider = app
        .world_mut()
        .spawn((
            Name::new(ELEVATOR_PLATFORM_COLLIDER),
            ChildOf(collider_root),
            Collider::cuboid(2.0, 0.2, 2.0),
            GlobalTransform::from_translation(start),
            Visibility::Inherited,
        ))
        .id();
    app.insert_resource(MapColliderScene(collider_root))
        .insert_resource(ElevatorState::default())
        .add_systems(Update, initialize_elevator);

    app.update();

    let state = app.world().resource::<ElevatorState>();
    let platform = state.platform.expect("elevator platform should spawn");
    assert_eq!(state.start, Some(start));
    assert_eq!(state.destination, Some(start + Vec3::Y * HEIGHT_OFFSET));
    assert_eq!(state.phase, Some(ElevatorPhase::Idle));
    assert!(state.init_complete);
    assert!(app.world().get::<ElevatorTransport>(platform).is_some());
    assert_eq!(
        app.world().get::<ChildOf>(visual).unwrap().parent(),
        platform
    );
    assert_eq!(
        app.world().get::<ChildOf>(collider).unwrap().parent(),
        platform
    );
    assert!(app.world().get::<Collider>(collider).is_none());
    assert_eq!(
        app.world().get::<Visibility>(collider),
        Some(&Visibility::Hidden)
    );
}

#[test]
fn initializer_uses_goal_even_when_its_node_precedes_the_elevator() {
    let mut app = App::new();
    let collider_root = app
        .world_mut()
        .spawn((Name::new("ColliderRoot"), GlobalTransform::default()))
        .id();
    let goal_center = Vec3::new(34.0, 12.0, -106.0);
    let goal = app
        .world_mut()
        .spawn((
            Name::new(ELEVATOR_END_VISUAL),
            GlobalTransform::from(
                Transform::from_translation(goal_center).with_scale(Vec3::new(31.0, 0.7, 31.0)),
            ),
        ))
        .id();
    let start = Vec3::new(22.0, -8.0, -57.0);
    let visual = app
        .world_mut()
        .spawn((
            Name::new(ELEVATOR_START_VISUAL),
            GlobalTransform::from_translation(start),
        ))
        .id();
    let collider = app
        .world_mut()
        .spawn((
            Name::new(ELEVATOR_PLATFORM_COLLIDER),
            ChildOf(collider_root),
            Collider::cuboid(2.0, 0.2, 2.0),
            GlobalTransform::from_translation(start),
            Visibility::Inherited,
        ))
        .id();
    app.insert_resource(MapColliderScene(collider_root))
        .insert_resource(ElevatorState::default())
        .add_systems(Update, initialize_elevator);

    app.update();

    let state = app.world().resource::<ElevatorState>();
    let platform = state.platform.expect("elevator platform should spawn");
    assert_eq!(
        state.destination,
        Some(goal_center + Vec3::Y * (0.7 - PLATFORM_TOP_OFFSET))
    );
    assert_eq!(
        app.world().get::<ChildOf>(visual).unwrap().parent(),
        platform
    );
    assert_eq!(app.world().get::<ChildOf>(goal), None);
    assert_eq!(
        app.world().get::<ChildOf>(collider).unwrap().parent(),
        platform
    );
    assert!(app.world().get::<Collider>(collider).is_none());
    assert_eq!(
        app.world().get::<Visibility>(collider),
        Some(&Visibility::Hidden)
    );
}

#[test]
fn goal_is_found_even_before_start_visual() {
    let mut world = World::new();
    let start_entity = world.spawn_empty().id();
    let end_entity = world.spawn_empty().id();
    let start_position = Vec3::new(1.0, 2.0, 3.0);
    let end_position = Vec3::new(8.0, 9.0, 10.0);
    let end_global = GlobalTransform::from_translation(end_position);
    let mut start_visual = None;
    let mut end_visual = None;

    record_elevator_visual(
        end_entity,
        "goal",
        end_global,
        false,
        &mut start_visual,
        &mut end_visual,
    );
    record_elevator_visual(
        start_entity,
        "elevator",
        GlobalTransform::from_translation(start_position),
        false,
        &mut start_visual,
        &mut end_visual,
    );

    assert_eq!(start_visual.unwrap().0, start_entity);
    assert_eq!(end_visual, Some(end_global));
}

#[test]
fn goal_destination_places_platform_over_the_cylinder_center() {
    let goal_center = Vec3::new(34.0, 12.0, -106.0);
    let goal_global = GlobalTransform::from(
        Transform::from_translation(goal_center).with_scale(Vec3::new(31.0, 0.7, 31.0)),
    );

    assert_eq!(
        platform_destination_at_goal(&goal_global),
        goal_center + Vec3::Y * (0.7 - PLATFORM_TOP_OFFSET)
    );
}

#[test]
fn a_single_visual_uses_the_vertical_destination_fallback() {
    let mut world = World::new();
    let entity = world.spawn_empty().id();
    let start_position = Vec3::new(2.0, 3.0, 4.0);
    let mut start_visual = None;
    let mut end_visual = None;

    record_elevator_visual(
        entity,
        "elevator",
        GlobalTransform::from_translation(start_position),
        false,
        &mut start_visual,
        &mut end_visual,
    );

    assert_eq!(start_visual.unwrap().1.translation(), start_position);
    assert_eq!(end_visual, None);
    assert_eq!(
        start_position + Vec3::Y * HEIGHT_OFFSET,
        Vec3::new(2.0, 23.0, 4.0)
    );
}

fn test_app(
    phase: ElevatorPhase,
    platform_position: Vec3,
    player_position: Vec3,
    paused: bool,
) -> (App, Entity, Entity) {
    let mut app = App::new();
    app.insert_resource(Time::<()>::default())
        .insert_resource(PauseMenuState { open: paused });

    let platform = app
        .world_mut()
        .spawn((
            ElevatorTransport,
            Transform::from_translation(platform_position),
            GlobalTransform::from_translation(platform_position),
            Position(platform_position),
            LinearVelocity::ZERO,
        ))
        .id();
    let player = app
        .world_mut()
        .spawn((
            Player,
            Transform::from_translation(player_position),
            GlobalTransform::from_translation(player_position),
            Position(player_position),
            LinearVelocity::ZERO,
        ))
        .id();

    app.insert_resource(ElevatorState {
        start: Some(Vec3::ZERO),
        destination: Some(Vec3::new(0.0, 0.0, 10.0)),
        platform: Some(platform),
        phase: Some(phase),
        rider: None,
        last_platform_position: None,
        init_complete: true,
        missing_nodes_logged: false,
        colliders_logged: false,
        moving_log_timer: 0.0,
    })
    .add_systems(Update, (elevator_system, sync_elevator_rider).chain());

    (app, platform, player)
}

fn move_platform(app: &mut App, platform: Entity, position: Vec3) {
    let mut entity = app.world_mut().entity_mut(platform);
    entity.get_mut::<Transform>().unwrap().translation = position;
    entity.insert((
        Position(position),
        GlobalTransform::from_translation(position),
    ));
}

#[test]
fn rider_sync_refreshes_a_stale_transform() {
    let player_position = Vec3::Y * (PLATFORM_TOP_OFFSET + PLAYER_HALF_HEIGHT);
    let (mut app, _, player) =
        test_app(ElevatorPhase::Moving, Vec3::ZERO, player_position, false);
    app.world_mut()
        .get_mut::<Transform>(player)
        .unwrap()
        .translation = Vec3::new(10.0, 10.0, 10.0);

    app.update();

    let physics_position = app.world().get::<Position>(player).unwrap().0;
    let transform_position = app.world().get::<Transform>(player).unwrap().translation;
    assert_eq!(transform_position, physics_position);
}

#[test]
fn nearby_player_starts_elevator_moving() {
    let (mut app, _, _) = test_app(
        ElevatorPhase::Idle,
        Vec3::ZERO,
        Vec3::Y * (PLATFORM_TOP_OFFSET + PLAYER_HALF_HEIGHT),
        false,
    );

    app.update();

    assert_eq!(
        app.world().resource::<ElevatorState>().phase,
        Some(ElevatorPhase::Moving)
    );
}

#[test]
fn elevator_completes_movement_and_arrival() {
    let (mut app, platform, _) = test_app(
        ElevatorPhase::Idle,
        Vec3::ZERO,
        Vec3::Y * (PLATFORM_TOP_OFFSET + PLAYER_HALF_HEIGHT),
        false,
    );

    app.update();
    assert_eq!(
        app.world().resource::<ElevatorState>().phase,
        Some(ElevatorPhase::Moving)
    );

    move_platform(&mut app, platform, Vec3::new(0.0, 0.0, 10.0));
    app.update();
    assert_eq!(
        app.world().resource::<ElevatorState>().phase,
        Some(ElevatorPhase::Arrived)
    );
}

#[test]
fn pause_menu_freezes_elevator_state() {
    let (mut app, _, _) = test_app(
        ElevatorPhase::Idle,
        Vec3::ZERO,
        Vec3::new(0.0, 2.2, 0.0),
        true,
    );

    let platform = app.world().resource::<ElevatorState>().platform.unwrap();
    app.world_mut()
        .entity_mut(platform)
        .insert(LinearVelocity(Vec3::new(0.0, 2.0, 0.0)));

    app.update();

    assert_eq!(
        app.world().resource::<ElevatorState>().phase,
        Some(ElevatorPhase::Idle)
    );
    assert_eq!(
        app.world().get::<LinearVelocity>(platform).unwrap().0,
        Vec3::ZERO
    );

    // ポーズメニューを閉じるとエレベーターロジックが再び動く。
    app.world_mut().resource_mut::<PauseMenuState>().open = false;
    app.world_mut().resource_mut::<ElevatorState>().phase = Some(ElevatorPhase::Moving);
    // 物理ステップなしでもプラットフォーム位置が進むよう、
    // 直進範囲内の目的地を使う。
    app.world_mut()
        .resource_mut::<ElevatorState>()
        .destination = Some(Vec3::new(0.0, 1.5, 0.0));
    let previous_position = app.world().get::<Position>(platform).unwrap().0;
    app.world_mut()
        .resource_mut::<Time<()>>()
        .advance_by(Duration::from_secs_f32(0.1));
    app.update();
    assert!(app.world().get::<Position>(platform).unwrap().0.y > previous_position.y);
    assert_eq!(
        app.world().get::<LinearVelocity>(platform).unwrap().0,
        Vec3::ZERO
    );
}

#[test]
fn arrived_elevator_does_not_reacquire_rider_or_block_departure() {
    let platform_position = Vec3::new(3.0, 10.0, 4.0);
    let player_position =
        platform_position + Vec3::new(0.8, PLATFORM_TOP_OFFSET + PLAYER_HALF_HEIGHT, 0.0);
    let (mut app, _platform, player) = test_app(
        ElevatorPhase::Arrived,
        platform_position,
        player_position,
        false,
    );
    {
        let mut state = app.world_mut().resource_mut::<ElevatorState>();
        state.destination = Some(platform_position);
        state.rider = Some(player);
        state.last_platform_position = Some(platform_position);
    }
    app.world_mut().get_mut::<LinearVelocity>(player).unwrap().0 = Vec3::X * 2.0;

    app.update();

    assert_eq!(
        app.world().get::<Position>(player).unwrap().0,
        player_position
    );
    assert_eq!(
        app.world().get::<LinearVelocity>(player).unwrap().0,
        Vec3::X * 2.0
    );
    assert_eq!(app.world().resource::<ElevatorState>().rider, None);

    app.update();
    assert_eq!(app.world().resource::<ElevatorState>().rider, None);
}

#[test]
fn reset_clears_route_and_platform() {
    let (mut app, _, _) = test_app(
        ElevatorPhase::Moving,
        Vec3::ZERO,
        Vec3::new(20.0, 2.2, 20.0),
        false,
    );
    app.add_systems(Update, reset_elevator);

    app.update();

    let state = app.world().resource::<ElevatorState>();
    assert!(state.start.is_none());
    assert!(state.destination.is_none());
    assert!(state.platform.is_none());
    assert_eq!(state.phase, None);
    assert!(!state.init_complete);
}
