use bevy::prelude::*;
#[derive(Component)]
pub struct Character {
    hp: i32,
    max_hp: i32,
    mp: i32,
    max_mp: i32,
}
