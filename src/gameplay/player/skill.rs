use crate::gameplay::character::{Character, CombatState};
use crate::gameplay::player::attack;
use crate::gameplay::sound::{play_combat_ice, play_sword_summon};
use crate::gameplay::*;
use crate::menu::settings::GameSettings;
use bevy::prelude::*;

#[derive(States, Clone, Eq, PartialEq, Debug, Hash, Default)]
pub enum PlayerSkillBind {
    Binding,
    #[default]
    NotBinding,
}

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
        // ============================================================
        // Skill A - Homing Ice Swords
        // ============================================================
        if keys.just_pressed(bindings.skill_primary)
            && character_data.magic_a_cooldown <= 0.0
            && character_data.combat_state == CombatState::Idle
        {
            character_data.magic_a_cooldown = character_data.magic_a_max_cooldown;
            character_data.combat_state = CombatState::CastingSkillA;

            // Play sword summon sound
            play_sword_summon(&sound_assets, &sound_settings, &audio);

            // Find Dragon target.
            // If there is no Dragon, use the player as a fallback.
            let target_entity = dragon_query.single().unwrap_or(player_entity);

            // Spawn 3 homing ice swords.
            //
            // Each sword gets a different index so that
            // they can spawn at slightly different positions.
            for sword_index in 0..3 {
                attack::spawn_homing_sword(
                    &mut commands,
                    &asset_server,
                    &transform,
                    target_entity,
                    sword_index,
                );
            }

            character_data.skill_condition.skill_index = Some(1);
            character_data.skill_condition.time = 0.0;

            next_state.set(PlayerSkillBind::Binding);

            continue;
        }

        // ============================================================
        // Skill B - Ice Range Attack
        // ============================================================
        if keys.just_pressed(bindings.skill_secondary)
            && character_data.magic_b_cooldown <= 0.0
            && character_data.combat_state == CombatState::Idle
        {
            character_data.magic_b_cooldown = character_data.magic_b_max_cooldown;
            character_data.combat_state = CombatState::CastingSkillB;

            // Play ice sound
            play_combat_ice(&sound_assets, &sound_settings, &audio);

            // Create ice range attack effect around player.
            //
            // This is currently only a visual placeholder.
            let _ice_effect = commands
                .spawn((
                    Transform::from_translation(transform.translation),
                    GlobalTransform::default(),
                ))
                .id();

            character_data.skill_condition.skill_index = Some(2);
            character_data.skill_condition.time = 0.0;

            next_state.set(PlayerSkillBind::Binding);

            continue;
        }

        // ============================================================
        // Handle skill states
        // ============================================================
        match character_data.skill_condition.skill_index {
            Some(1) => {
                // Skill A - Homing Ice Swords
                let delta_time = time.delta_secs_f64();

                character_data.skill_condition.time += delta_time;

                if character_data.skill_condition.time > 1.5 {
                    character_data.skill_condition.skill_index = None;
                    character_data.combat_state = CombatState::Idle;

                    next_state.set(PlayerSkillBind::NotBinding);
                }
            }

            Some(2) => {
                // Skill B - Ice Range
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
        // Skill cooldowns (legacy, keeping for compatibility)
        for cooldown in &mut character_data.skill_cooltimes_sec {
            *cooldown = (*cooldown - delta_time).max(0.0);
        }

        // Individual combat cooldowns
        character_data.attack_cooldown = (character_data.attack_cooldown - delta_time).max(0.0);
        character_data.magic_a_cooldown = (character_data.magic_a_cooldown - delta_time).max(0.0);
        character_data.magic_b_cooldown = (character_data.magic_b_cooldown - delta_time).max(0.0);
        character_data.guard_cooldown = (character_data.guard_cooldown - delta_time).max(0.0);
        character_data.sprint_cooldown = (character_data.sprint_cooldown - delta_time).max(0.0);
        character_data.dodge_cooldown = (character_data.dodge_cooldown - delta_time).max(0.0);
    }
}
