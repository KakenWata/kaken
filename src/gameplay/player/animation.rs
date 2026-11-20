use super::super::*;
use bevy::animation::RepeatAnimation;
use std::collections::HashMap;
use std::time::Duration;

use crate::gameplay::combat::CombatState;
use crate::gameplay::PauseMenuState;
use crate::gameplay::scene::PlayerColliderInitialized;
use crate::gameplay::constants::{
    MIN_GROUND_NORMAL_Y, MOVE_SPEED, PLAYER_COLLIDER_HALF_HEIGHT, PLAYER_GROUND_PROBE_DISTANCE,
};

use super::animation_test::PlayerAnimationTest;
use super::ground_stick::player_ground_ray_origin_with_height;
use super::super::ground_probe::PlayerGroundProbe;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayerAnimationKind {
    Idle,
    Walk,
    Sprint,
    SprintLeft,
    JogDiagonal,
    SideStep,
    Jump,
    Roll,
    Guard,
    Cast,
}

pub(crate) fn select_player_animation(
    combat_state: CombatState,
    horizontal_speed: f32,
    grounded: bool,
) -> PlayerAnimationKind {
    match combat_state {
        CombatState::Dodging => {
            return PlayerAnimationKind::Roll;
        }
        CombatState::Guarding => {
            return PlayerAnimationKind::Guard;
        }
        CombatState::CastingSkillA | CombatState::CastingSkillB => {
            return PlayerAnimationKind::Cast;
        }
        CombatState::Idle | CombatState::Attacking => {}
    }

    if !grounded {
        PlayerAnimationKind::Jump
    } else if horizontal_speed < 0.5 {
        PlayerAnimationKind::Idle
    } else if horizontal_speed >= MOVE_SPEED * 1.25 {
        PlayerAnimationKind::Sprint
    } else {
        PlayerAnimationKind::Walk
    }
}

pub(crate) fn animation_node(
    kind: PlayerAnimationKind,
    animations: &PlayerAnimations,
) -> AnimationNodeIndex {
    match kind {
        PlayerAnimationKind::Idle => animations.idle_node,
        PlayerAnimationKind::Walk => animations.walk_node,
        PlayerAnimationKind::Sprint => animations.sprint_node,
        PlayerAnimationKind::SprintLeft => animations.sprint_left_node,
        PlayerAnimationKind::JogDiagonal => animations.jog_diagonal_node,
        PlayerAnimationKind::SideStep => animations.side_step_node,
        PlayerAnimationKind::Jump => animations.jump_node,
        PlayerAnimationKind::Roll => animations.roll_node,
        PlayerAnimationKind::Guard => animations.guard_node,
        PlayerAnimationKind::Cast => animations.cast_node,
    }
}

fn animation_repeats(kind: PlayerAnimationKind) -> bool {
    matches!(
        kind,
        PlayerAnimationKind::Idle
            | PlayerAnimationKind::Walk
            | PlayerAnimationKind::Sprint
            | PlayerAnimationKind::SprintLeft
            | PlayerAnimationKind::JogDiagonal
            | PlayerAnimationKind::SideStep
    )
}

fn animation_speed(kind: PlayerAnimationKind, combat_state: CombatState) -> f32 {
    const CAST_CLIP_DURATION: f32 = 4.77;

    if kind != PlayerAnimationKind::Cast {
        return 1.0;
    }

    let action_duration = match combat_state {
        CombatState::CastingSkillA => 1.5,
        CombatState::CastingSkillB => 2.0,
        _ => return 1.0,
    };

    CAST_CLIP_DURATION / action_duration
}

pub(in crate::gameplay) fn player_animation(
    mut commands: Commands,
    animations: Res<PlayerAnimations>,
    animation_test: Res<PlayerAnimationTest>,
    pause_menu: Res<PauseMenuState>,
    time: Res<Time>,
    spatial_query: SpatialQuery,
    ground_probe: Res<PlayerGroundProbe>,
    mut last_test_restart: Local<Option<u64>>,
    mut last_grounded_time: Local<HashMap<Entity, f32>>,
    mut player_query: Query<
        (
            Entity,
            &Children,
            &Transform,
            &LinearVelocity,
            &mut Character,
            Option<&PlayerColliderInitialized>,
        ),
        With<Player>,
    >,
    children_query: Query<&Children>,
    mut animation_players: Query<(
        Entity,
        &mut AnimationPlayer,
        Option<&mut AnimationTransitions>,
        Option<&AnimationGraphHandle>,
    )>,
) {
    if pause_menu.open {
        return;
    }

    let restart_test_animation =
        animation_test.enabled && *last_test_restart != Some(animation_test.restart_generation);

    for (player_entity, children, transform, velocity, mut character, collider_info) in
        &mut player_query
    {
        let mut descendants = Vec::new();

        collect_descendants(children, &children_query, &mut descendants);

        let planar_velocity = Vec3::new(velocity.x, 0.0, velocity.z);
        let half_height = collider_info
            .map(|info| info.half_height)
            .unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);

        let ground_hit = if SHARED_GROUND_PROBE {
            ground_probe
                .hit_for(player_entity)
                .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)
        } else {
            ray_debug::cast_ray(
                &spatial_query,
                player_ground_ray_origin_with_height(transform.translation, half_height),
                Dir3::NEG_Y,
                PLAYER_GROUND_PROBE_DISTANCE,
                true,
                &SpatialQueryFilter::from_excluded_entities([player_entity]),
            )
            .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)
        };

        let now = time.elapsed_secs();

        if ground_hit {
            last_grounded_time.insert(player_entity, now);
        }

        let grounded = ground_hit
            || last_grounded_time
                .get(&player_entity)
                .is_some_and(|last| now - *last <= 0.14);

        for entity in descendants {
            let Ok((animation_entity, mut player, transitions, graph)) =
                animation_players.get_mut(entity)
            else {
                continue;
            };

            if graph.is_none_or(|graph| graph.0 != animations.graph.0) {
                player.stop_all();

                commands
                    .entity(animation_entity)
                    .insert((animations.graph.clone(), AnimationTransitions::default()));

                continue;
            }

            if transitions.is_none() {
                commands
                    .entity(animation_entity)
                    .insert(AnimationTransitions::default());

                continue;
            }

            let Some(mut transitions) = transitions else {
                continue;
            };

            if character.combat_state == CombatState::Dodging
                && transitions.get_main_animation() == Some(animations.roll_node)
                && player
                    .animation(animations.roll_node)
                    .is_some_and(|animation| animation.is_finished())
            {
                character.combat_state = CombatState::Idle;
                character.dodge_direction = None;
            }

            let horizontal_speed = planar_velocity.length();

            let kind = if animation_test.enabled {
                animation_test.selected
            } else {
                select_player_animation(character.combat_state, horizontal_speed, grounded)
            };

            let node = animation_node(kind, &animations);

            if transitions.get_main_animation() == Some(node) && restart_test_animation {
                player.play(node).replay();
            } else if transitions.get_main_animation() != Some(node) {
                let active_animation =
                    transitions.play(&mut player, node, Duration::from_millis(120));

                active_animation.set_speed(animation_speed(kind, character.combat_state));

                if animation_repeats(kind) {
                    active_animation.repeat();
                } else {
                    active_animation.set_repeat(RepeatAnimation::Never);
                }
            }
        }
    }

    if animation_test.enabled {
        *last_test_restart = Some(animation_test.restart_generation);
    }
}

pub(crate) fn collect_descendants(
    children: &Children,
    children_query: &Query<&Children>,
    result: &mut Vec<Entity>,
) {
    for child in children.iter() {
        result.push(child);

        if let Ok(grandchildren) = children_query.get(child) {
            collect_descendants(grandchildren, children_query, result);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_chooses_idle_walk_or_sprint_regardless_of_direction() {
        assert_eq!(
            select_player_animation(CombatState::Idle, 0.0, true,),
            PlayerAnimationKind::Idle
        );

        assert_eq!(
            select_player_animation(CombatState::Idle, MOVE_SPEED, true,),
            PlayerAnimationKind::Walk
        );

        assert_eq!(
            select_player_animation(CombatState::Idle, DASH_SPEED, true,),
            PlayerAnimationKind::Sprint
        );
    }

    #[test]
    fn combat_and_airborne_states_override_locomotion_animation() {
        assert_eq!(
            select_player_animation(CombatState::Dodging, 0.0, true,),
            PlayerAnimationKind::Roll
        );

        assert_eq!(
            select_player_animation(CombatState::Guarding, 0.0, true,),
            PlayerAnimationKind::Guard
        );

        assert_eq!(
            select_player_animation(CombatState::CastingSkillA, 0.0, true,),
            PlayerAnimationKind::Cast
        );

        assert_eq!(
            select_player_animation(CombatState::Idle, 0.0, false,),
            PlayerAnimationKind::Jump
        );
    }

    #[test]
    fn looping_animations_repeat_and_skill_cast_speed_matches_action_duration() {
        assert!(animation_repeats(PlayerAnimationKind::Idle));
        assert!(animation_repeats(PlayerAnimationKind::Walk));
        assert!(animation_repeats(PlayerAnimationKind::Sprint));
        assert!(animation_repeats(PlayerAnimationKind::JogDiagonal));
        assert!(animation_repeats(PlayerAnimationKind::SideStep));

        assert!(!animation_repeats(PlayerAnimationKind::Jump));
        assert!(!animation_repeats(PlayerAnimationKind::Roll));
        assert!(!animation_repeats(PlayerAnimationKind::Cast));

        assert!(
            (animation_speed(PlayerAnimationKind::Cast, CombatState::CastingSkillA,) * 1.5 - 4.77)
                .abs()
                < f32::EPSILON
        );

        assert!(
            (animation_speed(PlayerAnimationKind::Cast, CombatState::CastingSkillB,) * 2.0 - 4.77)
                .abs()
                < f32::EPSILON
        );
    }
}
