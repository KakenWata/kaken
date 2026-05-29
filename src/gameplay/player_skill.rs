use crate::gameplay::{self, *};
use bevy::prelude::*;

pub fn act_player_skill(
    //query: Query<(&mut Transform, &mut character::Character), With<Player>>,
    mut query: Query<&mut Transform, With<Player>>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    if let Ok(transform) = query.single_mut() {
        if keys.pressed(KeyCode::KeyG) {
            skill::example_skill(transform);
        }
    }
}
