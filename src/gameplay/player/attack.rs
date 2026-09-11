use crate::gameplay::character::{Character, CombatState, GuardLevel};
use bevy::prelude::*;

#[derive(Component)]
pub struct HomingSword {
    pub target: Entity,
    pub timer: Timer,
    pub duration: f32,
    pub arc_radius: f32,
}

#[derive(Component)]
pub struct SwordAttack {
    pub duration: f32,
    pub timer: Timer,
    pub damage: i32,
}

pub fn spawn_homing_sword(
    commands: &mut Commands,
    asset_server: &Res<AssetServer>,
    target_entity: Entity, // player_entity -> target_entity
) {
    println!("spawn_homing_sword");
    let sword_scene = asset_server.load(GltfAssetLabel::Scene(0).from_asset("3d/sword.glb"));
    commands.spawn((
        WorldAssetRoot(sword_scene),
        Transform::default(),
        GlobalTransform::default(),
        HomingSword {
            target: target_entity,
            timer: Timer::from_seconds(0.6, TimerMode::Once),
            duration: 0.6,
            arc_radius: 2.5,
        },
    ));
}

pub fn update_homing_swords(
    mut commands: Commands,
    time: Res<Time>,
    mut sword_query: Query<(Entity, &mut Transform, &mut HomingSword)>,
    transform_query: Query<&Transform, Without<HomingSword>>,
) {
    // println!("update_homing_swords")
    for (entity, mut transform, mut homing) in &mut sword_query {
        homing.timer.tick(time.delta());

        let Ok(target_transform) = transform_query.get(homing.target) else {
            commands.entity(entity).despawn();
            continue;
        };

        let progress = homing.timer.fraction();

        if homing.timer.is_finished() {
            transform.translation = target_transform.translation + target_transform.back() * 1.0;
            transform.rotation = target_transform.rotation;
            continue;
        }

        let target_pos = target_transform.translation;
        let forward = target_transform.forward();
        let back = target_transform.back();
        let up = target_transform.up();

        let expand_factor = (progress * std::f32::consts::PI).sin();
        let base_offset = back * (1.0 - progress * 2.0) + forward * (progress * 1.5);
        let arc_offset = up * (expand_factor * homing.arc_radius);

        transform.translation = target_pos + base_offset + arc_offset;

        let look_target = target_pos + forward * 1.0;
        transform.look_at(look_target, Vec3::Y);
    }
}

pub fn handle_normal_attack(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut query: Query<(&mut Character, &Transform), With<crate::gameplay::Player>>,
    mut commands: Commands,
    asset_server: Res<AssetServer>,
) {
    println!("handle_normal_attack");
    for (mut character, transform) in &mut query {
        // Only allow attack if idle and cooldown is ready
        if character.combat_state != CombatState::Idle || character.attack_cooldown > 0.0 {
            continue;
        }

        if mouse_buttons.just_pressed(MouseButton::Left) {
            character.combat_state = CombatState::Attacking;
            character.attack_cooldown = 0.5; // 0.5 second cooldown

            // Spawn sword attack effect
            let sword_scene =
                asset_server.load(GltfAssetLabel::Scene(0).from_asset("3d/sword.glb"));
            commands.spawn((
                WorldAssetRoot(sword_scene),
                Transform::from_translation(transform.translation + transform.forward() * 1.0),
                GlobalTransform::default(),
                SwordAttack {
                    duration: 0.3,
                    timer: Timer::from_seconds(0.3, TimerMode::Once),
                    damage: 15,
                },
            ));
        }
    }
}

pub fn handle_guard(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    time: Res<Time>,
    mut query: Query<&mut Character, With<crate::gameplay::Player>>,
) {
    println!("handle_guard");
    for mut character in &mut query {
        // Only allow guard if idle
        if character.combat_state != CombatState::Idle
            && character.combat_state != CombatState::Guarding
        {
            continue;
        }

        if mouse_buttons.pressed(MouseButton::Right) {
            character.combat_state = CombatState::Guarding;

            // Charge guard over time
            character.guard_charge_time += time.delta_secs();

            // Update guard level based on charge time
            character.guard_level = if character.guard_charge_time < 0.5 {
                GuardLevel::None
            } else if character.guard_charge_time < 1.0 {
                GuardLevel::Level1 // 20% reduction
            } else if character.guard_charge_time < 2.0 {
                GuardLevel::Level2 // 50% reduction
            } else {
                GuardLevel::Level3 // 100% reduction
            };
        } else {
            // Release guard
            if character.combat_state == CombatState::Guarding {
                character.combat_state = CombatState::Idle;
                character.guard_charge_time = 0.0;
                character.guard_level = GuardLevel::None;
            }
        }
    }
}

pub fn update_sword_attacks(
    mut commands: Commands,
    time: Res<Time>,
    mut attack_query: Query<(Entity, &mut Transform, &mut SwordAttack)>,
) {
    println!("update_sword_attacks");
    for (entity, _transform, mut attack) in &mut attack_query {
        attack.timer.tick(time.delta());

        if attack.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

pub fn calculate_guard_damage_reduction(guard_level: GuardLevel) -> f32 {
    println!("calculate_guard_damage_reduction");
    match guard_level {
        GuardLevel::None => 0.0,
        GuardLevel::Level1 => 0.2, // 20% reduction
        GuardLevel::Level2 => 0.5, // 50% reduction
        GuardLevel::Level3 => 1.0, // 100% reduction
    }
}
