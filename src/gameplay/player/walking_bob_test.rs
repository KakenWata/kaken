use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;

use super::super::Player;
use super::super::ik::{FootBone, IkState, PlayerVisualRoot};
use super::super::ray_debug;
use super::super::{MIN_GROUND_NORMAL_Y, PLAYER_GROUND_PROBE_DISTANCE, PLAYER_GROUND_PROBE_START};
use std::collections::HashSet;

const WALK_BOB_TEST_WARMUP_SECONDS: f32 = 3.0;
const WALK_BOB_TEST_DURATION_SECONDS: f32 = 4.0;
const WALK_BOB_TEST_SPEED: f32 = 1.5;
const WALK_BOB_TEST_MIN_DISTANCE: f32 = 4.0;
const WALK_BOB_TEST_MIN_FLOOR_NORMAL_Y: f32 = 0.995;
const WALK_BOB_TEST_MAX_GROUND_CLEARANCE_RANGE: f32 = 0.01;
const WALK_BOB_TEST_MAX_VERTICAL_SPEED: f32 = 0.15;
const WALK_BOB_TEST_MAX_FOOT_PENETRATION: f32 = 0.01;
const WALK_BOB_TEST_MIN_GROUNDED_RATIO: f32 = 0.99;
const WALK_BOB_TEST_MIN_SAMPLES: usize = 180;
const WALK_BOB_TEST_MIN_FOOT_SAMPLES: usize = 360;

#[derive(Clone, Copy)]
enum WalkDirection {
    Forward,
    Backward,
    Left,
    Right,
}

impl WalkDirection {
    fn from_environment() -> Self {
        match std::env::var("KAKEN_WALK_BOB_DIRECTION").as_deref() {
            Ok("backward") => Self::Backward,
            Ok("left") => Self::Left,
            Ok("right") => Self::Right,
            Ok("forward") | Err(std::env::VarError::NotPresent) => Self::Forward,
            Ok(value) => {
                warn!(
                    "[WalkBobTest] unknown direction={value:?}; expected forward/backward/left/right, defaulting to forward"
                );
                Self::Forward
            }
            Err(error) => {
                warn!("[WalkBobTest] failed to read direction: {error}");
                Self::Forward
            }
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Forward => "forward",
            Self::Backward => "backward",
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    fn input(self) -> (bool, bool, bool, bool) {
        match self {
            Self::Forward => (true, false, false, false),
            Self::Backward => (false, true, false, false),
            Self::Left => (false, false, true, false),
            Self::Right => (false, false, false, true),
        }
    }
}

#[derive(Resource)]
pub(in crate::gameplay) struct WalkingBobTest {
    enabled: bool,
    direction: WalkDirection,
    elapsed: f32,
    last_progress_second: u32,
    started: bool,
    samples: Vec<WalkingSample>,
    start_position: Option<Vec2>,
    grounded_samples: usize,
    max_foot_penetration: f32,
    min_foot_clearance: f32,
    foot_samples: usize,
    max_vertical_speed: f32,
    max_sampled_vertical_speed: f32,
    min_floor_normal_y: f32,
    ground_stabilizer_probes: usize,
    ground_stabilizer_misses: usize,
    ground_stabilizer_corrections: usize,
    max_ground_stabilizer_gap: f32,
}

#[derive(Clone, Copy)]
struct WalkingSample {
    elapsed: f32,
    player_y: f32,
    floor_y: f32,
    floor_entity: Entity,
    player_xz: Vec2,
    ground_clearance: f32,
}

impl Default for WalkingBobTest {
    fn default() -> Self {
        Self {
            enabled: std::env::var("KAKEN_WALK_BOB_TEST").is_ok_and(|value| value == "1"),
            direction: WalkDirection::from_environment(),
            elapsed: 0.0,
            last_progress_second: 0,
            started: false,
            samples: Vec::new(),
            start_position: None,
            grounded_samples: 0,
            max_foot_penetration: 0.0,
            min_foot_clearance: f32::INFINITY,
            foot_samples: 0,
            max_vertical_speed: 0.0,
            max_sampled_vertical_speed: 0.0,
            min_floor_normal_y: 1.0,
            ground_stabilizer_probes: 0,
            ground_stabilizer_misses: 0,
            ground_stabilizer_corrections: 0,
            max_ground_stabilizer_gap: 0.0,
        }
    }
}

impl WalkingBobTest {
    pub(in crate::gameplay) fn should_walk(&self) -> bool {
        self.enabled
            && self.started
            && self.elapsed >= WALK_BOB_TEST_WARMUP_SECONDS
            && self.elapsed < WALK_BOB_TEST_WARMUP_SECONDS + WALK_BOB_TEST_DURATION_SECONDS
    }

    pub(in crate::gameplay) fn movement_speed(&self) -> Option<f32> {
        self.should_walk().then_some(WALK_BOB_TEST_SPEED)
    }

    pub(in crate::gameplay) fn movement_input(&self) -> Option<(bool, bool, bool, bool)> {
        self.should_walk().then_some(self.direction.input())
    }

    pub(in crate::gameplay) fn record_ground_stabilizer_probe(
        &mut self,
        ground_gap: Option<f32>,
        stabilized: bool,
    ) {
        if !self.should_walk() {
            return;
        }
        if let Some(ground_gap) = ground_gap {
            self.ground_stabilizer_probes += 1;
            self.max_ground_stabilizer_gap = self.max_ground_stabilizer_gap.max(ground_gap);
            self.ground_stabilizer_corrections += usize::from(stabilized);
        } else {
            self.ground_stabilizer_misses += 1;
        }
    }
}

pub(in crate::gameplay) fn start_walking_bob_test(
    test: Res<WalkingBobTest>,
    mut next_state: ResMut<NextState<crate::AppState>>,
) {
    if test.enabled {
        info!(
            "[WalkBobTest] auto-starting gameplay; walking {} at {WALK_BOB_TEST_SPEED:.1}m/s for {WALK_BOB_TEST_DURATION_SECONDS:.1}s",
            test.direction.name()
        );
        next_state.set(crate::AppState::Loading);
    }
}

pub(in crate::gameplay) fn measure_walking_bob(
    time: Res<Time>,
    mut test: ResMut<WalkingBobTest>,
    players: Query<
        (
            Entity,
            &Position,
            &Transform,
            &LinearVelocity,
            &IkState,
            Option<&super::super::scene::PlayerColliderInitialized>,
        ),
        With<Player>,
    >,
    visual_roots: Query<(&Transform, &ChildOf), With<PlayerVisualRoot>>,
    foot_bones: Query<&FootBone>,
    names: Query<&Name>,
    transform_helper: TransformHelper,
    spatial_query: SpatialQuery,
) {
    if !test.enabled {
        return;
    }

    let Some((player_entity, player_position, player_transform, velocity, ik_state, collider_info)) =
        players.iter().next()
    else {
        return;
    };
    let Some((_visual_transform, _)) = visual_roots
        .iter()
        .find(|(_, child_of)| child_of.parent() == player_entity)
    else {
        return;
    };

    if !test.started {
        test.started = true;
        test.start_position = Some(player_position.0.xz());
        info!("[WalkBobTest] player and visual root ready; warming up");
    }
    test.elapsed += time.delta_secs();
    let elapsed_second = test.elapsed.floor() as u32;
    if elapsed_second > test.last_progress_second {
        test.last_progress_second = elapsed_second;
        info!(
            "[WalkBobTest] elapsed={:.1}s, samples={}",
            test.elapsed,
            test.samples.len()
        );
    }
    if test.elapsed >= WALK_BOB_TEST_WARMUP_SECONDS
        && test.elapsed < WALK_BOB_TEST_WARMUP_SECONDS + WALK_BOB_TEST_DURATION_SECONDS
    {
        let half_height = collider_info
            .map(|info| info.half_height)
            .unwrap_or(super::super::PLAYER_COLLIDER_HALF_HEIGHT);
        let ray_origin = player_position.0 - Vec3::Y * (half_height - PLAYER_GROUND_PROBE_START);
        let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
        if let Some(hit) = ray_debug::cast_ray_predicate(
            &spatial_query,
            ray_origin,
            Dir3::NEG_Y,
            PLAYER_GROUND_PROBE_DISTANCE,
            true,
            &filter,
            &|collider| {
                names
                    .get(collider)
                    .is_ok_and(super::ground_stick::is_player_walkable_surface)
            },
        )
        .filter(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)
        {
            let ground_y = ray_origin.y - hit.distance;
            let elapsed = test.elapsed - WALK_BOB_TEST_WARMUP_SECONDS;
            let sample = WalkingSample {
                elapsed,
                player_y: player_position.0.y,
                floor_y: ground_y,
                floor_entity: hit.entity,
                player_xz: player_position.0.xz(),
                ground_clearance: player_position.0.y - ground_y - half_height,
            };
            if let Some(previous) = test.samples.last().copied() {
                let delta_time = elapsed - previous.elapsed;
                if delta_time > 0.0 {
                    test.max_sampled_vertical_speed = test
                        .max_sampled_vertical_speed
                        .max((sample.player_y - previous.player_y).abs() / delta_time);
                }
                if (sample.ground_clearance - previous.ground_clearance).abs() > 0.005 {
                    info!(
                        "[WalkBobTest] clearance-step elapsed={elapsed:.3}s xz=({:.2},{:.2}) previous_gap={:.4}m gap={:.4}m floor_y={ground_y:.4} normal_y={:.4} velocity_y={:.4}m/s",
                        sample.player_xz.x,
                        sample.player_xz.y,
                        previous.ground_clearance,
                        sample.ground_clearance,
                        hit.normal.y,
                        velocity.y,
                    );
                }
            }
            test.samples.push(sample);
            test.grounded_samples += usize::from(ik_state.grounded);
            test.max_vertical_speed = test.max_vertical_speed.max(velocity.y.abs());
            test.min_floor_normal_y = test.min_floor_normal_y.min(hit.normal.y);
            if test.samples.len() % 30 == 0 {
                info!(
                    "[WalkBobTest] sample={} xz=({:.2},{:.2}) position_y={:.4} transform_y={:.4} floor_y={:.4} gap={:.4} velocity_y={:.4}",
                    test.samples.len(),
                    sample.player_xz.x,
                    sample.player_xz.y,
                    player_position.0.y,
                    player_transform.translation.y,
                    ground_y,
                    sample.ground_clearance,
                    velocity.y,
                );
            }
            for foot in foot_bones
                .iter()
                .filter(|foot| foot.player == player_entity)
            {
                let Ok(toe_transform) = transform_helper.compute_global_transform(foot.toe) else {
                    continue;
                };
                let toe_position = toe_transform.translation();
                let foot_ray_origin = toe_position + Vec3::Y * 0.25;
                if let Some(foot_hit) = ray_debug::cast_ray_predicate(
                    &spatial_query,
                    foot_ray_origin,
                    Dir3::NEG_Y,
                    2.5,
                    true,
                    &filter,
                    &|collider| {
                        names
                            .get(collider)
                            .is_ok_and(super::ground_stick::is_player_walkable_surface)
                    },
                )
                .filter(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)
                {
                    let foot_ground_y = foot_ray_origin.y - foot_hit.distance;
                    let foot_clearance = toe_position.y - foot_ground_y;
                    test.min_foot_clearance = test.min_foot_clearance.min(foot_clearance);
                    test.foot_samples += 1;
                    test.max_foot_penetration = test.max_foot_penetration.max(-foot_clearance);
                }
            }
        }
    }

    if test.elapsed < WALK_BOB_TEST_WARMUP_SECONDS + WALK_BOB_TEST_DURATION_SECONDS {
        return;
    }

    test.enabled = false;
    let horizontal_distance = test
        .start_position
        .map_or(0.0, |start| start.distance(player_position.0.xz()));
    let grounded_ratio = if test.samples.is_empty() {
        0.0
    } else {
        test.grounded_samples as f32 / test.samples.len() as f32
    };
    let player_vertical_range = player_vertical_range(&test.samples).unwrap_or(f32::INFINITY);
    let floor_variation = floor_variation(&test.samples).unwrap_or(f32::INFINITY);
    let ground_relative_range = ground_relative_vertical_range(&test.samples).unwrap_or_default();
    let distinct_floor_colliders = test
        .samples
        .iter()
        .map(|sample| sample.floor_entity)
        .collect::<HashSet<_>>()
        .len();
    let (min_floor, max_floor) = floor_extremes(&test.samples);
    let enough_motion = horizontal_distance >= WALK_BOB_TEST_MIN_DISTANCE;
    let stayed_grounded = grounded_ratio >= WALK_BOB_TEST_MIN_GROUNDED_RATIO;
    let floor_is_smooth = test.min_floor_normal_y >= WALK_BOB_TEST_MIN_FLOOR_NORMAL_Y;
    let player_vertical_motion_is_below_limit = player_vertical_range_is_explained_by_floor(
        &test.samples,
        WALK_BOB_TEST_MAX_GROUND_CLEARANCE_RANGE,
    ) && test.max_vertical_speed
        <= WALK_BOB_TEST_MAX_VERTICAL_SPEED
        && test.max_sampled_vertical_speed <= WALK_BOB_TEST_MAX_VERTICAL_SPEED;
    let ground_clearance_is_stable =
        ground_relative_range <= WALK_BOB_TEST_MAX_GROUND_CLEARANCE_RANGE;
    let feet_stay_above_ground = test.max_foot_penetration <= WALK_BOB_TEST_MAX_FOOT_PENETRATION;
    let enough_samples = test.samples.len() >= WALK_BOB_TEST_MIN_SAMPLES
        && test.foot_samples >= WALK_BOB_TEST_MIN_FOOT_SAMPLES;
    let passed = enough_motion
        && stayed_grounded
        && floor_is_smooth
        && player_vertical_motion_is_below_limit
        && ground_clearance_is_stable
        && feet_stay_above_ground
        && enough_samples;

    let report = format!(
        "result={}, samples={}, horizontal_distance={horizontal_distance:.3}m, grounded={:.1}%, floor_variation={floor_variation:.3}m, min_floor_normal_y={:.4} (min={WALK_BOB_TEST_MIN_FLOOR_NORMAL_Y:.3}), floor_colliders={distinct_floor_colliders}, floor_low=({:.3}m @ {:.2},{:.2}), floor_high=({:.3}m @ {:.2},{:.2}), player_y_range={player_vertical_range:.3}m (must be explained by floor variation + {WALK_BOB_TEST_MAX_GROUND_CLEARANCE_RANGE:.3}m), ground_clearance_range={ground_relative_range:.3}m (max={WALK_BOB_TEST_MAX_GROUND_CLEARANCE_RANGE:.3}m), max_velocity_y={:.3}m/s, max_sampled_vertical_speed={:.3}m/s (max={WALK_BOB_TEST_MAX_VERTICAL_SPEED:.2}m/s), ground_stabilizer_probes={}, misses={}, corrections={}, max_gap={:.3}m, foot_samples={}, min_foot_clearance={:.3}m, max_foot_penetration={:.3}m (max={WALK_BOB_TEST_MAX_FOOT_PENETRATION:.2}m)",
        if passed { "PASS" } else { "FAIL" },
        test.samples.len(),
        grounded_ratio * 100.0,
        test.min_floor_normal_y,
        min_floor.floor_y,
        min_floor.player_xz.x,
        min_floor.player_xz.y,
        max_floor.floor_y,
        max_floor.player_xz.x,
        max_floor.player_xz.y,
        test.max_vertical_speed,
        test.max_sampled_vertical_speed,
        test.ground_stabilizer_probes,
        test.ground_stabilizer_misses,
        test.ground_stabilizer_corrections,
        test.max_ground_stabilizer_gap,
        test.foot_samples,
        test.min_foot_clearance,
        test.max_foot_penetration,
    );
    if passed {
        info!("[WalkBobTest] {report}");
    } else {
        error!("[WalkBobTest] {report}");
    }
}

fn floor_extremes(samples: &[WalkingSample]) -> (WalkingSample, WalkingSample) {
    let lowest = samples
        .iter()
        .min_by(|left, right| left.floor_y.total_cmp(&right.floor_y))
        .copied()
        .unwrap_or(WalkingSample {
            elapsed: 0.0,
            player_y: 0.0,
            floor_y: f32::INFINITY,
            floor_entity: Entity::PLACEHOLDER,
            player_xz: Vec2::ZERO,
            ground_clearance: 0.0,
        });
    let highest = samples
        .iter()
        .max_by(|left, right| left.floor_y.total_cmp(&right.floor_y))
        .copied()
        .unwrap_or(WalkingSample {
            floor_y: f32::NEG_INFINITY,
            ..lowest
        });
    (lowest, highest)
}

fn player_vertical_range(samples: &[WalkingSample]) -> Option<f32> {
    let min = samples
        .iter()
        .map(|sample| sample.player_y)
        .reduce(f32::min)?;
    let max = samples
        .iter()
        .map(|sample| sample.player_y)
        .reduce(f32::max)?;
    Some(max - min)
}

fn floor_variation(samples: &[WalkingSample]) -> Option<f32> {
    let min = samples
        .iter()
        .map(|sample| sample.floor_y)
        .reduce(f32::min)?;
    let max = samples
        .iter()
        .map(|sample| sample.floor_y)
        .reduce(f32::max)?;
    Some(max - min)
}

fn player_vertical_range_is_explained_by_floor(
    samples: &[WalkingSample],
    clearance_tolerance: f32,
) -> bool {
    let Some(player_range) = player_vertical_range(samples) else {
        return false;
    };
    let Some(floor_range) = floor_variation(samples) else {
        return false;
    };
    player_range <= floor_range + clearance_tolerance
}

fn ground_relative_vertical_range(samples: &[WalkingSample]) -> Option<f32> {
    let min = samples
        .iter()
        .map(|sample| sample.ground_clearance)
        .reduce(f32::min)?;
    let max = samples
        .iter()
        .map(|sample| sample.ground_clearance)
        .reduce(f32::max)?;
    Some(max - min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_change_is_not_mistaken_for_player_bobbing() {
        let samples = (0..100)
            .map(|index| {
                let ground_y = index as f32 * 0.01;
                WalkingSample {
                    elapsed: index as f32 / 10.0,
                    player_y: ground_y + 1.546,
                    floor_y: ground_y,
                    floor_entity: Entity::PLACEHOLDER,
                    player_xz: Vec2::ZERO,
                    ground_clearance: 0.0,
                }
            })
            .collect::<Vec<_>>();

        assert!(floor_variation(&samples).unwrap() > 0.9);
        assert!((player_vertical_range(&samples).unwrap() - 0.99).abs() < 0.0001);
        assert!(player_vertical_range_is_explained_by_floor(&samples, 0.01));
        assert_eq!(ground_relative_vertical_range(&samples), Some(0.0));
    }

    #[test]
    fn ground_clearance_measurement_detects_repeating_vertical_motion() {
        let samples = (0..120)
            .map(|index| WalkingSample {
                elapsed: index as f32 / 20.0,
                player_y: 1.546 + (index as f32 * 0.15).sin() * 0.06,
                floor_y: 0.0,
                floor_entity: Entity::PLACEHOLDER,
                player_xz: Vec2::ZERO,
                ground_clearance: (index as f32 * 0.15).sin() * 0.06,
            })
            .collect::<Vec<_>>();

        assert!(ground_relative_vertical_range(&samples).unwrap() > 0.1);
        assert!(!player_vertical_range_is_explained_by_floor(&samples, 0.01));
    }
}
