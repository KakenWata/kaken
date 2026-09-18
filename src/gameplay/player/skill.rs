use crate::gameplay::character::{Character, CombatState};
use crate::gameplay::player::attack;
use crate::gameplay::*;
use crate::gameplay::sound::{play_combat_ice, play_sword_summon};
use crate::menu::settings::GameSettings;

#[derive(States, Clone, Eq, PartialEq, Debug, Hash, Default)]
pub enum PlayerSkillBind {
    Binding,
    #[default]
    NotBinding,
}

// Skill A cooldown: 3 seconds
const SKILL_A_COOLDOWN: f32 = 3.0;
// Skill B cooldown: 5 seconds
const SKILL_B_COOLDOWN: f32 = 5.0;

pub fn act_player_skill(
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<GameSettings>,
    time: Res<Time>,
    mut next_state: ResMut<NextState<PlayerSkillBind>>,
    mut query: Query<(Entity, &mut Transform, &mut Character), With<Player>>,
    dragon_query: Query<Entity, With<crate::gameplay::Dragon>>,
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
) {
    let bindings = &settings.key_bindings;

    for (player_entity, transform, mut character_data) in &mut query {
        if keys.just_pressed(bindings.skill_primary)
            && character_data.skill_cooltimes_sec[0] <= 0.0
            && character_data.combat_state == CombatState::Idle
        {
            character_data.skill_cooltimes_sec[0] = SKILL_A_COOLDOWN;
            character_data.combat_state = CombatState::CastingSkillA;

            // Play sword summon sound
            play_sword_summon(&sound_assets, &sound_settings, &audio);

            // DragonTarget
            let target_entity = dragon_query.single().unwrap_or(player_entity);

            for _ in 0..3 {
                attack::spawn_homing_sword(&mut commands, &asset_server, target_entity);
            }

            character_data.skill_condition.skill_index = Some(1);
            character_data.skill_condition.time = 0.0;
            next_state.set(PlayerSkillBind::Binding);
            continue;
        }
        // Skill B (E key): Ice Range Attack - stab sword into ground
        if keys.just_pressed(bindings.skill_secondary)
            && character_data.skill_cooltimes_sec[1] <= 0.0
            && character_data.combat_state == CombatState::Idle
        {
            character_data.skill_cooltimes_sec[1] = SKILL_B_COOLDOWN;
            character_data.combat_state = CombatState::CastingSkillB;

            // Play ice sound
            play_combat_ice(&sound_assets, &sound_settings, &audio);

            // Create ice range attack effect around player
            // This would spawn ice particles/area damage
            // For now, just create a visual effect
            let _ice_effect = commands
                .spawn((
                    Transform::from_translation(transform.translation),
                    GlobalTransform::default(),
                ))
                .id();

            // Return to idle after skill duration
            character_data.skill_condition.skill_index = Some(2);
            character_data.skill_condition.time = 0.0;
            next_state.set(PlayerSkillBind::Binding);
            continue;
        }

        // Handle skill states
        match character_data.skill_condition.skill_index {
            Some(1) => {
                // Skill A (Ice Swords) active
                let delta_time = time.delta_secs_f64();
                character_data.skill_condition.time += delta_time;
                if character_data.skill_condition.time > 1.0 {
                    character_data.skill_condition.skill_index = None;
                    character_data.combat_state = CombatState::Idle;
                    next_state.set(PlayerSkillBind::NotBinding);
                }
            }
            Some(2) => {
                // Skill B (Ice Range) active
                let delta_time = time.delta_secs_f64();
                character_data.skill_condition.time += delta_time;
                if character_data.skill_condition.time > 2.0 {
                    character_data.skill_condition.skill_index = None;
                    character_data.combat_state = CombatState::Idle;
                    next_state.set(PlayerSkillBind::NotBinding);
                }
            }
            _ => {}
        }
    }
}

pub fn decrease_cooltimes(time: Res<Time>, mut query: Query<&mut Character, With<Player>>) {
    let delta_time = time.delta_secs_f64() as f32;
    for mut character_data in &mut query {
        for cooldown in &mut character_data.skill_cooltimes_sec {
            *cooldown = (*cooldown - delta_time).max(0.0);
        }

        // Decrease other combat cooldowns
        character_data.attack_cooldown = (character_data.attack_cooldown - delta_time).max(0.0);
        character_data.dodge_cooldown = (character_data.dodge_cooldown - delta_time).max(0.0);
    }
}
