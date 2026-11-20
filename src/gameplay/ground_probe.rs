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

/// Per-entity result of the shared downward ground probe raycast.
#[derive(Resource, Default)]
pub struct PlayerGroundProbe {
    hits: Vec<(Entity, Option<RayHitData>)>,
}

impl PlayerGroundProbe {
    /// Returns this frame's shared ground hit for `entity`, if any.
    pub fn hit_for(&self, entity: Entity) -> Option<RayHitData> {
        self.hits
            .iter()
            .find(|(hit_entity, _)| *hit_entity == entity)
            .and_then(|(_, hit)| *hit)
    }
}

/// Casts the shared downward ground ray once per player per frame.
///
/// `update_ik_grounding`, `player_animation`, and `player_footsteps` all issue
/// the exact same ray (same origin, direction, distance, and exclusion
/// filter), so running it here keeps the results identical while reducing
/// three raycasts to one. Set `SHARED_GROUND_PROBE` to `false` in
/// `constants.rs` to restore the per-system casts.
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
