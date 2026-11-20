use super::super::*;
use super::PlayerAnimationKind;
use bevy::animation::graph::{AnimationGraph, AnimationGraphHandle, AnimationNodeType};
use bevy::animation::transition::AnimationTransitions;
use bevy::animation::{AnimatedBy, AnimationClip, AnimationPlayer, AnimationTargetId};
use std::time::Duration;

#[derive(Resource)]
pub(in crate::gameplay) struct PlayerAnimationTest {
    pub enabled: bool,
    pub auto_cycle: bool,
    pub selected: PlayerAnimationKind,
    pub restart_generation: u64,
}

impl Default for PlayerAnimationTest {
    fn default() -> Self {
        let mode = std::env::var("KAKEN_ANIMATION_TEST").ok();
        Self {
            enabled: mode.is_some(),
            auto_cycle: mode.as_deref() == Some("all"),
            selected: PlayerAnimationKind::Idle,
            restart_generation: 0,
        }
    }
}

pub(in crate::gameplay) fn start_animation_test_app(
    test: Res<PlayerAnimationTest>,
    mut next_state: ResMut<NextState<crate::AppState>>,
) {
    if test.enabled {
        info!("[AnimationTest] auto-starting gameplay for animation diagnostics");
        next_state.set(crate::AppState::Loading);
    }
}

pub(in crate::gameplay) fn control_player_animation_test(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut test: ResMut<PlayerAnimationTest>,
    mut cycle_timer: Local<Timer>,
) {
    if keys.just_pressed(KeyCode::F6) {
        test.enabled = !test.enabled;
        if test.enabled {
            test.restart_generation = test.restart_generation.wrapping_add(1);
        }
        info!(
            "[AnimationTest] {}",
            if test.enabled { "enabled" } else { "disabled" }
        );
        if test.enabled {
            info!(
                "[AnimationTest] 1 idle, 2 walk, 3 sprint, 4 sprint-left, 5 diagonal jog, 6 side step, 7 jump, 8 roll, 9 guard, 0 cast"
            );
        }
    }

    if !test.enabled {
        return;
    }

    let selection = [
        (KeyCode::Digit1, PlayerAnimationKind::Idle),
        (KeyCode::Digit2, PlayerAnimationKind::Walk),
        (KeyCode::Digit3, PlayerAnimationKind::Sprint),
        (KeyCode::Digit4, PlayerAnimationKind::SprintLeft),
        (KeyCode::Digit5, PlayerAnimationKind::JogDiagonal),
        (KeyCode::Digit6, PlayerAnimationKind::SideStep),
        (KeyCode::Digit7, PlayerAnimationKind::Jump),
        (KeyCode::Digit8, PlayerAnimationKind::Roll),
        (KeyCode::Digit9, PlayerAnimationKind::Guard),
        (KeyCode::Digit0, PlayerAnimationKind::Cast),
    ];

    if test.auto_cycle {
        if cycle_timer.duration().is_zero() {
            *cycle_timer = Timer::from_seconds(1.75, TimerMode::Repeating);
            cycle_timer.tick(time.delta());
        } else {
            cycle_timer.tick(time.delta());
        }
        if cycle_timer.just_finished() {
            let current = selection
                .iter()
                .position(|(_, kind)| *kind == test.selected)
                .unwrap_or_default();
            test.selected = selection[(current + 1) % selection.len()].1;
            test.restart_generation = test.restart_generation.wrapping_add(1);
            info!("[AnimationTest] auto-selected {:?}", test.selected);
        }
        return;
    }

    for (key, kind) in selection {
        if keys.just_pressed(key) {
            test.selected = kind;
            test.restart_generation = test.restart_generation.wrapping_add(1);
            info!("[AnimationTest] selected {kind:?}; press the same number to replay");
        }
    }
}

pub(in crate::gameplay) fn report_player_animation_test(
    time: Res<Time>,
    test: Res<PlayerAnimationTest>,
    animations: Res<super::super::PlayerAnimations>,
    asset_server: Res<AssetServer>,
    graphs: Res<Assets<AnimationGraph>>,
    clips: Res<Assets<AnimationClip>>,
    mut report_timer: Local<Timer>,
    player_roots: Query<(Entity, &Children), With<crate::gameplay::Player>>,
    children_query: Query<&Children>,
    player_query: Query<(
        &AnimationPlayer,
        Option<&AnimationGraphHandle>,
        Option<&AnimationTransitions>,
    )>,
    target_query: Query<(&AnimationTargetId, Option<&AnimatedBy>)>,
) {
    if !test.enabled {
        return;
    }

    if report_timer.duration().is_zero() {
        *report_timer = Timer::new(Duration::from_millis(500), TimerMode::Repeating);
        report_timer.tick(Duration::from_millis(500));
    } else {
        report_timer.tick(time.delta());
    }
    if !report_timer.just_finished() {
        return;
    }

    let node = super::animation::animation_node(test.selected, &animations);
    let mut found_player = false;
    for (player_root, children) in &player_roots {
        let mut descendants = Vec::new();
        super::animation::collect_descendants(children, &children_query, &mut descendants);

        for entity in descendants {
            let Ok((player, graph_handle, transitions)) = player_query.get(entity) else {
                continue;
            };
            found_player = true;
            let target_ids = target_query
                .iter()
                .filter_map(|(id, animated_by)| {
                    animated_by
                        .is_some_and(|animated_by| animated_by.0 == entity)
                        .then_some(*id)
                })
                .collect::<Vec<_>>();

            let graph = graph_handle.and_then(|handle| graphs.get(&handle.0));
            let clip_handle = graph.and_then(|graph| {
                graph.get(node).and_then(|node| match &node.node_type {
                    AnimationNodeType::Clip(handle) => Some(handle),
                    AnimationNodeType::Blend | AnimationNodeType::Add => None,
                })
            });
            let clip = clip_handle.and_then(|handle| clips.get(handle));
            let clip_load_states =
                clip_handle.and_then(|handle| asset_server.get_load_states(handle.id()));
            let matching_targets = clip
                .map(|clip| {
                    clip.curves()
                        .keys()
                        .filter(|target| target_ids.contains(target))
                        .count()
                })
                .unwrap_or_default();

            info!(
                "[AnimationTest] player_root={player_root:?}, player={entity:?}, clip={:?}, active={}, graph_loaded={}, clip_loaded={}, clip_load_states={clip_load_states:?}, clip_targets={}, matching_targets={}, rig_targets={}, transitions={}",
                test.selected,
                player.is_playing_animation(node),
                graph.is_some(),
                clip.is_some(),
                clip.map(|clip| clip.curves().len()).unwrap_or_default(),
                matching_targets,
                target_ids.len(),
                transitions.is_some(),
            );
        }
    }
    if !found_player {
        warn!("[AnimationTest] no AnimationPlayer exists below the player scene");
    }
}
