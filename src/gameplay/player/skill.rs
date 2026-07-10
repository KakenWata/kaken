use crate::gameplay::character::Character;
use crate::gameplay::*;

#[derive(States, Clone, Eq, PartialEq, Debug, Hash, Default)]
pub enum PlayerSkillBind {
    Binding,
    #[default]
    NotBinding,
}

pub fn act_player_skill(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut next_state: ResMut<NextState<PlayerSkillBind>>,
    mut query: Query<(&mut Transform, &mut Character), With<Player>>,
) {
    for (mut transform, mut character_data) in &mut query {
        if keys.just_pressed(KeyCode::KeyG) && character_data.skill_cooltimes_sec[0] <= 0.0 {
            character_data.skill_cooltimes_sec[0] = 0.0;
            transform.translation += Vec3::new(0.0, 1.0, 0.0);
            continue;
        }
        if keys.just_pressed(KeyCode::KeyB) && character_data.skill_cooltimes_sec[1] <= 0.0 {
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
