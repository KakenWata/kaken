use avian3d::prelude::*;
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
pub mod attack;
pub mod skill;

use crate::gameplay::character::Character;
use crate::gameplay::combat::CombatState;
use crate::menu::settings::GameSettings;

use super::*;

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

        // Handle dodge (Jump + movement direction)
        if input.jump && (input.forward || input.backward || input.left || input.right) {
            if character.combat_state == CombatState::Idle && character.dodge_cooldown <= 0.0 {
                character.combat_state = CombatState::Dodging;
                character.dodge_cooldown = 1.0; // 1 second cooldown

                // Set dodge direction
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

                // Apply dodge velocity
                if let Some(dir) = character.dodge_direction {
                    velocity.x = dir.x * DASH_SPEED * 1.5; // Faster than normal dash
                    velocity.z = dir.z * DASH_SPEED * 1.5;
                    velocity.y = JUMP_SPEED * 0.5; // Small jump during dodge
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

pub(super) fn player_walk_animation(
    mut commands: Commands,
    animations: Res<PlayerAnimations>,
    player_query: Query<&Children, With<Player>>,
    children_query: Query<&Children>,
    mut animation_players: Query<&mut AnimationPlayer>,
    graph_query: Query<&AnimationGraphHandle>,
) {
    for children in &player_query {
        let mut descendants = Vec::new();
        collect_descendants(children, &children_query, &mut descendants);

        for entity in descendants {
            // Insert animation graph if not present
            if graph_query.get(entity).is_err() {
                commands.entity(entity).insert(animations.graph.clone());
            }

            if let Ok(mut player) = animation_players.get_mut(entity) {
                // Always ensure animation is playing
                if !player.is_playing_animation(animations.walk_node) {
                    info!(
                        "[Animation] Starting walk animation on entity {:?}, node: {:?}",
                        entity, animations.walk_node
                    );
                    player.play(animations.walk_node).repeat();
                }
            }
        }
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
