use super::super::*;

use crate::gameplay::PauseMenuState;
use crate::gameplay::constants::{
    MIN_GROUND_NORMAL_Y, PLAYER_COLLIDER_HALF_HEIGHT, PLAYER_GROUND_PROBE_DISTANCE,
};

use super::ground_stick::{
    PLAYER_GROUND_STICK_MAX_VERTICAL_SPEED, is_player_walkable_surface,
    player_ground_ray_origin_with_height, step_up_debug_enabled,
};

// Step-up tuning constants.
const PLAYER_STEP_UP_MAX_HEIGHT: f32 = 3.0;
const PLAYER_STEP_UP_MIN_HEIGHT: f32 = 0.01;
const PLAYER_STEP_PROBE_FORWARD: f32 = 0.40;

// Height above feet for the forward wall-detection ray (chest height).
const PLAYER_STEP_WALL_PROBE_HEIGHT: f32 = 14.0; // 1.4
// How far the forward wall-detection ray looks (a little beyond the vertical probe).
const PLAYER_STEP_WALL_PROBE_DISTANCE: f32 = PLAYER_STEP_PROBE_FORWARD + 3.0; //0.3
// Ignore vertical probe hits whose distance is almost zero: the probe origin
// is already embedded in a solid (e.g. pushed into a tall wall), so it is not
// standing before a climbable step top.
const PLAYER_STEP_PROBE_MIN_HIT_DISTANCE: f32 = 0.001;
// When the step-up probe fails (no surface, too steep, embedded in a wall),
// cool down this long before probing again so the physics/position-snap fight
// does not run every fixed frame and degrade FPS.
const PLAYER_STEP_UP_FAIL_COOLDOWN_SEC: f32 = 0.3;

// Step climb velocity time constant: time (in seconds) for the player to reach
// the target step height via vertical velocity. Larger values = slower, smoother climb.
const STEP_CLIMB_TIME_CONSTANT: f32 = 0.15;
// When the player is within this height delta of the target step height, the
// climb is considered complete and stabilization begins.
const STEP_CLIMB_HEIGHT_TOLERANCE: f32 = 100.0; //0.02;

fn step_up_target_y(feet_y: f32, surface_y: f32, half_height: f32) -> Option<f32> {
    let rise = surface_y - feet_y;
    (PLAYER_STEP_UP_MIN_HEIGHT..=PLAYER_STEP_UP_MAX_HEIGHT)
        .contains(&rise)
        .then_some(surface_y + half_height)
}

pub(in crate::gameplay) fn step_up_small_obstacles(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut players: ParamSet<(
        Query<
            (
                Entity,
                &mut Position,
                &mut Transform,
                &mut LinearVelocity,
                Option<&crate::gameplay::scene::PlayerColliderInitialized>,
            ),
            With<Player>,
        >,
        SpatialQuery,
    )>,
    names: Query<&Name>,
    // Shared by all players (there is only one player). Cooldown step-up
    // probing after repeated failures so the player does not raycast and
    // position-snap every fixed frame while pushing into an unclimbable wall.
    mut step_up_fail_cooldown: Local<f32>,
) {
    if pause_menu.open {
        return;
    }

    let delta_secs = time.delta_secs();

    // Back off from probing while we keep failing to find a climbable step
    // (e.g. the player is walking into a tall wall). Probing every fixed frame
    // while nothing can change wastes time, and snapping the player into a
    // wall makes the physics engine fight back, which caused FPS degradation.
    if *step_up_fail_cooldown > 0.0 {
        *step_up_fail_cooldown = (*step_up_fail_cooldown - delta_secs).max(0.0);
        if step_up_debug_enabled() {
            info!(
                "[StepUp] cooldown active, remaining={:.3}s",
                *step_up_fail_cooldown
            );
        }
        return;
    }

    let player_states = players
        .p0()
        .iter()
        .map(|(entity, position, _, velocity, collider_info)| {
            (
                entity,
                position.0,
                Vec2::new(velocity.x, velocity.z),
                velocity.y,
                collider_info.map(|info| info.half_height),
            )
        })
        .collect::<Vec<_>>();
    let mut step_ups = Vec::new();

    for (entity, player_position, horizontal_velocity, vertical_velocity, collider_half_height) in
        player_states
    {
        if vertical_velocity > 0.1 || vertical_velocity < -PLAYER_GROUND_STICK_MAX_VERTICAL_SPEED {
            continue;
        }

        let Some(direction) =
            Dir3::new(Vec3::new(horizontal_velocity.x, 0.0, horizontal_velocity.y)).ok()
        else {
            continue;
        };

        let half_height = collider_half_height.unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let feet_y = player_position.y - half_height;
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        let ground_origin = player_ground_ray_origin_with_height(player_position, half_height);
        let grounded = ray_debug::cast_ray_predicate(
            &players.p1(),
            ground_origin,
            Dir3::NEG_Y,
            PLAYER_GROUND_PROBE_DISTANCE,
            true,
            &filter,
            &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
        )
        .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y);
        if !grounded {
            continue;
        }

        // Only step up when actually moving horizontally into the obstacle.
        // Prevents fighting the physics engine every frame when standing still,
        // which caused FPS degradation.
        // Step detection is always enabled - no speed check
        // (FPS prevention handled by cooldown system)

        // 1. Detect a wall/step in front at chest height.
        let chest_y = feet_y + PLAYER_STEP_WALL_PROBE_HEIGHT;
        let chest_origin = Vec3::new(player_position.x, chest_y, player_position.z);
        if step_up_debug_enabled() {
            info!(
                "[StepUp] wall-probe origin=({:.2},{:.2},{:.2}) dir=({:.2},{:.2}) feet_y={:.2}",
                chest_origin.x,
                chest_origin.y,
                chest_origin.z,
                direction.as_vec3().x,
                direction.as_vec3().z,
                feet_y
            );
        }
        let Some(wall_hit) = ray_debug::cast_ray_predicate(
            &players.p1(),
            chest_origin,
            direction,
            PLAYER_STEP_WALL_PROBE_DISTANCE,
            true,
            &filter,
            &|_| true, // any collider: wall or step side
        ) else {
            if step_up_debug_enabled() {
                info!(
                    "[StepUp] wall-probe: no obstacle ahead within range={:.2}",
                    PLAYER_STEP_WALL_PROBE_DISTANCE
                );
            }
            *step_up_fail_cooldown = PLAYER_STEP_UP_FAIL_COOLDOWN_SEC;
            continue;
        };

        if step_up_debug_enabled() {
            info!(
                "[StepUp] wall-probe hit: distance={:.4} wall_point=({:.2},{:.2},{:.2})",
                wall_hit.distance,
                chest_origin.x + direction.as_vec3().x * wall_hit.distance,
                chest_origin.y,
                chest_origin.z + direction.as_vec3().z * wall_hit.distance,
            );
        }

        // 2. From the hit point, raycast upward to find a walkable step top.
        let wall_point = chest_origin + direction.as_vec3() * wall_hit.distance;
        let ceiling_origin = wall_point + Vec3::Y * 0.05;
        let Some(ceiling_hit) = ray_debug::cast_ray_predicate(
            &players.p1(),
            ceiling_origin,
            Dir3::Y,
            PLAYER_STEP_UP_MAX_HEIGHT + 0.5,
            true,
            &filter,
            &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
        ) else {
            if step_up_debug_enabled() {
                info!(
                    "[StepUp] ceiling-probe: no walkable surface above wall hit within range={:.2}",
                    PLAYER_STEP_UP_MAX_HEIGHT + 0.5
                );
            }
            *step_up_fail_cooldown = PLAYER_STEP_UP_FAIL_COOLDOWN_SEC;
            continue;
        };

        if step_up_debug_enabled() {
            info!(
                "[StepUp] ceiling-probe hit: distance={:.4} surface_y={:.2}",
                ceiling_hit.distance,
                ceiling_origin.y + ceiling_hit.distance
            );
        }

        // 3. Validate the step rise and accept/reject.
        let surface_y = ceiling_origin.y + ceiling_hit.distance;
        let rise = surface_y - feet_y;
        if step_up_debug_enabled() {
            info!(
                "[StepUp] surface_y={:.2} feet_y={:.2} rise={:.3} range=[{:.2},{:.2}]",
                surface_y, feet_y, rise, PLAYER_STEP_UP_MIN_HEIGHT, PLAYER_STEP_UP_MAX_HEIGHT
            );
        }
        if let Some(target_y) = step_up_target_y(feet_y, surface_y, half_height) {
            if step_up_debug_enabled() {
                info!(
                    "[StepUp] ACCEPT step_up target_y={:.2} current_y={:.2}",
                    target_y, player_position.y
                );
            }
            step_ups.push((entity, target_y));
            *step_up_fail_cooldown = 0.0;
        } else {
            if step_up_debug_enabled() {
                info!("[StepUp] reject: rise={:.3} out of range", rise);
            }
            *step_up_fail_cooldown = PLAYER_STEP_UP_FAIL_COOLDOWN_SEC;
        }
    }

    for (entity, target_y) in step_ups {
        if let Ok((_, mut position, mut transform, mut velocity, _)) = players.p0().get_mut(entity)
        {
            let delta_y = (target_y - position.0.y).max(0.0);
            if delta_y <= STEP_CLIMB_HEIGHT_TOLERANCE {
                position.0.y = target_y;
                transform.translation.y = target_y;
                velocity.y = 0.0;
            } else {
                let climb_vel = delta_y / STEP_CLIMB_TIME_CONSTANT;
                let max_vel = STEP_CLIMB_HEIGHT_TOLERANCE / STEP_CLIMB_TIME_CONSTANT * 2.0;
                velocity.y = climb_vel.clamp(-max_vel, max_vel);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_up_system_initializes_without_spatial_query_component_conflicts() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            PhysicsPlugins::default(),
        ))
        .init_asset::<Mesh>()
        .init_resource::<PauseMenuState>()
        .add_systems(Update, step_up_small_obstacles);
        app.world_mut().spawn((
            Player,
            Position::default(),
            Transform::default(),
            LinearVelocity::ZERO,
        ));

        app.update();
    }

    #[test]
    fn step_up_accepts_only_small_positive_walkable_rises() {
        assert_eq!(step_up_target_y(0.0, 0.0, 0.5), None);
        assert_eq!(step_up_target_y(0.0, -0.02, 0.5), None);
        assert_eq!(step_up_target_y(0.0, 0.1, 0.5), Some(0.6));
        assert_eq!(
            step_up_target_y(0.0, PLAYER_STEP_UP_MAX_HEIGHT + 0.01, 0.5),
            None
        );
    }

    #[test]
    fn step_up_boundary_rises_are_handled_strictly() {
        // Exactly at min height -> accepted
        assert_eq!(
            step_up_target_y(0.0, PLAYER_STEP_UP_MIN_HEIGHT, 0.5),
            Some(0.5 + PLAYER_STEP_UP_MIN_HEIGHT)
        );
        // Exactly at max height -> accepted
        assert_eq!(
            step_up_target_y(0.0, PLAYER_STEP_UP_MAX_HEIGHT, 0.5),
            Some(0.5 + PLAYER_STEP_UP_MAX_HEIGHT)
        );
        // Just below min -> rejected
        assert_eq!(step_up_target_y(0.0, 0.005, 0.5), None);
        // Just above max -> rejected
        assert_eq!(
            step_up_target_y(0.0, PLAYER_STEP_UP_MAX_HEIGHT + 0.001, 0.5),
            None
        );
        // Negative rise -> rejected
        assert_eq!(step_up_target_y(0.0, -0.1, 0.5), None);
        // Zero rise -> rejected
        assert_eq!(step_up_target_y(0.0, 0.0, 0.5), None);
    }

    #[test]
    fn step_up_probe_math_examples() {
        let feet_y = -8.805;
        let half_height = 0.546;

        // Step rise of 2.0m: surface at -6.805, probe at feet + max_height
        let probe_origin_y = feet_y + PLAYER_STEP_UP_MAX_HEIGHT; // -6.305
        let surface_y = -6.805;
        let hit_distance = probe_origin_y - surface_y; // 0.5
        let computed_surface = probe_origin_y - hit_distance;
        assert!((computed_surface - surface_y).abs() < 0.0001);

        let rise = computed_surface - feet_y; // 2.0
        assert!((rise - 2.0).abs() < 0.0001);
        assert!(step_up_target_y(feet_y, computed_surface, half_height).is_some());

        // Step rise of 2.5m (max): should still be accepted
        let surface_y_max = feet_y + PLAYER_STEP_UP_MAX_HEIGHT; // -6.305
        let hit_distance_max = probe_origin_y - surface_y_max; // 0.0
        // hit_distance ~ 0.0 is now allowed (min hit distance = 0.001)
        assert!(
            hit_distance_max < PLAYER_STEP_PROBE_MIN_HIT_DISTANCE
                || hit_distance_max.abs() < f32::EPSILON
        );
        let computed_surface_max = probe_origin_y - hit_distance_max;
        assert!(step_up_target_y(feet_y, computed_surface_max, half_height).is_some());

        // Step rise of 2.6m (above max): rejected
        let surface_y_over = feet_y + PLAYER_STEP_UP_MAX_HEIGHT + 0.1;
        assert!(step_up_target_y(feet_y, surface_y_over, half_height).is_none());
    }
}
