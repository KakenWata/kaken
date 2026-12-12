use avian3d::prelude::*;
use bevy::prelude::*;

use crate::gameplay::ray_debug;
use crate::gameplay::{GameplayEntity, PauseMenuState, Player};

use super::state::*;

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
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    // プレイヤーがほぼ静止している間はパスも粒子位置も変わらないため、
    // レイキャスト（最大48本/フレーム）と行列更新をまるごと省略する。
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

    // 既存粒子をインプレースで更新し、パスの増減分だけ spawn/despawn する。
    // 従来は毎フレーム全粒子（最大48個）を despawn→respawn しており、
    // エンティティ生成・破棄のチャーンが非常に大きかった。
    let mut particle_iter = particles.iter_mut();
    for point in &path_points {
        let ray_origin = *point + Vec3::Y * 40.0;
        let base_position = ray_debug::cast_ray(
            &spatial_query,
            ray_origin,
            Dir3::NEG_Y,
            80.0,
            true,
            &filter,
        )
        .map(|hit| ray_origin - Vec3::Y * hit.distance + Vec3::Y * GUIDE_PARTICLE_GROUND_OFFSET)
        .unwrap_or(*point + Vec3::Y * GUIDE_PARTICLE_GROUND_OFFSET);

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

