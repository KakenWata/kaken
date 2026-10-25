use avian3d::prelude::*;
use bevy::prelude::*;

use super::{PLAYER_HEIGHT, Player};

/// Component to track IK-related state for an entity
#[derive(Component, Default)]
pub struct IkState {
    pub grounded: bool,
    pub ground_normal: Option<Vec3>,
    pub ground_distance: Option<f32>,
}

/// Component to mark foot bones for IK
#[derive(Component)]
pub struct FootBone {
    pub side: FootSide,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FootSide {
    Left,
    Right,
}

/// System to identify and mark foot bones in the player model based on actual bone names
pub fn identify_foot_bones(
    mut commands: Commands,
    player_query: Query<(Entity, &Children), With<Player>>,
    children_query: Query<&Children>,
    name_query: Query<&Name>,
) {
    for (_player_entity, children) in &player_query {
        for &child in children {
            mark_foot_bones_recursive(child, &mut commands, &children_query, name_query.clone());
        }
    }
}

fn mark_foot_bones_recursive(
    entity: Entity,
    commands: &mut Commands,
    children_query: &Query<&Children>,
    name_query: Query<&Name>,
) {
    if let Ok(name) = name_query.get(entity) {
        let name_str = name.as_str();

        let is_target_foot = name_str == "Foot_L"
            || name_str == "Toe_L"
            || name_str == "Foot_R"
            || name_str == "Toe_R";

        if is_target_foot {
            let side = if name_str.ends_with("_L") {
                FootSide::Left
            } else {
                FootSide::Right
            };
            // info!(
            //     "[IK] Marking accurate foot bone: {} as {:?}",
            //     name_str, side
            // );
            commands.entity(entity).insert(FootBone { side });
        }
    }

    if let Ok(children) = children_query.get(entity) {
        for &child in children {
            mark_foot_bones_recursive(child, commands, children_query, name_query.clone());
        }
    }
}

/// System to update IK state based on ground detection
pub fn update_ik_grounding(
    mut query: Query<(Entity, &GlobalTransform, &mut IkState), With<Player>>,
    spatial_query: SpatialQuery,
) {
    for (entity, transform, mut ik_state) in &mut query {
        let ray_origin = transform.translation() + Vec3::Y * 0.2;
        let ground_check_distance = PLAYER_HEIGHT * 0.6 + 0.4;
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);

        if let Some(hit) = spatial_query.cast_ray(
            ray_origin,
            Dir3::NEG_Y,
            ground_check_distance,
            true,
            &filter,
        ) {
            ik_state.grounded = true;
            ik_state.ground_normal = Some(hit.normal);
            ik_state.ground_distance = Some(hit.distance);
        } else {
            ik_state.grounded = false;
            ik_state.ground_normal = None;
            ik_state.ground_distance = None;
        }
    }
}

/// System to adjust foot bone positions to ground level
/// Uses world-space calculations and proper local-to-world transformations
pub fn update_foot_ik(
    player_query: Query<(&GlobalTransform, &IkState), With<Player>>,
    mut foot_query: Query<(&FootBone, &mut Transform, &GlobalTransform), Without<Player>>,
    spatial_query: SpatialQuery,
) {
    for (player_transform, ik_state) in &player_query {
        if !ik_state.grounded {
            continue;
        }

        let filter = SpatialQueryFilter::default();

        for (_foot, mut foot_transform, foot_global) in &mut foot_query {
            // Current foot world position
            let foot_world_pos = foot_global.translation();

            // Cast ray from foot position downward to find ground
            let ray_origin = foot_world_pos + Vec3::Y * 0.5;
            let ray_distance = 2.0;

            if let Some(hit) =
                spatial_query.cast_ray(ray_origin, Dir3::NEG_Y, ray_distance, true, &filter)
            {
                // Calculate target world position on ground
                let target_world_y = ray_origin.y - hit.distance;

                // Only adjust if the foot is above or below ground
                let height_diff = target_world_y - foot_world_pos.y;

                if height_diff.abs() > 0.01 {
                    // Calculate the target world position (keep X/Z, only change Y)
                    let target_world_pos =
                        Vec3::new(foot_world_pos.x, target_world_y, foot_world_pos.z);

                    // Convert world position to local position relative to player
                    let world_to_player = player_transform.to_matrix().inverse();
                    let target_local_pos = world_to_player.transform_point3(target_world_pos);

                    // Apply the local position to the foot bone
                    // We only adjust the Y component to keep X/Z stable
                    // The offset is the difference between current and target local Y
                    let current_local_y = foot_transform.translation.y;
                    let y_offset = target_local_pos.y - current_local_y;
                    foot_transform.translation.y += y_offset * 0.3;
                }
            }
        }
    }
}

/// Plugin for IK systems
pub struct IkPlugin;

impl Plugin for IkPlugin {
    fn build(&self, app: &mut App) {
        // IK systems temporarily disabled to fix animation issues
        // app.add_systems(Update, (update_ik_grounding, identify_foot_bones))
        //     .add_systems(PostUpdate, update_foot_ik);
    }
}
