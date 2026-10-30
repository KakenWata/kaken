use crate::AppState;
use avian3d::prelude::*;
use bevy::app::AnimationSystems;
use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;
use std::collections::HashMap;

use super::{
    MIN_GROUND_NORMAL_Y, PLAYER_GROUND_PROBE_DISTANCE, PLAYER_GROUND_PROBE_START, Player,
    player_ground_ray_origin,
};

const FOOT_RAY_START: f32 = 0.25;
const FOOT_RAY_DISTANCE: f32 = 2.5;
const MAX_VISUAL_ROOT_STEP: f32 = 0.04;
const FLOATING_FEET_TOLERANCE: f32 = 0.08;
const FOOT_CONTACT_TARGET_DEPTH: f32 = 0.01;
const VISUAL_ROOT_CORRECTION_DEADZONE: f32 = 0.002;
const PLAYER_ARMATURE_BIND_ROTATION: Quat =
    Quat::from_xyzw(0.16216345, -0.11740413, -0.019830104, 0.979554);
const PLAYER_ARMATURE_BIND_TRANSLATION: Vec3 = Vec3::new(0.0016083, -0.02752477, -0.24230832);

pub fn upright_player_visual_transform() -> Transform {
    let facing = Quat::from_rotation_y(std::f32::consts::PI);
    let armature_up = PLAYER_ARMATURE_BIND_ROTATION * Vec3::Y;
    let alignment = Quat::from_rotation_arc(armature_up, Vec3::Y);
    let rotation = facing * alignment;
    let translation =
        facing * (PLAYER_ARMATURE_BIND_TRANSLATION - alignment * PLAYER_ARMATURE_BIND_TRANSLATION);

    Transform {
        translation,
        rotation,
        ..default()
    }
}

#[derive(Component, Default)]
pub struct IkState {
    pub grounded: bool,
    pub ground_normal: Option<Vec3>,
    pub ground_distance: Option<f32>,
}

#[derive(Component)]
pub struct FootBone {
    pub player: Entity,
    pub toe: Entity,
}

#[derive(Component)]
pub struct PlayerVisualRoot;

pub fn identify_foot_bones(
    mut commands: Commands,
    player_query: Query<(Entity, &Children), With<Player>>,
    children_query: Query<&Children>,
    name_query: Query<&Name, Without<FootBone>>,
) {
    for (player_entity, children) in &player_query {
        for &child in children {
            mark_foot_bones_recursive(
                child,
                player_entity,
                &mut commands,
                &children_query,
                &name_query,
            );
        }
    }
}

fn mark_foot_bones_recursive(
    entity: Entity,
    player: Entity,
    commands: &mut Commands,
    children_query: &Query<&Children>,
    name_query: &Query<&Name, Without<FootBone>>,
) {
    if let Ok(name) = name_query.get(entity) {
        let toe_name = match name.as_str() {
            "Foot_L" => Some("Toe_L"),
            "Foot_R" => Some("Toe_R"),
            _ => None,
        };

        if let Some(toe_name) = toe_name {
            if let Ok(children) = children_query.get(entity) {
                if let Some(toe) = children.iter().find(|child| {
                    name_query
                        .get(*child)
                        .is_ok_and(|child_name| child_name.as_str() == toe_name)
                }) {
                    commands.entity(entity).insert(FootBone { player, toe });
                }
            }
        }
    }

    if let Ok(children) = children_query.get(entity) {
        for &child in children {
            mark_foot_bones_recursive(child, player, commands, children_query, name_query);
        }
    }
}

pub fn update_ik_grounding(
    mut query: Query<(Entity, &Transform, &mut IkState), With<Player>>,
    spatial_query: SpatialQuery,
) {
    for (entity, transform, mut ik_state) in &mut query {
        let ray_origin = player_ground_ray_origin(transform.translation);
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        let ground = spatial_query.cast_ray(
            ray_origin,
            Dir3::NEG_Y,
            PLAYER_GROUND_PROBE_DISTANCE,
            true,
            &filter,
        );

        if let Some(hit) = ground.filter(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y) {
            let gap = hit.distance - PLAYER_GROUND_PROBE_START;
            ik_state.grounded = gap <= PLAYER_GROUND_PROBE_DISTANCE - PLAYER_GROUND_PROBE_START;
            ik_state.ground_normal = Some(hit.normal);
            ik_state.ground_distance = Some(gap.max(0.0));
        } else {
            ik_state.grounded = false;
            ik_state.ground_normal = None;
            ik_state.ground_distance = None;
        }
    }
}

pub fn update_foot_grounding(
    pause_menu: Res<super::PauseMenuState>,
    time: Res<Time>,
    settings: Res<crate::menu::settings::GameSettings>,
    player_query: Query<(Entity, &Transform, &IkState), (With<Player>, Without<PlayerVisualRoot>)>,
    name_query: Query<&Name>,
    mut foot_queries: ParamSet<(
        Query<(Entity, &FootBone, &ChildOf)>,
        Query<(Entity, &mut Transform), With<PlayerVisualRoot>>,
        TransformHelper,
    )>,
    spatial_query: SpatialQuery,
    mut gizmos: Gizmos,
    mut debug_timer: Local<Option<Timer>>,
) {
    if pause_menu.open {
        return;
    }

    if player_query.is_empty() {
        return;
    }

    let foot_bones: Vec<(Entity, Entity, Entity)> = foot_queries
        .p0()
        .iter()
        .filter_map(|(foot_entity, foot, _)| {
            player_query
                .get(foot.player)
                .is_ok()
                .then_some((foot_entity, foot.player, foot.toe))
        })
        .collect();

    let mut player_corrections = HashMap::<Entity, Vec<f32>>::new();
    let mut foot_debug = Vec::new();

    for (foot_entity, player_entity, toe_entity) in foot_bones {
        let (foot_world, toe_world) = {
            let transform_helper = foot_queries.p2();
            let Ok(foot_world) = transform_helper.compute_global_transform(foot_entity) else {
                continue;
            };
            let Ok(toe_world) = transform_helper.compute_global_transform(toe_entity) else {
                continue;
            };
            (foot_world, toe_world)
        };

        let toe_position = toe_world.translation();
        let ray_origin = toe_position + Vec3::Y * FOOT_RAY_START;
        let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
        let hit = spatial_query
            .cast_ray(ray_origin, Dir3::NEG_Y, FOOT_RAY_DISTANCE, true, &filter)
            .filter(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y);
        let hit_details = hit.map(|hit| {
            (
                ray_origin.y - hit.distance,
                name_query
                    .get(hit.entity)
                    .map_or_else(|_| format!("{:?}", hit.entity), |name| name.to_string()),
            )
        });
        let ground_y = hit_details.as_ref().map(|(ground_y, _)| *ground_y);
        let correction = ground_y.map(|ground_y| ground_y - toe_position.y);

        if let Some(correction) = correction {
            if player_query
                .get(player_entity)
                .is_ok_and(|(_, _, state)| state.grounded)
            {
                player_corrections
                    .entry(player_entity)
                    .or_default()
                    .push(correction);
            }
        }

        foot_debug.push((
            player_entity,
            foot_entity,
            foot_world.translation(),
            toe_position,
            ground_y,
            correction,
            hit_details.map(|(_, collider)| collider),
        ));
    }

    let timer = debug_timer.get_or_insert_with(|| Timer::from_seconds(1.0, TimerMode::Repeating));
    timer.tick(time.delta());
    if timer.just_finished() && settings.show_ik_debug {
        for (player_entity, player_transform, ik_state) in &player_query {
            let feet = foot_debug
                .iter()
                .filter(|(entity, ..)| *entity == player_entity)
                .map(|(_, foot, ankle, toe, ground, gap, collider)| {
                    format!(
                        "foot={foot:?} ankle=({:.2},{:.2},{:.2}) toe=({:.2},{:.2},{:.2}) collider={} ground_y={} ground_toe_gap={}",
                        ankle.x,
                        ankle.y,
                        ankle.z,
                        toe.x,
                        toe.y,
                        toe.z,
                        collider.as_deref().unwrap_or("MISS"),
                        ground.map_or_else(|| "MISS".to_string(), |y| format!("{y:.3}")),
                        gap.map_or_else(|| "MISS".to_string(), |gap| format!("{gap:.3}")),
                    )
                })
                .collect::<Vec<_>>()
                .join(" | ");
            let root_up = player_transform.rotation * Vec3::Y;
            let root_tilt = root_up.angle_between(Vec3::Y).to_degrees();
            let model_up = player_transform.rotation
                * upright_player_visual_transform().rotation
                * PLAYER_ARMATURE_BIND_ROTATION
                * Vec3::Y;
            let model_tilt = model_up.angle_between(Vec3::Y).to_degrees();
            info!(
                "[IK debug] player={player_entity:?} root=({:.2},{:.2},{:.2}) root_tilt={root_tilt:.2}deg model_tilt={model_tilt:.2}deg grounded={} ground_gap={} toe_target_gap={:.3} feet: {}",
                player_transform.translation.x,
                player_transform.translation.y,
                player_transform.translation.z,
                ik_state.grounded,
                ik_state
                    .ground_distance
                    .map_or_else(|| "MISS".to_string(), |gap| format!("{gap:.3}")),
                FOOT_CONTACT_TARGET_DEPTH,
                feet
            );
        }
    }

    if settings.show_ik_debug {
        for (player_entity, player_transform, ik_state) in &player_query {
            let probe_start = player_ground_ray_origin(player_transform.translation);
            let probe_end = probe_start - Vec3::Y * PLAYER_GROUND_PROBE_DISTANCE;
            let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
            let probe_hit = spatial_query.cast_ray(
                probe_start,
                Dir3::NEG_Y,
                PLAYER_GROUND_PROBE_DISTANCE,
                true,
                &filter,
            );
            let probe_color = if ik_state.grounded && probe_hit.is_some() {
                Color::srgb(0.1, 1.0, 0.2)
            } else {
                Color::srgb(1.0, 0.1, 0.1)
            };
            gizmos.line(probe_start, probe_end, probe_color);
        }

        for (_, _, ankle, toe, ground_y, gap, _) in &foot_debug {
            let Some(ground_y) = ground_y else {
                gizmos.line(
                    *toe,
                    *toe - Vec3::Y * FOOT_RAY_DISTANCE,
                    Color::srgb(1.0, 0.1, 0.1),
                );
                continue;
            };
            let ground_point = Vec3::new(toe.x, *ground_y, toe.z);
            let color = match gap {
                Some(gap)
                    if (*gap - FOOT_CONTACT_TARGET_DEPTH).abs()
                        <= VISUAL_ROOT_CORRECTION_DEADZONE =>
                {
                    Color::srgb(0.1, 1.0, 0.2)
                }
                Some(gap) if *gap < FOOT_CONTACT_TARGET_DEPTH => Color::srgb(1.0, 0.5, 0.1),
                _ => Color::srgb(0.2, 0.6, 1.0),
            };
            gizmos.line(*ankle, *toe, Color::srgb(0.2, 0.8, 1.0));
            gizmos.line(*toe, ground_point, color);
            gizmos.line(
                ground_point - Vec3::X * 0.06,
                ground_point + Vec3::X * 0.06,
                color,
            );
            gizmos.line(
                ground_point - Vec3::Z * 0.06,
                ground_point + Vec3::Z * 0.06,
                color,
            );
        }
    }

    for (player_entity, corrections) in player_corrections {
        if !player_query
            .get(player_entity)
            .is_ok_and(|(_, _, state)| state.grounded)
        {
            continue;
        }
        let Some(correction) = shared_floating_offset(&corrections) else {
            continue;
        };
        if !correction.is_finite() {
            continue;
        }

        if let Ok((visual_root_entity, mut visual_root)) = foot_queries.p1().single_mut() {
            // Re-evaluate the actual toe-to-ground error every frame.
            // Negative correction means the toes are above the ground, so lower
            // the visual root. Positive correction means penetration, so raise it.
            // Do not clamp against a remembered startup height: that can leave
            // the feet permanently floating when the initial offset is large.
            let step = correction.clamp(-MAX_VISUAL_ROOT_STEP, MAX_VISUAL_ROOT_STEP);
            visual_root.translation.y += step;
        } else {
            warn!("[IK] Expected one PlayerVisualRoot for player {player_entity:?}");
        }
    }
}

fn shared_floating_offset(corrections: &[f32]) -> Option<f32> {
    if corrections.len() != 2 || corrections.iter().any(|offset| !offset.is_finite()) {
        return None;
    }

    let difference = (corrections[0] - corrections[1]).abs();
    if difference > FLOATING_FEET_TOLERANCE {
        return None;
    }

    let average = (corrections[0] + corrections[1]) * 0.5;
    let correction = average - FOOT_CONTACT_TARGET_DEPTH;
    (correction.abs() > VISUAL_ROOT_CORRECTION_DEADZONE).then_some(correction)
}

pub struct IkPlugin;

impl Plugin for IkPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (identify_foot_bones, update_ik_grounding)
                .chain()
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            PostUpdate,
            update_foot_grounding
                .run_if(in_state(AppState::InGame))
                .after(AnimationSystems)
                .before(TransformSystems::Propagate),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_offset_adjusts_model_without_repositioning_foot_bones() {
        assert_eq!(shared_floating_offset(&[-0.3, -0.32]), Some(-0.32));
    }

    #[test]
    fn shared_offset_does_not_move_the_model_when_only_one_foot_is_raised() {
        assert_eq!(shared_floating_offset(&[0.0, -0.3]), None);
    }

    #[test]
    fn shared_offset_corrects_small_model_floating() {
        assert_eq!(shared_floating_offset(&[-0.05, -0.06]), Some(-0.065));
    }

    #[test]
    fn shared_offset_corrects_a_few_millimeters_of_foot_floating() {
        let correction = shared_floating_offset(&[-0.006, -0.006]).unwrap();
        assert!((correction - -0.016).abs() < 0.000001);
    }

    #[test]
    fn shared_offset_stops_when_the_contact_target_is_reached() {
        assert_eq!(shared_floating_offset(&[0.01, 0.01]), None);
    }

    #[test]
    fn player_visual_transform_compensates_armature_tilt_without_moving_its_origin() {
        let transform = upright_player_visual_transform();
        let model_up = transform.rotation * PLAYER_ARMATURE_BIND_ROTATION * Vec3::Y;

        assert!(model_up.angle_between(Vec3::Y) < 0.001);
        let original_origin =
            Quat::from_rotation_y(std::f32::consts::PI) * PLAYER_ARMATURE_BIND_TRANSLATION;
        let corrected_origin =
            transform.translation + transform.rotation * PLAYER_ARMATURE_BIND_TRANSLATION;
        assert!(original_origin.distance(corrected_origin) < 0.0001);
    }
}
