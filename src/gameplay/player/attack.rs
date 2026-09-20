use crate::gameplay::GameplayEntity;
use crate::gameplay::character::{Character, CombatState, GuardLevel};
use crate::gameplay::character::damage::Team;
use crate::gameplay::sound::{play_sword_guard, play_sword_swing};
use crate::AppState;
use avian3d::prelude::*;
use avian3d::dynamics::rigid_body::RigidBody;
use avian3d::dynamics::rigid_body::LinearVelocity;
use bevy::prelude::*;

#[derive(Component)]
pub struct HomingSword {
    pub target: Entity,

    /// Animation timer
    pub timer: Timer,

    /// Total flight duration
    pub duration: f32,

    /// Height of the arc
    pub arc_radius: f32,

    /// Position where the sword was spawned
    pub start_position: Vec3,

    /// Control point used for the Bezier curve
    pub control_position: Vec3,

    /// Side offset (-1 / 0 / +1)
    pub side_offset: f32,

    /// Damage value
    pub damage: i32,
}

#[derive(Component)]
pub struct SwordAttack {
    pub duration: f32,
    pub timer: Timer,
    pub damage: i32,
}

/// Spawn a homing ice sword.
///
/// The sword:
/// 1. Appears behind the player.
/// 2. Is slightly offset to the left/right depending on index.
/// 3. Moves along a curved Bezier trajectory.
/// 4. Ends at the target.
///
pub fn spawn_homing_sword(
    commands: &mut Commands,
    asset_server: &Res<AssetServer>,
    player_transform: &Transform,
    target_entity: Entity,
    sword_index: usize,
) {
    let sword_scene = asset_server.load(GltfAssetLabel::Scene(0).from_asset("3d/sword.glb"));

    // ------------------------------------------------------------
    // Sword position around the player
    // ------------------------------------------------------------

    let side_offset = match sword_index {
        0 => -0.8,
        1 => 0.0,
        2 => 0.8,
        _ => 0.0,
    };

    // Spawn behind player
    let spawn_position = player_transform.translation
        + player_transform.back() * 1.5
        + player_transform.right() * side_offset
        + player_transform.up() * 0.6;
commands.spawn((
    // IMPORTANT:
    // Without this the GLTF scene is loaded but not actually
    // attached to the spawned entity.
    WorldAssetRoot(sword_scene),
    GameplayEntity,
    Transform {
        translation: spawn_position,
        scale: Vec3::splat(0.5),
        ..default()
    },

    GlobalTransform::default(),
    HomingSword {
        target: target_entity,

        timer: Timer::from_seconds(1.2, TimerMode::Once),

        duration: 1.2,

        // Height of the arc
        arc_radius: 2.5,

        start_position: spawn_position,

        // Temporary control position.
        //
        // The actual target position is calculated during update.
        control_position: spawn_position,

        side_offset,

        damage: 25,
    },
    RigidBody::Dynamic,
    Collider::cuboid(0.2, 0.2, 0.8),
    crate::gameplay::character::damage::DamageArea {
        damage: 25,
        team: Team::Player,
    },
    LinearVelocity::default(),
));
}

/// Update all homing ice swords.
///
/// Uses a quadratic Bezier curve:
///
/// P0 = start position
/// P1 = control position
/// P2 = target position
///
/// This creates a visible arc instead of simply moving
/// directly toward the target.
pub fn update_homing_swords(
    mut commands: Commands,
    time: Res<Time>,
    mut sword_query: Query<(Entity, &mut Transform, &mut HomingSword, &mut LinearVelocity)>,
    transform_query: Query<&Transform, Without<HomingSword>>,
    mut character_query: Query<&mut Character>,
    mut next_state: ResMut<NextState<crate::AppState>>,
) {
    for (entity, mut transform, mut homing, mut linear_velocity) in sword_query.iter_mut() {
        homing.timer.tick(time.delta());

        // --------------------------------------------------------
        // Get target transform
        // --------------------------------------------------------

        let Ok(target_transform) = transform_query.get(homing.target) else {
            commands.entity(entity).despawn();
            continue;
        };

        let target_position = target_transform.translation;

        // --------------------------------------------------------
        // Progress: 0.0 -> 1.0
        // --------------------------------------------------------

        let progress = homing.timer.fraction();

        // --------------------------------------------------------
        // Build Bezier control point
        // --------------------------------------------------------

        //
        // Direction from sword start to target.
        //
        let travel_direction = (target_position - homing.start_position).normalize_or_zero();

        // Up direction
        let up = Vec3::Y;

        // Side direction.
        //
        // This is used to make the 3 swords have slightly
        // different trajectories.
        let side = if travel_direction.length_squared() > 0.001 {
            travel_direction.cross(up).normalize_or_zero()
        } else {
            Vec3::X
        };

        // Middle point between start and target
        let middle = homing.start_position + (target_position - homing.start_position) * 0.5;

        // Create an arc.
        //
        // The center sword goes mostly upward.
        // The side swords also get a sideways offset.
        homing.control_position = middle + up * homing.arc_radius + side * homing.side_offset * 1.5;

        // --------------------------------------------------------
        // Quadratic Bezier
        // --------------------------------------------------------

        let p0 = homing.start_position;
        let p1 = homing.control_position;
        let p2 = target_position;

        let one_minus_t = 1.0 - progress;

        let position = one_minus_t * one_minus_t * p0
            + 2.0 * one_minus_t * progress * p1
            + progress * progress * p2;

        // Calculate velocity from position change
        let delta_time = time.delta_secs();
        if delta_time > 0.0 {
            linear_velocity.0 = (position - transform.translation) / delta_time;
        }

        transform.translation = position;

        // --------------------------------------------------------
        // Manual collision detection with target
        // --------------------------------------------------------
        
        let distance = (position - target_position).length();
        if distance < 2.0 && !homing.timer.is_finished() {
            // Check if target has Character component
            if let Ok(mut character) = character_query.get_mut(homing.target) {
                // Apply damage directly if teams are different and not invincible
                if character.team != Team::Player && character.invincibility_timer.remaining_secs() <= 0.0 {
                    character.hp -= homing.damage;
                    if character.hp < 0 {
                        character.hp = 0;
                    }
                    let _ = character.invincibility_timer.set(Box::new(std::time::Duration::new(0, 500_000_000)));
                    
                    // Check if enemy HP reached 0 and transition to GameClear
                    if character.hp <= 0 && character.team == Team::Enemy {
                        next_state.set(crate::AppState::GameClear);
                    }
                }
            }
            // Despawn immediately after hit
            commands.entity(entity).despawn();
            continue;
        }

        // --------------------------------------------------------
        // Sword rotation
        // --------------------------------------------------------

        // Calculate the next point on the curve.
        //
        // This allows the sword to rotate in the direction
        // in which it is actually flying.
        let next_progress = (progress + 0.01).min(1.0);

        let next_one_minus_t = 1.0 - next_progress;

        let next_position = next_one_minus_t * next_one_minus_t * p0
            + 2.0 * next_one_minus_t * next_progress * p1
            + next_progress * next_progress * p2;

        let direction = (next_position - position).normalize_or_zero();

        if direction.length_squared() > 0.001 {
            transform.look_to(direction, Vec3::Y);
        }

        // --------------------------------------------------------
        // Finished
        // --------------------------------------------------------

        if homing.timer.is_finished() {
            // Make sure the sword reaches the target exactly.
            transform.translation = target_position;
            linear_velocity.0 = Vec3::ZERO;

            commands.entity(entity).despawn();
        }
    }
}

/// Normal sword attack.
pub fn handle_normal_attack(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut query: Query<(&mut Character, &Transform), With<crate::gameplay::Player>>,
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
) {
    for (mut character, transform) in &mut query {
        // Only allow attack if idle and cooldown is ready
        if character.combat_state != CombatState::Idle || character.attack_cooldown > 0.0 {
            continue;
        }

        if mouse_buttons.just_pressed(MouseButton::Left) {
            character.combat_state = CombatState::Attacking;

            character.attack_cooldown = character.attack_max_cooldown;

            // Play sword swing sound
            play_sword_swing(&sound_assets, &sound_settings, &audio);

            // Spawn sword attack effect
            let sword_scene =
                asset_server.load(GltfAssetLabel::Scene(0).from_asset("3d/sword.glb"));

            commands.spawn((
                WorldAssetRoot(sword_scene),
                GameplayEntity,
                    Transform {
        translation: transform.translation + transform.forward() * 1.0,
        scale: Vec3::splat(0.5),
        ..default()
    },
                GlobalTransform::default(),

                SwordAttack {
                    duration: 0.3,
                    timer: Timer::from_seconds(0.3, TimerMode::Once),
                    damage: 15,
                },
                RigidBody::Dynamic,
                Collider::cuboid(0.2, 0.2, 0.8),
                crate::gameplay::character::damage::DamageArea {
                    damage: 15,
                    team: Team::Player,
                },
                LinearVelocity::default(),
            ));
        }
    }
}

/// Update normal sword attacks.
pub fn update_sword_attacks(
    mut commands: Commands,
    time: Res<Time>,
    mut attack_query: Query<(Entity, &Transform, &mut SwordAttack, &mut LinearVelocity)>,
    mut player_query: Query<&mut Character, With<crate::gameplay::Player>>,
    mut character_query: Query<(&Transform, &mut Character), Without<crate::gameplay::Player>>,
    mut next_state: ResMut<NextState<crate::AppState>>,
) {
    for (entity, transform, mut attack, mut linear_velocity) in attack_query.iter_mut() {
        attack.timer.tick(time.delta());

        // Manual collision detection with any enemy character
        for (char_transform, mut character) in character_query.iter_mut() {
            let distance = (transform.translation - char_transform.translation).length();
            if distance < 2.0 {
                // Apply damage directly if teams are different and not invincible
                if character.team != Team::Player && character.invincibility_timer.remaining_secs() <= 0.0 {
                    character.hp -= attack.damage;
                    if character.hp < 0 {
                        character.hp = 0;
                    }
                    let _ = character.invincibility_timer.set(Box::new(std::time::Duration::new(0, 500_000_000)));
                    
                    // Check if enemy HP reached 0 and transition to GameClear
                    if character.hp <= 0 && character.team == Team::Enemy {
                        next_state.set(crate::AppState::GameClear);
                    }
                }
            }
        }

        if attack.timer.is_finished() {
            linear_velocity.0 = Vec3::ZERO;
            commands.entity(entity).despawn();
            
            // Reset combat state to Idle
            for mut character in &mut player_query {
                if character.combat_state == CombatState::Attacking {
                    character.combat_state = CombatState::Idle;
                }
            }
        }
    }
}

/// Handle player guard.
pub fn handle_guard(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    time: Res<Time>,
    mut query: Query<&mut Character, With<crate::gameplay::Player>>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
) {
    for mut character in &mut query {
        // Only allow guard if idle or already guarding
        if character.combat_state != CombatState::Idle
            && character.combat_state != CombatState::Guarding
        {
            continue;
        }

        if mouse_buttons.pressed(MouseButton::Right) {
            character.combat_state = CombatState::Guarding;

            // Charge guard over time
            character.guard_charge_time += time.delta_secs();

            // Update guard level
            character.guard_level = if character.guard_charge_time < 0.5 {
                GuardLevel::None
            } else if character.guard_charge_time < 1.0 {
                GuardLevel::Level1
            } else if character.guard_charge_time < 2.0 {
                GuardLevel::Level2
            } else {
                GuardLevel::Level3
            };
        } else {
            // Release guard
            if character.combat_state == CombatState::Guarding {
                character.combat_state = CombatState::Idle;

                character.guard_charge_time = 0.0;

                character.guard_level = GuardLevel::None;

                play_sword_guard(&sound_assets, &sound_settings, &audio);
            }
        }
    }
}
