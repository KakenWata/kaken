use super::super::*;

use crate::gameplay::PauseMenuState;
use crate::gameplay::map::is_floor;
use crate::gameplay::constants::{
    PLAYER_COLLIDER_HALF_HEIGHT, PLAYER_GROUND_PROBE_DISTANCE, MIN_GROUND_NORMAL_Y,
    PLAYER_GROUND_PROBE_START,
};

use super::walking_bob_test::WalkingBobTest;

// Ground-stick tuning constants.
const PLAYER_GROUND_STICK_RAY_START: f32 = 0.1;
const PLAYER_GROUND_STICK_MAX_GAP: f32 = 0.3;
const PLAYER_GROUND_STICK_MAX_PENETRATION: f32 = 0.02;
pub(crate) const PLAYER_GROUND_STICK_MAX_VERTICAL_SPEED: f32 = 1.5;
const PLAYER_GROUND_STICK_MIN_NORMAL_Y: f32 = 0.995;
const PLAYER_GROUND_STICK_TARGET_CLEARANCE: f32 = 0.0;
const PLAYER_GROUND_HEIGHT_CORRECTION_DEADZONE: f32 = 0.01;
const PLAYER_GROUND_STABILIZE_FAIL_COOLDOWN_SEC: f32 = 0.3;
const PLAYER_FALL_RECOVERY_DISTANCE: f32 = 6.0;
const PLAYER_CHECKPOINT_MAX_DROP: f32 = 2.0;

#[derive(Component)]
pub(crate) struct PlayerRecoveryCheckpoint {
    pub(crate) position: Vec3,
}

pub(crate) fn is_player_walkable_surface(name: &Name) -> bool {
    let n = name.as_str();
    // Explicitly non-walkable (should never be stepped onto).
    if n == "goal" || n.contains("grass_card") || n == "elevator_wall" || n.contains("elevator") {
        return false;
    }
    // Map floors and elevator transport are walkable.
    if is_floor(name) || n == "ElevatorTransport" {
        return true;
    }
    // Everything else is treated as walkable for step-up purposes:
    // pillars, blocks, dirt, stone, and unknown geometry. The physics
    // engine will reject non-walkable surfaces at collision time.
    true
}

pub(crate) fn player_ground_ray_origin_with_height(position: Vec3, half_height: f32) -> Vec3 {
    position - Vec3::Y * (half_height - PLAYER_GROUND_PROBE_START)
}

fn should_snap_player_height(current_y: f32, target_y: f32) -> bool {
    (target_y - current_y).abs() >= PLAYER_GROUND_HEIGHT_CORRECTION_DEADZONE
}

fn should_stabilize_grounded_vertical_velocity(
    vertical_velocity: f32,
    ground_gap: f32,
    ground_normal_y: f32,
) -> bool {
    vertical_velocity.abs() <= PLAYER_GROUND_STICK_MAX_VERTICAL_SPEED
        && (-PLAYER_GROUND_STICK_MAX_PENETRATION..=PLAYER_GROUND_STICK_MAX_GAP)
            .contains(&ground_gap)
        && ground_normal_y >= PLAYER_GROUND_STICK_MIN_NORMAL_Y
}

pub(crate) fn step_up_debug_enabled() -> bool {
    std::env::var("KAKEN_DEBUG_STEP_UP").is_ok_and(|v| v == "1")
}

pub(in crate::gameplay) fn stabilize_grounded_vertical_motion(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut walking_test: Option<ResMut<WalkingBobTest>>,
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
    // Cooldown when we cannot find a valid floor (e.g. pushed into a wall).
    // Prevents per-frame position-snap fights with the physics engine.
    mut stabilize_fail_cooldown: Local<f32>,
) {
    if pause_menu.open {
        return;
    }

    let delta_secs = time.delta_secs();

    // Back off from stabilizing when we cannot find valid floor (e.g. pushed
    // into a wall). Prevents per-frame position-snap fights with the physics
    // engine that degrade FPS.
    if *stabilize_fail_cooldown > 0.0 {
        *stabilize_fail_cooldown = (*stabilize_fail_cooldown - delta_secs).max(0.0);
        if step_up_debug_enabled() {
            info!(
                "[Stabilize] cooldown active, remaining={:.3}s",
                *stabilize_fail_cooldown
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
                velocity.y,
                collider_info.map(|info| info.half_height),
            )
        })
        .collect::<Vec<_>>();
    let mut corrections = Vec::new();

    for (entity, player_position, vertical_velocity, collider_half_height) in player_states {
        let half_height = collider_half_height.unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let ray_origin = player_position - Vec3::Y * (half_height - PLAYER_GROUND_STICK_RAY_START);
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        let Some(hit) = ray_debug::cast_ray_predicate(
            &players.p1(),
            ray_origin,
            Dir3::NEG_Y,
            PLAYER_GROUND_STICK_RAY_START + PLAYER_GROUND_STICK_MAX_GAP,
            true,
            &filter,
            &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
        ) else {
            // No walkable floor found (e.g. pushed into a wall). Back off so we
            // don't position-snap every fixed frame and fight the physics engine.
            if step_up_debug_enabled() {
                info!(
                    "[Stabilize] no walkable floor found at ray_origin=({:.2},{:.2},{:.2})",
                    ray_origin.x, ray_origin.y, ray_origin.z
                );
            }
            *stabilize_fail_cooldown = PLAYER_GROUND_STABILIZE_FAIL_COOLDOWN_SEC;
            if let Some(test) = walking_test.as_deref_mut() {
                test.record_ground_stabilizer_probe(None, false);
            }
            continue;
        };
        let ground_gap = hit.distance - PLAYER_GROUND_STICK_RAY_START;
        let should_stabilize = should_stabilize_grounded_vertical_velocity(
            vertical_velocity,
            ground_gap,
            hit.normal.y,
        );
        if step_up_debug_enabled() {
            info!(
                "[Stabilize] floor found: ground_gap={:.3} normal.y={:.2} vertical_vel={:.2} should_stabilize={}",
                ground_gap, hit.normal.y, vertical_velocity, should_stabilize
            );
        }
        if let Some(test) = walking_test.as_deref_mut() {
            test.record_ground_stabilizer_probe(Some(ground_gap), should_stabilize);
        }
        if should_stabilize {
            let floor_y = ray_origin.y - hit.distance;
            let target_y = floor_y + half_height + PLAYER_GROUND_STICK_TARGET_CLEARANCE;
            if step_up_debug_enabled() {
                info!(
                    "[Stabilize] snap: current_y={:.2} target_y={:.2} floor_y={:.2} half_height={:.2}",
                    player_position.y, target_y, floor_y, half_height
                );
            }
            let stable_y = if should_snap_player_height(player_position.y, target_y) {
                target_y
            } else {
                player_position.y
            };
            corrections.push((entity, stable_y));
        }
    }

    for (entity, target_y) in corrections {
        if let Ok((_, mut position, mut transform, mut velocity, _)) = players.p0().get_mut(entity)
        {
            position.0.y = target_y;
            transform.translation.y = target_y;
            velocity.y = 0.0;
        }
    }
}

pub(in crate::gameplay) fn recover_players_from_falls(
    pause_menu: Res<PauseMenuState>,
    mut players: ParamSet<(
        Query<
            (
                Entity,
                &mut Position,
                &mut Transform,
                &mut LinearVelocity,
                &mut PlayerRecoveryCheckpoint,
                Option<&crate::gameplay::scene::PlayerColliderInitialized>,
            ),
            With<Player>,
        >,
        SpatialQuery,
    )>,
    names: Query<&Name>,
) {
    if pause_menu.open {
        return;
    }

    let player_states = players
        .p0()
        .iter()
        .map(|(entity, position, _, _, checkpoint, collider_info)| {
            (
                entity,
                position.0,
                checkpoint.position,
                collider_info.map(|info| info.half_height),
            )
        })
        .collect::<Vec<_>>();
    let mut recoveries = Vec::new();
    let mut checkpoint_updates = Vec::new();

    for (entity, current_position, checkpoint, collider_half_height) in player_states {
        if should_recover_player_from_fall(current_position, checkpoint) {
            recoveries.push((entity, checkpoint));
            continue;
        }

        let half_height = collider_half_height.unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let ray_origin = player_ground_ray_origin_with_height(current_position, half_height);
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        let grounded = ray_debug::cast_ray_predicate(
            &players.p1(),
            ray_origin,
            Dir3::NEG_Y,
            PLAYER_GROUND_PROBE_DISTANCE,
            true,
            &filter,
            &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
        )
        .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y);

        if grounded && current_position.y >= checkpoint.y - PLAYER_CHECKPOINT_MAX_DROP {
            checkpoint_updates.push((entity, current_position));
        }
    }

    for (entity, target) in recoveries {
        if let Ok((_, mut position, mut transform, mut velocity, _, _)) =
            players.p0().get_mut(entity)
        {
            position.0 = target;
            transform.translation = target;
            velocity.x = 0.0;
            velocity.y = 0.0;
            velocity.z = 0.0;
        }
    }

    for (entity, safe_position) in checkpoint_updates {
        if let Ok((_, _, _, _, mut checkpoint, _)) = players.p0().get_mut(entity) {
            checkpoint.position = safe_position;
        }
    }
}

fn should_recover_player_from_fall(current_position: Vec3, checkpoint: Vec3) -> bool {
    !current_position.is_finite()
        || current_position.y < checkpoint.y - PLAYER_FALL_RECOVERY_DISTANCE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grounded_velocity_stabilization_only_suppresses_small_contact_bounces() {
        assert!(should_stabilize_grounded_vertical_velocity(0.8, 0.02, 1.0));
        assert!(!should_stabilize_grounded_vertical_velocity(
            JUMP_SPEED, 0.02, 1.0
        ));
        assert!(!should_stabilize_grounded_vertical_velocity(0.8, 0.31, 1.0));
        assert!(!should_stabilize_grounded_vertical_velocity(0.8, 0.02, 0.9));
    }

    #[test]
    fn grounded_height_deadzone_ignores_dash_scale_surface_noise() {
        assert!(!should_snap_player_height(2.0, 2.005));
        assert!(!should_snap_player_height(2.0, 1.995));
        assert!(should_snap_player_height(2.0, 2.02));
        assert!(should_snap_player_height(2.0, 1.98));
    }

    #[test]
    fn elevator_and_dragon_island_surfaces_are_walkable_but_the_rim_is_not() {
        assert!(is_player_walkable_surface(&Name::new("ElevatorTransport")));
        assert!(is_player_walkable_surface(&Name::new("Landscape.011")));
        assert!(!is_player_walkable_surface(&Name::new("goal")));
        assert!(!is_player_walkable_surface(&Name::new("elevator")));
        assert!(!is_player_walkable_surface(&Name::new("elevator_wall")));
    }

    #[test]
    fn walkable_surface_names_for_steps_and_elevator() {
        // Map geometry floors
        assert!(is_player_walkable_surface(&Name::new("Landscape.011")));
        assert!(is_player_walkable_surface(&Name::new("ground_grass")));
        assert!(is_player_walkable_surface(&Name::new("geometry_520")));
        assert!(is_player_walkable_surface(&Name::new("geometry_521")));
        // Elevator transport
        assert!(is_player_walkable_surface(&Name::new("ElevatorTransport")));
        // Goal is NOT walkable for step-up
        assert!(!is_player_walkable_surface(&Name::new("goal")));
        // grass_card is NOT walkable
        assert!(!is_player_walkable_surface(&Name::new("grass_card.001")));
        // Elevator itself (shaft) is NOT walkable as a step
        assert!(!is_player_walkable_surface(&Name::new("elevator")));
        assert!(!is_player_walkable_surface(&Name::new("elevator_wall")));
        assert!(is_player_walkable_surface(&Name::new("small_pillar.001")));
        assert!(is_player_walkable_surface(&Name::new("rolling_column.001")));
        assert!(is_player_walkable_surface(&Name::new("random_prop.042")));
    }

    #[test]
    fn fall_recovery_waits_until_the_player_is_well_below_the_checkpoint() {
        let checkpoint = Vec3::new(4.0, 12.0, 7.0);

        assert!(!should_recover_player_from_fall(
            Vec3::new(4.0, 6.1, 7.0),
            checkpoint,
        ));
        assert!(should_recover_player_from_fall(
            Vec3::new(4.0, 5.9, 7.0),
            checkpoint,
        ));
        assert!(should_recover_player_from_fall(
            Vec3::new(f32::NAN, 0.0, 0.0),
            checkpoint,
        ));
    }

    #[test]
    fn falling_player_returns_to_last_safe_position() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            PhysicsPlugins::default(),
        ))
        .init_asset::<Mesh>()
        .init_resource::<PauseMenuState>()
        .add_systems(Update, recover_players_from_falls);
        let checkpoint = Vec3::new(10.0, 8.0, 4.0);
        let entity = app
            .world_mut()
            .spawn((
                Player,
                Position(Vec3::new(2.0, 1.0, 3.0)),
                Transform::from_xyz(2.0, 1.0, 3.0),
                LinearVelocity(Vec3::new(1.0, -2.0, 3.0)),
                PlayerRecoveryCheckpoint {
                    position: checkpoint,
                },
            ))
            .id();

        app.update();

        let world = app.world();
        assert_eq!(world.get::<Position>(entity).unwrap().0, checkpoint);
        assert_eq!(
            world.get::<Transform>(entity).unwrap().translation,
            checkpoint
        );
        assert_eq!(world.get::<LinearVelocity>(entity).unwrap().0, Vec3::ZERO);
    }
}
