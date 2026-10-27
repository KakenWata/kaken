use crate::gameplay::GameplayEntity;
use crate::gameplay::character::Character;
use crate::gameplay::character::damage::{AttackHits, Team, apply_zone_damage};
use crate::gameplay::combat::{CombatState, GuardLevel};
use crate::gameplay::sound::{play_sword_guard, play_sword_swing};
use avian3d::dynamics::rigid_body::LinearVelocity;
use avian3d::dynamics::rigid_body::RigidBody;
use avian3d::prelude::*;
use bevy::prelude::*;

// ============================================================================
// Attack Constants
// ============================================================================

pub const HOMING_SWORD_DAMAGE: i32 = 25;
pub const SWORD_ATTACK_DAMAGE: i32 = 15;
pub const COMBO_WINDOW: f32 = 0.9;
pub const HOMING_SWORD_DURATION: f32 = 1.2;
pub const SWORD_ATTACK_DURATION: f32 = 0.3;

/// Hit radius of the melee attack zone (around the sword position).
pub const SWORD_ATTACK_RADIUS: f32 = 2.5;
/// Distance in front of the player where the melee zone (and the sword mesh)
/// is placed.
pub const SWORD_ATTACK_FORWARD_OFFSET: f32 = 1.0;
pub const SWORD_ATTACK_HEIGHT_OFFSET: f32 = 1.0;
const SWORD_ATTACK_SIDE_OFFSET: f32 = 1.25;
const SWORD_ATTACK_RETURN_START: f32 = 0.8;
/// Hit radius of each homing sword (around the sword position).
pub const HOMING_SWORD_HIT_RADIUS: f32 = 1.5;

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

    /// Enemies already hit by this sword (one hit per target).
    pub hit: AttackHits,
}

#[derive(Component)]
pub struct SwordAttack {
    pub duration: f32,
    pub timer: Timer,
    pub damage: i32,

    /// Enemies already hit by this attack (one hit per target).
    pub hit: AttackHits,
}

fn sword_attack_offset(progress: f32) -> Vec3 {
    let return_start = SWORD_ATTACK_RETURN_START;
    if progress <= return_start {
        let swing_progress = (progress / return_start).clamp(0.0, 1.0);
        let side = -SWORD_ATTACK_SIDE_OFFSET + 2.0 * SWORD_ATTACK_SIDE_OFFSET * swing_progress;
        let forward =
            SWORD_ATTACK_FORWARD_OFFSET + 0.9 * (std::f32::consts::PI * swing_progress).sin();

        Vec3::new(side, SWORD_ATTACK_HEIGHT_OFFSET, -forward)
    } else {
        let return_progress = ((progress - return_start) / (1.0 - return_start)).clamp(0.0, 1.0);
        let slash_end = Vec3::new(
            SWORD_ATTACK_SIDE_OFFSET,
            SWORD_ATTACK_HEIGHT_OFFSET,
            -SWORD_ATTACK_FORWARD_OFFSET,
        );
        let hand_position = Vec3::new(0.45, SWORD_ATTACK_HEIGHT_OFFSET, -0.2);
        slash_end.lerp(hand_position, return_progress)
    }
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

            timer: Timer::from_seconds(HOMING_SWORD_DURATION, TimerMode::Once),

            duration: HOMING_SWORD_DURATION,

            // Height of the arc
            arc_radius: 2.5,

            start_position: spawn_position,

            // Temporary control position.
            //
            // The actual target position is calculated during update.
            control_position: spawn_position,

            side_offset,

            damage: HOMING_SWORD_DAMAGE,

            // Damage is applied via the attack zone check in update_homing_swords
            // (apply_zone_damage), not through physics collision. See damage.rs.
            hit: AttackHits {
                targets: Vec::new(),
            },
        },
        RigidBody::Dynamic,
        Collider::cuboid(0.2, 0.2, 0.8),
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
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    mut sword_query: Query<(
        Entity,
        &mut Transform,
        &mut HomingSword,
        &mut LinearVelocity,
    )>,
    transform_query: Query<&Transform, Without<HomingSword>>,
    mut characters: Query<(Entity, &mut Character, &GlobalTransform)>,
) {
    // Homing swords freeze with the rest of the game world ([B3]).
    if pause_menu.open {
        return;
    }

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
        // Attack zone check
        // --------------------------------------------------------
        // Damage enemies within reach of the sword position.
        // One hit per target per sword (see damage.rs apply_zone_damage).
        let damage = homing.damage;
        apply_zone_damage(
            &mut homing.hit,
            position,
            HOMING_SWORD_HIT_RADIUS,
            damage,
            Team::Player,
            &mut characters,
        );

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

/// 左クリックで剣を前方に振り、正面の敵を斬る。
pub fn handle_normal_attack(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    mut query: Query<(&mut Character, &Transform), With<crate::gameplay::Player>>,
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
) {
    // No attacks while the pause menu is open ([B3]).
    if pause_menu.open {
        return;
    }

    for (mut character, transform) in &mut query {
        // Only allow attack if idle and cooldown is ready
        if character.combat_state != CombatState::Idle || character.attack_cooldown > 0.0 {
            continue;
        }

        if mouse_buttons.just_pressed(MouseButton::Left) {
            character.combo_step = (character.combo_step + 1).min(3);
            character.combo_timer = COMBO_WINDOW;
            character.combat_state = CombatState::Attacking;

            character.attack_cooldown = character.attack_max_cooldown;

            // Play sword swing sound
            play_sword_swing(&sound_assets, &sound_settings, &audio);

            // 剣の振り始めをプレイヤーの左前方に配置する。
            let sword_scene =
                asset_server.load(GltfAssetLabel::Scene(0).from_asset("3d/sword.glb"));

            commands.spawn((
                WorldAssetRoot(sword_scene),
                GameplayEntity,
                Transform {
                    translation: transform.translation
                        + transform.rotation * sword_attack_offset(0.0),
                    rotation: transform.rotation * Quat::from_rotation_y(-0.8),
                    scale: Vec3::splat(0.5),
                    ..default()
                },
                GlobalTransform::default(),
                SwordAttack {
                    duration: SWORD_ATTACK_DURATION,
                    timer: Timer::from_seconds(SWORD_ATTACK_DURATION, TimerMode::Once),
                    damage: match character.combo_step {
                        1 => SWORD_ATTACK_DAMAGE,
                        2 => 18,
                        _ => 22,
                    },
                    hit: AttackHits {
                        targets: Vec::new(),
                    },
                },
                RigidBody::Dynamic,
                Collider::cuboid(0.2, 0.2, 0.8),
                LinearVelocity::default(),
            ));
        }
    }
}

/// 剣を前方へ振って敵に当て、振り終わりに手元へ戻す。
pub fn update_sword_attacks(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    mut attack_query: Query<(
        Entity,
        &mut Transform,
        &mut SwordAttack,
        &mut LinearVelocity,
    )>,
    player_query: Query<&Transform, (With<crate::gameplay::Player>, Without<SwordAttack>)>,
    mut characters: Query<(Entity, &mut Character, &GlobalTransform)>,
) {
    // Game world time is stopped while the pause menu is open ([B3]): the
    // attack timer must not keep running (the swing would expire behind the
    // pause menu).
    if pause_menu.open {
        return;
    }

    // The player is the anchor of the zone. Without one the swing is a pure
    // visual (it still expires through its timer below).
    let player_transform = player_query.single().ok().copied();

    for (entity, mut transform, mut attack, mut linear_velocity) in attack_query.iter_mut() {
        attack.timer.tick(time.delta());

        let progress = attack.timer.fraction();
        let is_swinging = progress <= SWORD_ATTACK_RETURN_START;

        // 剣の斬りつけ軌道に合わせて当たり判定と見た目を移動させる。
        let zone_center = if let Some(player_transform) = player_transform {
            let local_offset = sword_attack_offset(progress);
            let center = player_transform.translation + player_transform.rotation * local_offset;
            transform.translation = center;

            let swing_progress = (progress / SWORD_ATTACK_RETURN_START).clamp(0.0, 1.0);
            let swing_angle = if is_swinging {
                (swing_progress - 0.5) * 1.6
            } else {
                let return_progress = ((progress - SWORD_ATTACK_RETURN_START)
                    / (1.0 - SWORD_ATTACK_RETURN_START))
                    .clamp(0.0, 1.0);
                0.8 * (1.0 - return_progress)
            };
            transform.rotation = player_transform.rotation * Quat::from_rotation_y(swing_angle);
            center
        } else {
            transform.translation
        };

        // The sword entity is physics driven; keep it on the zone during the
        // short swing instead of letting gravity/physics move it away.
        linear_velocity.0 = Vec3::ZERO;

        // 斬りつけ中に剣の周囲へいる敵全員に、それぞれ一度だけダメージを与える。
        if is_swinging {
            let damage = attack.damage;
            apply_zone_damage(
                &mut attack.hit,
                zone_center,
                SWORD_ATTACK_RADIUS,
                damage,
                Team::Player,
                &mut characters,
            );
        }

        if attack.timer.is_finished() {
            commands.entity(entity).despawn();

            // Reset combat state to Idle.
            // (Player is also a Character, so this is handled by the same
            // characters query to avoid a Bevy B0001 query conflict.)
            for (_, mut character, _) in characters.iter_mut() {
                if character.combat_state == CombatState::Attacking {
                    character.combat_state = CombatState::Idle;
                }
            }
        }
    }
}

#[cfg(test)]
mod sword_attack_tests {
    use super::*;

    #[test]
    fn sword_sweeps_across_the_front_and_returns_to_the_hand() {
        let start = sword_attack_offset(0.0);
        let middle = sword_attack_offset(SWORD_ATTACK_RETURN_START / 2.0);
        let end = sword_attack_offset(SWORD_ATTACK_RETURN_START);
        let hand = sword_attack_offset(1.0);

        assert!(start.x < 0.0);
        assert!(middle.x.abs() < f32::EPSILON);
        assert!(end.x > 0.0);
        assert!(middle.z < start.z);
        assert!(middle.z < end.z);
        assert_eq!(hand, Vec3::new(0.45, SWORD_ATTACK_HEIGHT_OFFSET, -0.2));
    }
}

/// Handle player guard.
/// Charges guard while held and clears the guard state on release.
pub fn handle_guard(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    time: Res<Time>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    mut query: Query<&mut Character, With<crate::gameplay::Player>>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
) {
    // Guard charge is game world time, so it stops with the pause menu ([B3]).
    if pause_menu.open {
        return;
    }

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

            character.guard_level =
                super::super::combat::guard_level_for_charge(character.guard_charge_time);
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
