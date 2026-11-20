use avian3d::prelude::*;
use avian3d::spatial_query::RayHitData;
use bevy::prelude::*;

use super::constants::{
    PLAYER_COLLIDER_HALF_HEIGHT, PLAYER_GROUND_PROBE_DISTANCE, SHARED_GROUND_PROBE,
};
use super::player::ground_stick::player_ground_ray_origin_with_height;
use super::ray_debug;
use super::scene::PlayerColliderInitialized;
use super::Player;

/// 共有グラウンドプローブのレイキャスト結果（エンティティごと）。
#[derive(Resource, Default)]
pub struct PlayerGroundProbe {
    hits: Vec<(Entity, Option<RayHitData>)>,
}

impl PlayerGroundProbe {
    /// 今フレームの共有グラウンドヒットを `entity` 分だけ返す。
    pub fn hit_for(&self, entity: Entity) -> Option<RayHitData> {
        self.hits
            .iter()
            .find(|(hit_entity, _)| *hit_entity == entity)
            .and_then(|(_, hit)| *hit)
    }
}

/// プレイヤーごとに、共有の下向きグラウンドレイを1フレーム1回だけ飛ばす。
///
/// `update_ik_grounding`、`player_animation`、`player_footsteps` は
/// まったく同じレイ（同一起点・方向・距離・除外フィルタ）を発行しているため、
/// ここで1回だけ実行して結果を共有すれば、結果は同一のまま
/// レイキャストを3回から1回に削減できる。
/// 従来のシステムごとのキャストに戻すには `constants.rs` の
/// `SHARED_GROUND_PROBE` を `false` にする。
pub fn probe_player_ground(
    mut probe: ResMut<PlayerGroundProbe>,
    players: Query<
        (Entity, &Transform, Option<&PlayerColliderInitialized>),
        With<Player>,
    >,
    spatial_query: SpatialQuery,
) {
    probe.hits.clear();
    if !SHARED_GROUND_PROBE {
        return;
    }

    for (entity, transform, collider_info) in &players {
        let half_height = collider_info
            .map(|info| info.half_height)
            .unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let hit = ray_debug::cast_ray(
            &spatial_query,
            player_ground_ray_origin_with_height(transform.translation, half_height),
            Dir3::NEG_Y,
            PLAYER_GROUND_PROBE_DISTANCE,
            true,
            &SpatialQueryFilter::from_excluded_entities([entity]),
        );
        probe.hits.push((entity, hit));
    }
}
