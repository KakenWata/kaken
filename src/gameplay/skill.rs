use crate::gameplay::character::*;
use crate::gameplay::*;

pub fn example_skill(mut query: Query<(&mut Transform, &mut Character), With<Player>>) {
    for (mut transform, mut character_data) in &mut query {
        if character_data.skill_cooltimes_sec[0] > 0.0 {
            break;
        };
        character_data.skill_cooltimes_sec[0] = 0.0; // Set the cooldown for the first skill to 0 seconds (ready to use)
        transform.translation += Vec3::new(0.0, 1.0, 0.0);
    }
}

pub fn decrease_cooltimes(
    mut query: Query<&mut Character>,
    time: Res<Time>,
    pause_menu_state: Res<crate::gameplay::PauseMenuState>,
) {
    //Decrease cooltimes only when pause menu isn't opening.
    if !(pause_menu_state.open) {
        for mut character_data in &mut query {
            for cooltime in &mut character_data.skill_cooltimes_sec {
                *cooltime -= time.delta_secs();
                if *cooltime < 0.0 {
                    *cooltime = 0.0;
                }
            }
        }
    }
}
