//! 地形メッシュに埋まったプレイヤーを検出して床の上へ押し出す回復システム。

use super::colliders::is_floor;
use super::*;
use crate::gameplay::constants::PLAYER_COLLIDER_HALF_HEIGHT;
use crate::gameplay::ray_debug;

/// 地形回復で許容する最大埋め込み深さ(メートル)。
/// これより深く沈んだ場合は別の問題(奈落落下等)なので回復しない。
const TERRAIN_RECOVERY_MAX_DISTANCE: f32 = 12.0;
/// 足元と床の間に確保するクリアランス(メートル)。
const TERRAIN_RECOVERY_CLEARANCE: f32 = 0.02;

/// 埋め込みプレイヤーの地形回復レイが実行される間隔（固定tick数）。
/// `1` は毎tickチェック（従来の動作）。大きい値ほど低速マシンでの
/// レイキャストを減らせるが、回復検出がわずかに遅れる。
const TERRAIN_RECOVERY_INTERVAL_TICKS: u32 = 4;

/// プレイヤーが床メッシュにめり込んでいる場合の回復先Y座標を返す。
/// めり込みが `TERRAIN_RECOVERY_CLEARANCE` 以下、または
/// `TERRAIN_RECOVERY_MAX_DISTANCE` より深い場合は `None`。
pub(super) fn terrain_recovery_target(
    player_position: Vec3,
    floor_y: f32,
    half_height: f32,
) -> Option<f32> {
    let player_feet_y = player_position.y - half_height;
    let penetration = floor_y - player_feet_y;

    if penetration <= TERRAIN_RECOVERY_CLEARANCE || penetration > TERRAIN_RECOVERY_MAX_DISTANCE {
        return None;
    }

    Some(floor_y + half_height + TERRAIN_RECOVERY_CLEARANCE)
}

pub(in crate::gameplay) fn recover_players_inside_terrain(
    mut players: ParamSet<(
        Query<
            (
                Entity,
                &mut Position,
                &mut Transform,
                &mut LinearVelocity,
                Option<&super::super::scene::PlayerColliderInitialized>,
            ),
            With<Player>,
        >,
        SpatialQuery,
    )>,
    names: Query<&Name>,
    mut recovery_tick: Local<u32>,
) {
    *recovery_tick = recovery_tick.wrapping_add(1);
    if *recovery_tick % TERRAIN_RECOVERY_INTERVAL_TICKS != 0 {
        return;
    }

    let player_positions = players
        .p0()
        .iter()
        .map(|(entity, position, _, velocity, collider_info)| {
            (
                entity,
                position.0,
                velocity.y,
                collider_info.map(|info| info.half_height),
            )
        })
        .collect::<Vec<_>>();
    let mut recoveries = Vec::new();

    for (entity, player_position, vertical_velocity, collider_half_height) in player_positions {
        let half_height = collider_half_height.unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let feet = player_position - Vec3::Y * half_height;
        let ray_origin = feet + Vec3::Y * TERRAIN_RECOVERY_CLEARANCE;
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        let hit = ray_debug::cast_ray_predicate(
            &players.p1(),
            ray_origin,
            Dir3::Y,
            TERRAIN_RECOVERY_MAX_DISTANCE,
            true,
            &filter,
            &|collider| names.get(collider).is_ok_and(is_floor),
        );

        if let Some(hit) = hit {
            let floor_y = ray_origin.y + hit.distance;
            if let Some(recovery_y) = terrain_recovery_target(player_position, floor_y, half_height)
            {
                warn!(
                    "[Map collider] Recovered embedded player={entity:?} from y={:.3} to y={recovery_y:.3} half_height={half_height:.3}",
                    player_position.y
                );
                recoveries.push((entity, recovery_y, vertical_velocity.max(0.0)));
            }
        }
    }

    for (entity, recovery_y, vertical_velocity) in recoveries {
        if let Ok((_, mut position, mut transform, mut velocity, _)) = players.p0().get_mut(entity)
        {
            position.0.y = recovery_y;
            transform.translation.y = recovery_y;
            velocity.y = vertical_velocity;
        }
    }
}
