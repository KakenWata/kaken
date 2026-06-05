use crate::gameplay::*;

pub fn act_player_skill(
    mut query: Query<(&mut Transform, &mut character::Character), With<Player>>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    for (transform, character_data) in &mut query {
        if keys.pressed(KeyCode::KeyG) && character_data.skill_cooltimes_sec[0] <= 0.0 {
            skill::example_skill(transform, character_data);
        }
    }
}
