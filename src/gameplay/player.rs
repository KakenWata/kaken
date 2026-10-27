use avian3d::prelude::*;
use bevy::animation::RepeatAnimation;
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy_kira_audio::prelude::*;
use std::time::Duration;
pub mod attack;
pub mod skill;

use crate::gameplay::character::Character;
use crate::gameplay::combat::CombatState;
use crate::gameplay::sound::{
    SoundAssets, SoundSettings, play_footstep_ground, play_footstep_stone,
};
use crate::menu::settings::GameSettings;

use super::*;
pub mod animation_test;

pub(super) fn player_look(
    mut mouse_motion_events: MessageReader<MouseMotion>,
    pause_menu: Res<PauseMenuState>,
    settings: Res<GameSettings>,
    mut player_query: Query<(&mut Transform, &mut LookAngles), With<LocalPlayer>>,
) {
    if pause_menu.open {
        return;
    }

    let mut delta = Vec2::ZERO;
    for event in mouse_motion_events.read() {
        delta += event.delta;
    }
    if delta == Vec2::ZERO {
        return;
    }

    if let Ok((mut player_transform, mut look)) = player_query.single_mut() {
        apply_player_look(
            delta,
            &mut player_transform,
            &mut look,
            settings.sanitized_mouse_sensitivity(),
        );
        player_transform.rotation = Quat::from_rotation_y(look.yaw);
    }
}

pub(super) fn player_move(
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<GameSettings>,
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    mut query: Query<
        (
            Entity,
            &mut Transform,
            &mut LinearVelocity,
            &mut LookAngles,
            &mut Character,
        ),
        With<Player>,
    >,
) {
    if pause_menu.open {
        return;
    }

    let bindings = &settings.key_bindings;

    for (player_entity, mut transform, mut velocity, mut look, mut character) in &mut query {
        let input = PlayerNetworkInput {
            forward: keys.pressed(bindings.forward),
            backward: keys.pressed(bindings.backward),
            left: keys.pressed(bindings.left),
            right: keys.pressed(bindings.right),
            dash: keys.pressed(bindings.dash),
            jump: keys.just_pressed(bindings.jump),
            skill: keys.just_pressed(bindings.skill_primary),
            look_yaw_delta: 0.0,
            look_pitch_delta: 0.0,
        };

        // ジャンプと移動方向の入力を組み合わせて回避する。
        if input.jump && (input.forward || input.backward || input.left || input.right) {
            if character.combat_state == CombatState::Idle && character.dodge_cooldown <= 0.0 {
                character.combat_state = CombatState::Dodging;
                character.dodge_cooldown = 1.0; // クールダウンは1秒。

                // 入力方向から回避方向を決める。
                let forward = transform.forward();
                let right = transform.right();
                let mut dodge_dir = Vec3::ZERO;

                if input.forward {
                    dodge_dir += *forward;
                }
                if input.backward {
                    dodge_dir -= *forward;
                }
                if input.left {
                    dodge_dir -= *right;
                }
                if input.right {
                    dodge_dir += *right;
                }

                character.dodge_direction = Some(dodge_dir.normalize_or_zero());

                // 回避方向に速度を与え、わずかに跳び上がらせる。
                if let Some(dir) = character.dodge_direction {
                    velocity.x = dir.x * DASH_SPEED * 1.5; // 通常のダッシュより速くする。
                    velocity.z = dir.z * DASH_SPEED * 1.5;
                    velocity.y = JUMP_SPEED * 0.5; // 回避中の小さな跳躍。
                }
            }
        }

        apply_network_input(
            player_entity,
            &mut transform,
            &mut velocity,
            &mut look,
            input,
            &spatial_query,
        );
        transform.rotation = Quat::from_rotation_y(look.yaw);
    }
}

pub(super) struct PlayerFootstepTimer(Timer);

impl Default for PlayerFootstepTimer {
    fn default() -> Self {
        Self(Timer::from_seconds(0.4, TimerMode::Repeating))
    }
}

fn is_stone_surface(name: &str) -> bool {
    name.to_ascii_lowercase().contains("stone")
}

pub(super) fn player_footsteps(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    sound_assets: Res<SoundAssets>,
    sound_settings: Res<SoundSettings>,
    audio: Res<Audio>,
    mut footstep_timer: Local<PlayerFootstepTimer>,
    player_query: Query<(Entity, &Transform, &LinearVelocity), With<LocalPlayer>>,
    name_query: Query<&Name>,
) {
    if pause_menu.open {
        footstep_timer.0.reset();
        return;
    }

    let Ok((player_entity, transform, velocity)) = player_query.single() else {
        footstep_timer.0.reset();
        return;
    };

    let horizontal_speed_squared = velocity.x * velocity.x + velocity.z * velocity.z;
    if horizontal_speed_squared < 0.25 {
        footstep_timer.0.reset();
        return;
    }

    let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
    let ray_origin = transform.translation + Vec3::Y * 0.2;
    let ground_check_distance = PLAYER_HEIGHT * 0.6 + 0.4;
    let Some(hit) = spatial_query.cast_ray(
        ray_origin,
        Dir3::NEG_Y,
        ground_check_distance,
        true,
        &filter,
    ) else {
        footstep_timer.0.reset();
        return;
    };

    footstep_timer.0.tick(time.delta());
    if !footstep_timer.0.just_finished() {
        return;
    }

    let is_stone = name_query
        .get(hit.entity)
        .is_ok_and(|name| is_stone_surface(name.as_str()));
    if is_stone {
        play_footstep_stone(&sound_assets, &sound_settings, &audio);
    } else {
        // ガラス音源と闘技場床専用音源がないため、通常地面の音を使う。
        play_footstep_ground(&sound_assets, &sound_settings, &audio);
    }
}

pub fn apply_player_look(
    delta: Vec2,
    _player_transform: &mut Transform,
    look: &mut LookAngles,
    mouse_sensitivity: f32,
) {
    look.yaw -= delta.x * mouse_sensitivity;
    look.pitch = (look.pitch - delta.y * mouse_sensitivity).clamp(PITCH_MIN, PITCH_MAX);
}

pub fn apply_network_input(
    player_entity: Entity,
    transform: &mut Transform,
    velocity: &mut LinearVelocity,
    look: &mut LookAngles,
    input: PlayerNetworkInput,
    spatial_query: &SpatialQuery,
) {
    if input.look_yaw_delta != 0.0 || input.look_pitch_delta != 0.0 {
        look.yaw -= input.look_yaw_delta;
        look.pitch = (look.pitch - input.look_pitch_delta).clamp(PITCH_MIN, PITCH_MAX);
    }

    let mut move_input = Vec3::ZERO;
    if input.forward {
        move_input.z -= 1.0;
    }
    if input.backward {
        move_input.z += 1.0;
    }
    if input.left {
        move_input.x -= 1.0;
    }
    if input.right {
        move_input.x += 1.0;
    }

    let forward = transform.forward();
    let right = transform.right();
    let move_dir = (forward * -move_input.z + right * move_input.x).normalize_or_zero();

    let speed = if input.dash { DASH_SPEED } else { MOVE_SPEED };

    let current_y_velocity = velocity.y;
    let target_x = move_dir.x * speed;
    let target_z = move_dir.z * speed;

    velocity.x = velocity.x * 0.2 + target_x * 0.8;
    velocity.z = velocity.z * 0.2 + target_z * 0.8;
    velocity.y = current_y_velocity;

    let ray_origin = transform.translation + Vec3::Y * 0.2;
    let ground_check_distance = PLAYER_HEIGHT * 0.6 + 0.4;
    let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
    let grounded = spatial_query
        .cast_ray(
            ray_origin,
            Dir3::NEG_Y,
            ground_check_distance,
            true,
            &filter,
        )
        .is_some();

    if grounded && input.jump {
        velocity.y = JUMP_SPEED;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlayerAnimationKind {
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

fn select_player_animation(
    combat_state: CombatState,
    horizontal_speed: f32,
    local_velocity: Vec3,
    grounded: bool,
) -> PlayerAnimationKind {
    match combat_state {
        CombatState::Dodging => return PlayerAnimationKind::Roll,
        CombatState::Guarding => return PlayerAnimationKind::Guard,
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
        if local_velocity.x < -1.0 && local_velocity.z < 0.5 {
            PlayerAnimationKind::SprintLeft
        } else {
            PlayerAnimationKind::Sprint
        }
    } else if local_velocity.x.abs() > horizontal_speed * 0.35
        && local_velocity.z.abs() > horizontal_speed * 0.35
    {
        PlayerAnimationKind::JogDiagonal
    } else if local_velocity.x.abs() > local_velocity.z.abs() {
        PlayerAnimationKind::SideStep
    } else {
        PlayerAnimationKind::Walk
    }
}

fn animation_node(kind: PlayerAnimationKind, animations: &PlayerAnimations) -> AnimationNodeIndex {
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

pub(super) fn player_animation(
    mut commands: Commands,
    animations: Res<PlayerAnimations>,
    animation_test: Res<animation_test::PlayerAnimationTest>,
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    mut last_test_restart: Local<Option<u64>>,
    mut player_query: Query<
        (
            Entity,
            &Children,
            &Transform,
            &LinearVelocity,
            &mut Character,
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

    for (player_entity, children, transform, velocity, mut character) in &mut player_query {
        let mut descendants = Vec::new();
        collect_descendants(children, &children_query, &mut descendants);

        let planar_velocity = Vec3::new(velocity.x, 0.0, velocity.z);
        let local_velocity = transform.rotation.inverse() * planar_velocity;
        let grounded = spatial_query
            .cast_ray(
                transform.translation + Vec3::Y * 0.2,
                Dir3::NEG_Y,
                0.55,
                true,
                &SpatialQueryFilter::from_excluded_entities([player_entity]),
            )
            .is_some();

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
            }

            let horizontal_speed = planar_velocity.length();
            let kind = if animation_test.enabled {
                animation_test.selected
            } else {
                select_player_animation(
                    character.combat_state,
                    horizontal_speed,
                    local_velocity,
                    grounded,
                )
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
fn collect_descendants(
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

#[derive(Debug, Clone, Copy, Default)]
pub struct PlayerNetworkInput {
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub dash: bool,
    pub jump: bool,
    pub skill: bool,
    pub look_yaw_delta: f32,
    pub look_pitch_delta: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_chooses_idle_walk_sprint_and_left_sprint_by_speed_and_direction() {
        assert_eq!(
            select_player_animation(CombatState::Idle, 0.0, Vec3::ZERO, true),
            PlayerAnimationKind::Idle
        );
        assert_eq!(
            select_player_animation(
                CombatState::Idle,
                MOVE_SPEED,
                Vec3::new(0.0, 0.0, -MOVE_SPEED),
                true
            ),
            PlayerAnimationKind::Walk
        );
        assert_eq!(
            select_player_animation(
                CombatState::Idle,
                DASH_SPEED,
                Vec3::new(0.0, 0.0, -DASH_SPEED),
                true
            ),
            PlayerAnimationKind::Sprint
        );
        assert_eq!(
            select_player_animation(
                CombatState::Idle,
                DASH_SPEED,
                Vec3::new(-DASH_SPEED, 0.0, 0.0),
                true
            ),
            PlayerAnimationKind::SprintLeft
        );
    }

    #[test]
    fn movement_chooses_diagonal_and_side_step_clips_from_local_direction() {
        let diagonal_speed = MOVE_SPEED / std::f32::consts::SQRT_2;
        assert_eq!(
            select_player_animation(
                CombatState::Idle,
                MOVE_SPEED,
                Vec3::new(diagonal_speed, 0.0, -diagonal_speed),
                true
            ),
            PlayerAnimationKind::JogDiagonal
        );
        assert_eq!(
            select_player_animation(
                CombatState::Idle,
                MOVE_SPEED,
                Vec3::new(MOVE_SPEED, 0.0, 0.0),
                true
            ),
            PlayerAnimationKind::SideStep
        );
    }

    #[test]
    fn combat_and_airborne_states_override_locomotion_animation() {
        assert_eq!(
            select_player_animation(CombatState::Dodging, 0.0, Vec3::ZERO, true),
            PlayerAnimationKind::Roll
        );
        assert_eq!(
            select_player_animation(CombatState::Guarding, 0.0, Vec3::ZERO, true),
            PlayerAnimationKind::Guard
        );
        assert_eq!(
            select_player_animation(CombatState::CastingSkillA, 0.0, Vec3::ZERO, true),
            PlayerAnimationKind::Cast
        );
        assert_eq!(
            select_player_animation(CombatState::Idle, 0.0, Vec3::ZERO, false),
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
            (animation_speed(PlayerAnimationKind::Cast, CombatState::CastingSkillA) * 1.5 - 4.77)
                .abs()
                < f32::EPSILON
        );
        assert!(
            (animation_speed(PlayerAnimationKind::Cast, CombatState::CastingSkillB) * 2.0 - 4.77)
                .abs()
                < f32::EPSILON
        );
    }

    #[test]
    fn surface_name_selects_stone_steps_only_when_it_contains_stone() {
        assert!(is_stone_surface("stone_floor"));
        assert!(is_stone_surface("StoneBridge"));
        assert!(!is_stone_surface("glass_floor"));
        assert!(!is_stone_surface("geometry_520"));
        assert!(!is_stone_surface("geometry_521"));
    }
}
