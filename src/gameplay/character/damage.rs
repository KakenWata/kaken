use super::*;
use super::calculate_guard_damage_reduction;
use crate::gameplay::sound::{play_combat_parry, play_combat_sword_hit};
use crate::AppState;
use avian3d::collision::*;
use bevy::prelude::*;

#[derive(Component)]
pub struct DamageArea {
    pub damage: i32,
    pub team: Team,
}

#[derive(Component)]
pub struct DamageDetectionArea {
    pub team: Team,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Team {
    Player,
    Enemy,
}

pub fn damage_detection_collision_start(
    event: On<collision_events::CollisionStart>,
    mut characters: Query<&mut Character>,
    damage_areas: Query<&DamageArea>,
) {
    let entity1 = event.collider1;
    let entity2 = event.collider2;

    if let Ok(mut character) = characters.get_mut(entity1) {
        if let Ok(damage_area) = damage_areas.get(entity2) {
            // Only apply damage if teams are different
            if character.team != damage_area.team {
                character.damage_detection_total += damage_area.damage;
            }
        }
    }
    if let Ok(mut character) = characters.get_mut(entity2) {
        if let Ok(damage_area) = damage_areas.get(entity1) {
            // Only apply damage if teams are different
            if character.team != damage_area.team {
                character.damage_detection_total += damage_area.damage;
            }
        }
    }
}

pub fn damage_detection(
    mut characters: Query<(Entity, &mut Character)>,
    mut commands: Commands,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
    mut next_state: ResMut<NextState<crate::AppState>>,
) {
    for (entity, mut character) in characters.iter_mut() {
        if character.invincibility_timer.remaining_secs() > 0.0
            || character.damage_detection_total == 0
        {
            continue;
        }

        // Calculate damage with guard reduction (only for Player)
        let damage_reduction = if character.team == Team::Player {
            calculate_guard_damage_reduction(character.guard_level)
        } else {
            0.0 // Enemy doesn't have guard
        };

        // Play damage sound
        play_combat_sword_hit(&sound_assets, &sound_settings, &audio);

        // Play parry sound if guard was active (only for Player)
        if character.team == Team::Player && character.guard_level != super::GuardLevel::None {
            play_combat_parry(&sound_assets, &sound_settings, &audio);
        }

        character.hp -= ((character.damage_detection_total as f32) * (1.0 - damage_reduction))
            .floor() as i32;
        
        // Clamp HP to 0 and set invincibility
        if character.hp < 0 {
            character.hp = 0;
        }
        
        let _ = character
            .invincibility_timer
            .set(Box::new(std::time::Duration::new(0, 500_000_000))); // 0.5 seconds invincibility

        // Despawn enemy if HP reaches 0
        if character.hp <= 0 && character.team == Team::Enemy {
            commands.entity(entity).despawn();
            
            // Check if this is the dragon (enemy) and transition to GameClear
            // Since the dragon is the only enemy, despawning it means game clear
            next_state.set(crate::AppState::GameClear);
        }
    }
}
