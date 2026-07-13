use crate::gameplay::character::Character;
use crate::gameplay::*;
use crate::menu::settings::GameSettings;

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
    mut query: Query<(&mut Transform, &mut Character), With<Player>>,
) {
    let bindings = &settings.key_bindings;

    for (mut transform, mut character_data) in &mut query {
        if keys.just_pressed(bindings.skill_primary) && character_data.skill_cooltimes_sec[0] <= 0.0
        {
            character_data.skill_cooltimes_sec[0] = 0.0;
            transform.translation += Vec3::new(0.0, 1.0, 0.0);
            continue;
        }
        if keys.just_pressed(bindings.skill_secondary) && character_data.skill_cooltimes_sec[1] <= 0.0
        {
            character_data.skill_condition.skill_index = Some(1);
            character_data.skill_condition.time = 0.0;
            character_data.skill_cooltimes_sec[1] = 3.0;
            next_state.set(PlayerSkillBind::Binding);
            continue;
        }

        match character_data.skill_condition.skill_index {
            Some(1) => {
                let delta_time = time.delta_secs_f64();
                transform.translation += Vec3::new(0.0, 100.0 * delta_time as f32, 0.0);
                character_data.skill_condition.time += delta_time;
                if character_data.skill_condition.time > 3.0 {
                    character_data.skill_condition.skill_index = None;
                    next_state.set(PlayerSkillBind::NotBinding);
                }
            }
            _ => {}
        }
    }
}
