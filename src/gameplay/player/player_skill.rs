use crate::gameplay::skill::*;
use crate::gameplay::*;

pub fn act_player_skill(mut commands: Commands, keys: Res<ButtonInput<KeyCode>>) {
    if keys.pressed(KeyCode::KeyG) {
        commands.run_system_cached(example_skill);
    }
    // if keys.pressed(KeyCode::KeyB) && character_data.skill_cooltimes_sec[1] <= 0.0 {
    //     commands.run_system_cached(example_skill2);
    // }
}
