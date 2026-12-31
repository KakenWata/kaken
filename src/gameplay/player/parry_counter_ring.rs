//! パリィ・回避カウンター窓中の「攻撃範囲」インジケータ。
//!
//! パリィ成功後のカウンター窓（`parry_counter_timer`）が開いている間、
//! カウンター攻撃が届くあたりにカメラ方向を向いた発光リングを表示する。
//! 「光の円」としてプレイヤーの視点から見えるよう、リングは常に
//! カメラの方を向くビルボード表示にする。

use bevy::math::primitives::Annulus;
use bevy::prelude::*;

use crate::gameplay::camera::TpsCamera;
use crate::gameplay::character::Character;
use crate::gameplay::{GameplayEntity, PauseMenuState, Player};

/// リングの内側半径 [m]。
const RING_INNER_RADIUS: f32 = 1.05;
/// リングの外側半径 [m]。カウンター攻撃の実効半径（約2.0m）を
/// リングの内側がカバーする程度に取る。
const RING_OUTER_RADIUS: f32 = 1.55;
/// プレイヤー正面からリング中心までの距離 [m]。
const RING_FORWARD_OFFSET: f32 = 1.7;
/// プレイヤー足元からリング中心までの高さ [m]。
const RING_HEIGHT: f32 = 1.15;
/// 脈動の速さ [rad/s]。
const RING_PULSE_SPEED: f32 = 7.0;
/// 脈動の振れ幅（スケール比）。
const RING_PULSE_AMOUNT: f32 = 0.08;

/// カウンター窓インジケータのリングエンティティ。
#[derive(Component)]
pub struct ParryCounterRing;

/// カウンター窓が開いている間だけリングを表示し、閉じたら消す。
pub fn update_parry_counter_ring(
    time: Res<Time>,
    pause: Res<PauseMenuState>,
    settings: Option<Res<crate::menu::settings::GameSettings>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    // players は &Transform、rings は &mut Transform を触るため、
    // B0001 回避のために Without で両者を排他にする。
    players: Query<
        (Entity, &Character, &Transform),
        (With<Player>, Without<ParryCounterRing>),
    >,
    cameras: Query<&GlobalTransform, (With<TpsCamera>, With<Camera>)>,
    mut rings: Query<
        (Entity, &mut Transform, &MeshMaterial3d<StandardMaterial>),
        (With<ParryCounterRing>, Without<Player>),
    >,
) {
    if pause.open {
        return;
    }
    let enabled = settings
        .as_deref()
        .is_none_or(|s| s.fx_parry_effect_enabled);

    let player = players.iter().next();
    let active = enabled
        && player.is_some_and(|(_, character, _)| {
            character.parry_counter_timer > 0.0 && character.counter_strike_ready
        });

    if !active {
        for (entity, _, _) in &rings {
            commands.entity(entity).despawn();
        }
        return;
    }

    let Some((_, _, player_transform)) = player else {
        return;
    };
    let camera_pos = cameras
        .iter()
        .next()
        .map(|g| g.translation())
        .unwrap_or_else(|| player_transform.translation + Vec3::Y * 2.0);

    let forward = player_transform.rotation * Vec3::NEG_Z;
    let center = player_transform.translation
        + Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero() * RING_FORWARD_OFFSET
        + Vec3::Y * RING_HEIGHT;

    let pulse = (time.elapsed_secs() * RING_PULSE_SPEED).sin() * 0.5 + 0.5;
    let scale = 1.0 + RING_PULSE_AMOUNT * pulse;
    // カメラの方を向く回転（Annulus はローカル XY 平面・法線 +Z）。
    let to_camera = (camera_pos - center).normalize_or_zero();
    let rotation = Quat::from_rotation_arc(Vec3::Z, to_camera);
    let desired = Transform::from_translation(center)
        .with_rotation(rotation)
        .with_scale(Vec3::splat(scale));

    // 既存リングがあれば追従、無ければ生成する。
    let mut spawned = false;
    for (entity, mut transform, mat) in &mut rings {
        spawned = true;
        *transform = desired;
        if let Some(mut material) = materials.get_mut(&mat.0) {
            material.base_color = Color::srgba(1.0, 0.55 + 0.2 * pulse, 0.08, 0.75);
        }
        let _ = entity;
    }
    if !spawned {
        let material = materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.65, 0.08, 0.75),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        });
        commands.spawn((
            GameplayEntity,
            ParryCounterRing,
            Name::new("ParryCounterRing"),
            Mesh3d(meshes.add(Annulus::new(RING_INNER_RADIUS, RING_OUTER_RADIUS))),
            MeshMaterial3d(material),
            desired,
            Visibility::Visible,
        ));
    }
}
