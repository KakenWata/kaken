use crate::gameplay::character::*;
use crate::gameplay::*;

pub fn decrease_cooltimes(
    mut query: Query<&mut Character>,
    time: Res<Time>,
    pause_menu_state: Res<crate::gameplay::PauseMenuState>,
) {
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
