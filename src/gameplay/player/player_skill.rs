use crate::gameplay::{self, *};
use bevy::prelude::*;

pub fn act_player_skill(
    query: Query<(&mut Transform, &mut character::Character), With<Player>>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    if let Ok(transform, player_data) = query.single
}
