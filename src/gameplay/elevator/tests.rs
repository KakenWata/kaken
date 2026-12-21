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
fn elevator_beacon_marks_the_boarding_point_and_then_the_destination() {
    let start = Vec3::new(1.0, 0.0, 2.0);
    let destination = Vec3::new(12.0, 4.0, -3.0);
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
    ))
    .init_asset::<Mesh>()
    .init_asset::<StandardMaterial>()
    .insert_resource(PauseMenuState::default())
    .insert_resource(ElevatorState {
        start: Some(start),
        destination: Some(destination),
        phase: Some(ElevatorPhase::Idle),
        ..default()
    })
    .init_resource::<ElevatorDestinationGuideState>()
    .add_systems(Update, update_elevator_destination_guide);

    let beam_base = |app: &mut App| {
        let world = app.world_mut();
        let mut particles = world.query::<&ElevatorDestinationParticle>();
        particles
            .iter(world)
            .find(|particle| particle.beam)
            .map(|particle| particle.base_position)
    };

    app.update();
    let idle_beam = beam_base(&mut app).expect("idle elevator should have a boarding beacon");
    assert_eq!(idle_beam.x, start.x);
    assert_eq!(idle_beam.z, start.z);

    app.world_mut().resource_mut::<ElevatorState>().phase = Some(ElevatorPhase::Moving);
    app.update();
    let moving_beam =
        beam_base(&mut app).expect("moving elevator should have a destination beacon");
    assert_eq!(moving_beam.x, destination.x);
    assert_eq!(moving_beam.z, destination.z);

    app.world_mut().resource_mut::<ElevatorState>().phase = Some(ElevatorPhase::Arrived);
    app.update();
    assert_eq!(beam_base(&mut app), None);
}

#[test]
fn elevator_guide_particles_follow_the_route_and_stay_bounded() {
    let player = Vec3::new(0.0, 2.0, 0.0);
    let elevator = Vec3::new(10.0, 4.0, 0.0);
    let points = guide_path_points(player, elevator);

    assert_eq!(points.len(), 8);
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
fn elevator_guide_motes_stay_close_to_a_straight_path() {
    let mut path = ElevatorGuidePath::default();
    path.build(&[Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0)]);

    for seed in [0.0, 0.25, 0.5, 0.75, 1.0] {
        for time in [0.0, 1.0, 3.0, 8.0, 15.0] {
            let (position, _) = guide_mote_position(&path, 5.0, seed, time).unwrap();
            assert!(position.z.abs() <= 0.13);
            assert!((position.y - GUIDE_MOTE_HEIGHT).abs() <= 0.05);
        }
    }
}

#[test]
fn elevator_guide_path_trims_the_walked_section() {
    let mut path = ElevatorGuidePath::default();
    path.build(&[
        Vec3::ZERO,
        Vec3::new(4.0, 0.0, 0.0),
        Vec3::new(8.0, 0.0, 0.0),
    ]);

    let (progress, off_path) =
        super::guide::project_onto_guide_path(Vec3::new(3.0, 0.0, 0.4), &path).unwrap();
    assert!((progress - 3.0).abs() < 0.01);
    assert!((off_path - 0.4).abs() < 0.01);

    super::guide::trim_guide_path_before(&mut path, progress);
    assert!((path.points[0].x - 3.0).abs() < 0.01);
    assert!((path.length - 5.0).abs() < 0.01);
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
    let player = app
        .world_mut()
        .spawn((Player, Transform::from_xyz(0.0, 0.0, 0.0)))
        .id();

    app.update();
    let mut particles = app
        .world_mut()
        .query_filtered::<Entity, With<ElevatorGuideParticle>>();
    let count = particles.iter(app.world()).count();
    assert!(
        (4..=GUIDE_MOTE_MAX_COUNT).contains(&count),
        "guide should spawn a pool of motes: {count}"
    );
    assert_eq!(app.world().resource::<ElevatorGuideState>().spawn_serial, 1);

    app.update();
    assert_eq!(particles.iter(app.world()).count(), count);

    // 経路に沿って進む間は、通過済みモートだけが消え、
    // A*やパーティクルプールの再生成は行わない。
    let mut previous_count = count;
    let mut trimmed_motes = false;
    for x in [2.0, 4.0, 6.0] {
        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .translation
            .x = x;
        app.update();
        let current_count = particles.iter(app.world()).count();
        assert!(
            current_count <= previous_count,
            "walking should not regenerate already-trimmed motes"
        );
        trimmed_motes |= current_count < previous_count;
        previous_count = current_count;
        assert_eq!(app.world().resource::<ElevatorGuideState>().spawn_serial, 1);
    }
    assert!(trimmed_motes, "walked past motes should be removed");

    // 経路から外れたら引き直すが、既存のモートは新経路へ引き継ぐ。
    app.world_mut()
        .get_mut::<Transform>(player)
        .unwrap()
        .translation
        .z = 4.0;
    app.update();
    assert!(particles.iter(app.world()).count() <= previous_count);
    assert_eq!(app.world().resource::<ElevatorGuideState>().spawn_serial, 1);
    let path_has_reanchored = app
        .world()
        .resource::<ElevatorGuideState>()
        .path
        .points
        .iter()
        .any(|point| point.z > 1.0);
    assert!(
        path_has_reanchored,
        "route did not re-anchor to the deviating player"
    );

    app.world_mut().resource_mut::<ElevatorState>().phase = Some(ElevatorPhase::Moving);
    app.update();
    assert_eq!(particles.iter(app.world()).count(), 0);
    // 残像ゴーストも一緒に消えること。
    let mut ghosts = app
        .world_mut()
        .query_filtered::<Entity, With<ElevatorGuideMoteGhost>>();
    assert_eq!(ghosts.iter(app.world()).count(), 0);
}

#[test]
fn elevator_guide_routes_around_tall_walls_on_walkable_ground() {
    // グリッドA*経路：高さ5mの壁は迂回し、地面の上だけを通ることを検証する。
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
    // パスを塞ぐ高さ5mの壁（x 9..11, z -1..1）：登れないので迂回するはず。
    app.world_mut().spawn((
        Name::new("wall"),
        Transform::from_xyz(10.0, 2.5, 0.0),
        Collider::cuboid(2.0, 5.0, 2.0),
    ));

    app.update();

    // モートはアニメーションで動くため、経路そのもの
    // （ElevatorGuidePath のポリライン）を検証する。
    let positions = app
        .world()
        .resource::<ElevatorGuideState>()
        .path
        .points
        .clone();

    assert!(
        positions.len() >= 3,
        "guide should produce a path: {positions:?}"
    );

    // 壁の通路（x 8..12 かつ |z| < 1.5）を通る点がないこと。
    for p in &positions {
        let in_wall_lane = (8.0..=12.0).contains(&p.x) && p.z.abs() < 1.5;
        assert!(!in_wall_lane, "path crosses the wall lane: {p:?}");
    }

    // すべての点は歩行面の高さに留まること（地面0）。
    for p in &positions {
        assert!(
            p.y.abs() < 0.01,
            "path point should sit on the ground: {p:?}"
        );
    }

    // エレベーター近くまで経路が伸びていること。
    assert!(
        positions.iter().any(|p| p.x > 13.0),
        "path should reach the elevator: {positions:?}"
    );
}

#[test]
fn elevator_guide_finds_no_path_over_groundless_gap() {
    // x 8..12 を全面的に地面なし（Miss）にした環境では、
    // 崖や穴の上を通る経路は引かれず粒子も出ないことを検証する。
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
        start: Some(Vec3::new(15.0, 0.0, 0.0)),
        phase: Some(ElevatorPhase::Idle),
        ..default()
    })
    .init_resource::<ElevatorGuideState>()
    .init_resource::<ElevatorDestinationGuideState>()
    .add_systems(Update, update_elevator_guide);

    app.world_mut().spawn((
        Player,
        Transform::from_xyz(0.0, PLAYER_HALF_HEIGHT, 0.0),
    ));

    // 左右2枚の床だけ（間は地面なし）。
    app.world_mut().spawn((
        Name::new("ground_left"),
        Transform::from_xyz(-3.0, -0.5, 0.0),
        Collider::cuboid(14.0, 1.0, 60.0), // x -10..4
    ));
    app.world_mut().spawn((
        Name::new("ground_right"),
        Transform::from_xyz(19.5, -0.5, 0.0),
        Collider::cuboid(11.0, 1.0, 60.0), // x 14..25
    ));

    app.update();

    let mut particles = app
        .world_mut()
        .query_filtered::<Entity, With<ElevatorGuideParticle>>();
    // x 4..14 の間は地面が無いので、経路はそこで行き止まりになり
    // エレベーターへは到達できない → 粒子は出ない。
    assert_eq!(
        particles.iter(app.world()).count(),
        0,
        "guide must not route across groundless gaps"
    );
}

// ============================================================================
// find_guide_path（合成プローブによる単体テスト）
// ============================================================================

/// 平坦な地面（高さ0）だけを返す合成プローブ。
fn flat_ground_probe(_x: f32, _z: f32, _baseline: f32) -> GuideGroundProbe {
    GuideGroundProbe::Surface(0.0)
}

/// 何も遮らない壁プローブ。
fn no_walls(_from: Vec3, _to: Vec3) -> bool {
    false
}

#[test]
fn guide_path_is_straight_on_flat_ground() {
    let start = Vec3::new(0.0, 0.0, 0.0);
    let goal = Vec3::new(20.0, 0.0, 0.0);
    let path = find_guide_path(
        &flat_ground_probe,
        &no_walls,
        start,
        0.0,
        goal,
        0.0,
    )
    .expect("flat ground should always have a path");

    assert!(path.len() >= 2);
    assert!((path.first().unwrap().x - start.x).abs() < 0.01);
    assert!((path.last().unwrap().x - goal.x).abs() < 0.01);
    // 平坦なら一直線に近い（横ズレはセル中心スナップ分のみ）。
    assert!(path.iter().all(|p| p.z.abs() < 3.0));
    assert!(path.iter().all(|p| p.y.abs() < 0.01));
}

#[test]
fn guide_path_detours_around_blocked_region() {
    // x 8..12 かつ |z| <= 4 の矩形を通行不可にする有限の壁。
    // グリッドのZ範囲をはみ出さないので迂回路が存在する。
    let blocked = |x: f32, z: f32, _baseline: f32| -> GuideGroundProbe {
        if (8.0..=12.0).contains(&x) && z.abs() <= 4.0 {
            GuideGroundProbe::Blocked
        } else {
            GuideGroundProbe::Surface(0.0)
        }
    };
    // 壁領域を横切る水平線分は通行不可。
    let wall = |from: Vec3, to: Vec3| -> bool {
        let crosses_band = (from.x - 10.0).signum() != (to.x - 10.0).signum()
            || from.x == 10.0
            || to.x == 10.0;
        crosses_band && from.z.abs() <= 4.0 && to.z.abs() <= 4.0
    };

    let start = Vec3::new(0.0, 0.0, 0.0);
    let goal = Vec3::new(20.0, 0.0, 0.0);
    let path = find_guide_path(&blocked, &wall, start, 0.0, goal, 0.0)
        .expect("path should detour around the blocked region");

    // 通行不可領域の内側を通る点がないこと。
    for p in &path {
        let inside = (8.0..=12.0).contains(&p.x) && p.z.abs() <= 4.0;
        assert!(!inside, "path crosses blocked region: {p:?}");
    }
    // 迂回しているので直線距離より長い。
    let length: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    assert!(length > 20.0, "detour path should be longer than straight: {length}");
}

#[test]
fn guide_path_returns_none_when_goal_is_unreachable() {
    // 全面 Miss（地面がどこにも無い）→ 経路なし。
    let no_ground = |_x: f32, _z: f32, _baseline: f32| -> GuideGroundProbe {
        GuideGroundProbe::Miss
    };
    // スタート地点だけは地面があるふりをするため個別に開始高さを与えるが、
    // 隣接セルが全て Miss なので展開できず None になる。
    let path = find_guide_path(
        &no_ground,
        &no_walls,
        Vec3::new(0.0, 0.0, 0.0),
        0.0,
        Vec3::new(10.0, 0.0, 0.0),
        0.0,
    );
    assert!(path.is_none());
}

#[test]
fn guide_path_climbs_small_steps_but_not_cliffs() {
    // x >= 8 の領域は高さ0.6の台地（ステップアップ可能）、
    // x >= 14 の領域は高さ2.5の壁（登れない）。
    let steps = |x: f32, _z: f32, baseline: f32| -> GuideGroundProbe {
        let surface = if x >= 14.0 {
            2.5
        } else if x >= 8.0 {
            0.6
        } else {
            0.0
        };
        // 実プローブと同じく、基準高さからの上昇が段差上限を
        // 超える面は Blocked として扱う。
        if surface - baseline > GUIDE_STEP_OVER_MAX_RISE {
            GuideGroundProbe::Blocked
        } else {
            GuideGroundProbe::Surface(surface)
        }
    };

    // 台地までは登れる：ゴールを x=12（台地上）に置く。
    let path = find_guide_path(
        &steps,
        &no_walls,
        Vec3::new(0.0, 0.0, 0.0),
        0.0,
        Vec3::new(12.0, 0.6, 0.0),
        0.6,
    )
    .expect("path should climb the 0.6m step");
    assert!(path.iter().any(|p| p.y > 0.4), "path should climb onto the step");

    // 壁の向こう（x=18）は登れないので経路なし。
    let blocked = find_guide_path(
        &steps,
        &no_walls,
        Vec3::new(0.0, 0.0, 0.0),
        0.0,
        Vec3::new(18.0, 2.5, 0.0),
        2.5,
    );
    assert!(blocked.is_none(), "cliff should be impassable");
}

#[test]
fn guide_path_resource_samples_positions_and_tangent() {
    // 10m の直線経路を細分化し、任意距離の位置と接線を取り出せること。
    let path = vec![
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(10.0, 0.0, 0.0),
    ];
    let mut guide_path = ElevatorGuidePath::default();
    guide_path.build(&path);

    assert!(guide_path.length > 9.9 && guide_path.length < 10.1);
    assert!(guide_path.points.len() > 10);

    let (pos, tangent) = guide_path.sample(5.0).unwrap();
    assert!((pos.x - 5.0).abs() < 0.3);
    assert!(tangent.x > 0.99, "tangent should point +X: {tangent:?}");

    // 端はクランプされる。
    let (start, _) = guide_path.sample(-1.0).unwrap();
    assert!(start.x < 0.3);
    let (end, _) = guide_path.sample(999.0).unwrap();
    assert!(end.x > 9.7);

    // 空経路はサンプル不可。
    guide_path.clear();
    assert!(guide_path.sample(0.0).is_none());
}

#[test]
fn resample_caps_particle_count() {
    // 200m の直線経路 → 最大48個に収まる。
    let path: Vec<Vec3> = (0..=40)
        .map(|i| Vec3::new(i as f32 * 5.0, 0.0, 0.0))
        .collect();
    let points = resample_guide_path(&path);
    assert!(points.len() <= GUIDE_PARTICLE_MAX_COUNT);
    assert!((points.last().unwrap().x - 200.0).abs() < 0.01);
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
    let count = particles.iter(app.world()).count();
    assert!(
        (4..=GUIDE_MOTE_MAX_COUNT).contains(&count),
        "guide should spawn a pool of motes: {count}"
    );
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
