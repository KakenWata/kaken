use super::*;
use crate::gameplay::player::attack::*;
use crate::gameplay::sound::{play_combat_parry, play_combat_sword_hit};
use avian3d::collision::*;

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
            character.damage_detection_total += damage_area.damage;
        }
    }
    if let Ok(mut character) = characters.get_mut(entity2) {
        if let Ok(damage_area) = damage_areas.get(entity1) {
            character.damage_detection_total += damage_area.damage;
        }
    }
}

pub fn damage_detection_collision_end(
    event: On<collision_events::CollisionEnd>,
    mut characters: Query<&mut Character>,
    damage_areas: Query<&DamageArea>,
) {
    let entity1 = event.collider1;
    let entity2 = event.collider2;

    if let Ok(mut character) = characters.get_mut(entity1) {
        if let Ok(damage_area) = damage_areas.get(entity2) {
            character.damage_detection_total -= damage_area.damage;
        }
    }
    if let Ok(mut character) = characters.get_mut(entity2) {
        if let Ok(damage_area) = damage_areas.get(entity1) {
            character.damage_detection_total -= damage_area.damage;
        }
    }
}

pub fn damage_detection(
    mut characters: Query<&mut Character>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
) {
    for mut character in &mut characters {
        if character.invincibility_timer.remaining_secs() > 0.0
            || character.damage_detection_total == 0
        {
            continue;
        }
        
        // Play damage sound
        play_combat_sword_hit(&sound_assets, &sound_settings, &audio);
        
        // Play parry sound if guard was active
        if character.guard_level != super::GuardLevel::None {
            play_combat_parry(&sound_assets, &sound_settings, &audio);
        }
        
        character.hp -= ((character.damage_detection_total as f32)
            * (1.0 - calculate_guard_damage_reduction(character.guard_level)))
        .floor() as i32;
        let _ = character
            .invincibility_timer
            .set(Box::new(std::time::Duration::new(0, 300_000_000)));
    }
}
