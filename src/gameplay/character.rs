use bevy::prelude::*;
pub mod damage;

#[derive(Component)]
pub struct Character {
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub is_binded_by_skill: bool,
    pub skill_cooltimes_sec: Vec<f32>,
    pub skill_condition: SkillCondition,
    pub damage_detection_scale: Vec3,
    pub damage_detection_shape: damage::DamageDetectionShape,
    pub team: damage::Team,
}
impl Character {
    pub fn new(
        hp: i32,
        max_hp: i32,
        mp: i32,
        max_mp: i32,
        skill_num: usize,
        damage_detection_scale: Vec3,
        damage_detection_shape: damage::DamageDetectionShape,
        team: damage::Team,
    ) -> Character {
        Character {
            hp,
            max_hp,
            mp,
            max_mp,
            is_binded_by_skill: false,
            skill_cooltimes_sec: vec![0.0; skill_num],
            skill_condition: SkillCondition {
                time: 0.0,
                skill_index: None,
            },
            damage_detection_scale,
            damage_detection_shape,
            team,
        }
    }
}

pub struct SkillCondition {
    pub time: f64,
    pub skill_index: Option<usize>,
}
