use avian3d::prelude::*;
use bevy::prelude::*;

use crate::gameplay::player::ground_stick::is_player_walkable_surface;
use crate::gameplay::ray_debug;
use crate::gameplay::{GameplayEntity, MIN_GROUND_NORMAL_Y, PauseMenuState, Player};

use super::state::*;

/// ガイド粒子1点分の地面プローブ結果。
enum GuideGroundProbe {
    /// コライダーに一切当たらなかった（地面なし・テスト環境など）。
    Miss,
    /// 歩行可能な面が見つからなかった、または段差上限を超える天面だった。
    Blocked,
    /// 採用できる歩行面の高さ。
    Surface(f32),
}

/// 指定XZの列について、基準地面高さ `baseline_y` 付近の歩行可能な面を探す。
///
/// レイは `baseline_y + GUIDE_PROBE_UP` から下向きに飛ばすため、
/// その上にある屋根・オーバーハングの天面には当たらず、
/// 橋や建物の下にある地面を正しく拾える。
fn probe_guide_ground(
    spatial_query: &SpatialQuery,
    names: &Query<&Name>,
    filter: &SpatialQueryFilter,
    x: f32,
    z: f32,
    baseline_y: f32,
) -> GuideGroundProbe {
    let origin = Vec3::new(x, baseline_y + GUIDE_PROBE_UP, z);
    let Some(hit) = ray_debug::cast_ray_predicate(
        spatial_query,
        origin,
        Dir3::NEG_Y,
        GUIDE_PROBE_UP + GUIDE_PROBE_DOWN,
        true,
        filter,
        &|entity| names.get(entity).is_ok_and(is_player_walkable_surface),
    ) else {
        return GuideGroundProbe::Miss;
    };

    // 上向きでない面（壁・下面）は歩行面ではない。
    if hit.normal.y < MIN_GROUND_NORMAL_Y {
        return GuideGroundProbe::Blocked;
    }

    let surface_y = origin.y - hit.distance;
    // 基準地面から登れない高さの天面（ビルの屋根など）は障害物として扱う。
    // 段差上限以内の天面は「超える」対象なのでそのまま採用する。
    if surface_y - baseline_y > GUIDE_STEP_OVER_MAX_RISE {
        return GuideGroundProbe::Blocked;
    }

    GuideGroundProbe::Surface(surface_y)
}

/// パス点1つ分の粒子位置を決める。
/// 歩行面が取れればそこへ、障害物で塞がれていれば経路垂直方向へ
/// よけた位置を探し、それでも駄目なら `None`（粒子を出さない）。
/// コライダー自体が無い場合は従来通り補間位置にフォールバックする。
fn guide_particle_position(
    spatial_query: &SpatialQuery,
    names: &Query<&Name>,
    filter: &SpatialQueryFilter,
    point: &Vec3,
    baseline_y: f32,
    perp: Vec2,
) -> Option<Vec3> {
    match probe_guide_ground(
        spatial_query,
        names,
        filter,
        point.x,
        point.z,
        baseline_y,
    ) {
        GuideGroundProbe::Surface(surface_y) => Some(Vec3::new(
            point.x,
            surface_y + GUIDE_PARTICLE_GROUND_OFFSET,
            point.z,
        )),
        GuideGroundProbe::Miss => {
            Some(*point + Vec3::Y * GUIDE_PARTICLE_GROUND_OFFSET)
        }
        GuideGroundProbe::Blocked => {
            for &offset in &GUIDE_AVOID_OFFSETS {
                let candidate = Vec2::new(point.x, point.z) + perp * offset;
                if let GuideGroundProbe::Surface(surface_y) = probe_guide_ground(
                    spatial_query,
                    names,
                    filter,
                    candidate.x,
                    candidate.y,
                    baseline_y,
                ) {
                    return Some(Vec3::new(
                        candidate.x,
                        surface_y + GUIDE_PARTICLE_GROUND_OFFSET,
                        candidate.y,
                    ));
                }
            }
            None
        }
    }
}

pub(crate) fn guide_path_points(player_position: Vec3, elevator_position: Vec3) -> Vec<Vec3> {
    let start = Vec2::new(player_position.x, player_position.z);
    let end = Vec2::new(elevator_position.x, elevator_position.z);
    let distance = start.distance(end);
    if distance <= GUIDE_DISMISS_DISTANCE {
        return Vec::new();
    }

    let count = (distance / GUIDE_PARTICLE_SPACING)
        .ceil()
        .clamp(1.0, GUIDE_PARTICLE_MAX_COUNT as f32) as usize;
    (1..=count)
        .map(|index| {
            let progress = index as f32 / count as f32;
            let horizontal = start.lerp(end, progress);
            Vec3::new(
                horizontal.x,
                player_position
                    .y
                    .lerp(elevator_position.y + PLATFORM_TOP_OFFSET, progress),
                horizontal.y,
            )
        })
        .collect()
}

/// プレイヤーからエレベーターまで、一時的な発光粒子の列を表示する。
pub(crate) fn update_elevator_guide(
    mut commands: Commands,
    _time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    elevator: Res<ElevatorState>,
    mut guide: ResMut<ElevatorGuideState>,
    players: Query<(Entity, &Transform), With<Player>>,
    mut particles: Query<
        (Entity, &mut Transform, &ElevatorGuideParticle),
        Without<Player>,
    >,
    spatial_query: SpatialQuery,
    names: Query<&Name>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    // プレイヤーがほぼ静止している間はパスも粒子位置も変わらないため、
    // 地面プローブ（レイキャスト）と行列更新をまるごと省略する。
    mut last_player_position: Local<Option<Vec3>>,
) {
    if pause_menu.open {
        return;
    }

    // エレベーターの初期化前にガイドを消さない。
    // initialize_elevator が走るまでは phase が None であり、
    // それを「アイドル以外」と扱うとガイド粒子が永久に隠れてしまう。
    if elevator.phase.is_none() {
        return;
    }

    if elevator.phase != Some(ElevatorPhase::Idle) {
        for (entity, _, _) in &particles {
            commands.entity(entity).despawn();
        }
        guide.dismissed = true;
        return;
    }

    let (Ok((player_entity, player_transform)), Some(elevator_start)) =
        (players.single(), elevator.start)
    else {
        return;
    };

    let player_position = player_transform.translation;
    let player_horizontal = Vec2::new(player_position.x, player_position.z);
    let elevator_horizontal = Vec2::new(elevator_start.x, elevator_start.z);
    if player_horizontal.distance(elevator_horizontal) <= GUIDE_DISMISS_DISTANCE {
        for (entity, _, _) in &particles {
            commands.entity(entity).despawn();
        }
        guide.dismissed = true;
        return;
    }

    if guide.dismissed {
        for (entity, _, _) in &particles {
            commands.entity(entity).despawn();
        }
        return;
    }

    let mesh = guide
        .mesh
        .get_or_insert_with(|| meshes.add(Sphere::new(1.0).mesh().uv(8, 6)))
        .clone();
    let material = guide
        .material
        .get_or_insert_with(|| {
            materials.add(StandardMaterial {
                base_color: Color::srgb(0.25, 0.85, 1.0),
                emissive: LinearRgba::rgb(0.15, 0.75, 1.0),
                unlit: true,
                ..default()
            })
        })
        .clone();

    let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);

    // 静止判定：プレイヤー位置がほぼ変わっていなければ粒子は既に
    // 正しい位置にいるので、パス再計算・レイキャストをスキップする。
    if last_player_position
        .is_some_and(|last| (last - player_position).length_squared() < 0.0004)
    {
        return;
    }
    *last_player_position = Some(player_position);

    let path_points = guide_path_points(player_position, elevator_start);

    // パスの進行方向に垂直なベクトル。障害物をよける際の左右判定に使う。
    let path_direction = Vec2::new(
        elevator_start.x - player_position.x,
        elevator_start.z - player_position.z,
    );
    let perp = if path_direction.length_squared() > 1e-6 {
        let dir = path_direction.normalize();
        Vec2::new(-dir.y, dir.x)
    } else {
        Vec2::X
    };

    // 各パス点の基準地面高さ。パスの高さ補間（プレイヤー中心→
    // エレベーター天面）から、両端それぞれの「足元／天面」の
    // 高さへ補正したものを lerp で求める。
    let player_ground_y = player_position.y - PLAYER_HALF_HEIGHT;
    let elevator_ground_y = elevator_start.y + PLATFORM_TOP_OFFSET;
    let point_count = path_points.len();

    // 既存粒子をインプレースで更新し、パスの増減分だけ spawn/despawn する。
    // 従来は毎フレーム全粒子（最大48個）を despawn→respawn しており、
    // エンティティ生成・破棄のチャーンが非常に大きかった。
    let mut particle_iter = particles.iter_mut();
    for (index, point) in path_points.iter().enumerate() {
        let progress = (index + 1) as f32 / point_count as f32;
        let baseline_y = player_ground_y.lerp(elevator_ground_y, progress);
        let Some(base_position) = guide_particle_position(
            &spatial_query,
            &names,
            &filter,
            point,
            baseline_y,
            perp,
        ) else {
            // 障害物をよけられなかった点は粒子を出さない
            // （誤った位置に誘導するより消す方が安全）。
            continue;
        };

        if let Some((_, mut transform, _)) = particle_iter.next() {
            // 値が変わる時だけ書き込み、Transform 伝播を抑える。
            if transform.translation != base_position {
                transform.translation = base_position;
            }
        } else {
            commands.spawn((
                GameplayEntity,
                ElevatorGuideParticle,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(base_position)
                    .with_scale(Vec3::splat(GUIDE_PARTICLE_RADIUS)),
            ));
        }
    }
    // パスが短くなった分の余剰粒子を消す。
    for (entity, _, _) in particle_iter {
        commands.entity(entity).despawn();
    }
    guide.created = true;
}

/// 移動中、エレベーターの目的地に発光粒子を表示する。
pub(crate) fn update_elevator_destination_guide(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    elevator: Res<ElevatorState>,
    mut dest_guide: ResMut<ElevatorDestinationGuideState>,
    mut particles: Query<(Entity, &mut Transform, &ElevatorDestinationParticle), Without<Player>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if pause_menu.open {
        return;
    }

    if elevator.phase != Some(ElevatorPhase::Moving) {
        for (entity, _, _) in &particles {
            commands.entity(entity).despawn();
        }
        dest_guide.created = false;
        return;
    }

    let Some(destination) = elevator.destination else {
        return;
    };

    let mesh = dest_guide
        .mesh
        .get_or_insert_with(|| meshes.add(Sphere::new(1.0).mesh().uv(8, 6)))
        .clone();
    let material = dest_guide
        .material
        .get_or_insert_with(|| {
            materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.5, 0.25),
                emissive: LinearRgba::rgb(1.0, 0.5, 0.25),
                unlit: true,
                ..default()
            })
        })
        .clone();

    if !dest_guide.created {
        // 目的地の粒子を生成
        for i in 0..3 {
            let angle = (i as f32 / 3.0) * std::f32::consts::PI * 2.0;
            let radius = 1.5;
            let offset = Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius);
            let base_position = destination + offset + Vec3::Y * 2.0;

            commands.spawn((
                GameplayEntity,
                ElevatorDestinationParticle {
                    base_position,
                    phase: i as f32 * 0.7,
                },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(base_position)
                    .with_scale(Vec3::splat(GUIDE_PARTICLE_RADIUS * 1.5)),
            ));
        }
        dest_guide.created = true;
    } else {
        // 既存の粒子をアニメーション
        for (_, mut transform, particle) in &mut particles {
            let bob = (time.elapsed_secs() * 3.0 + particle.phase).sin() * 0.3;
            let pulse = 0.9 + (time.elapsed_secs() * 4.0 + particle.phase).sin().abs() * 0.4;
            transform.translation = particle.base_position + Vec3::Y * bob;
            transform.scale = Vec3::splat(GUIDE_PARTICLE_RADIUS * 1.5 * pulse);
        }
    }
}

