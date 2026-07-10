use bevy::prelude::*;
#[derive(Component)]
pub struct DamageArea {
    damage: i32,
    shape: DamageDetectionShape,
    team: Team,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum DamageDetectionShape {
    Ellipsoid,
    Cuboid,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Team {
    Player,
    Enemy,
}

pub fn damage_detection(
    mut characters: Query<(&mut super::Character, &Transform)>,
    mut damage_areas: Query<&mut DamageArea>,
) {
    for (character_data, transform) in &mut characters {
        for damage_area in &mut damage_areas {
            if character_data.team == damage_area.team {
                continue;
            }
            if match (character_data.damage_detection_shape, damage_area.shape) {
                (DamageDetectionShape::Cuboid, DamageDetectionShape::Cuboid) => {
                    todo!()
                }
                (DamageDetectionShape::Cuboid, DamageDetectionShape::Ellipsoid) => {
                    todo!()
                }
                (DamageDetectionShape::Ellipsoid, DamageDetectionShape::Cuboid) => {
                    todo!()
                }
                (DamageDetectionShape::Ellipsoid, DamageDetectionShape::Ellipsoid) => {
                    todo!()
                }
            } {}
        }
    }
}
