use super::character::*;
use bevy::prelude::*;

fn example_skill(transform: &mut Transform, character: &mut Character) {
    character.mp -= 10;
    transform.translation += Vec3(0.0, 1.0, 0.0);
}
