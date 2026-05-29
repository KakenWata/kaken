use crate::gameplay::character::*;
use bevy::prelude::*;

pub fn example_skill(transform: Mut<'_, Transform>) {
    //character.mp -= 10;
    transform.translation += Vec3::new(0.0, 1.0, 0.0);
}
