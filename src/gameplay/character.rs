use bevy::prelude::*;

#[derive(Component)]
pub struct Character {
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub is_binded_by_skill: bool,
    pub skill_cooltimes_sec: Vec<f32>,
}
impl Character {
    pub fn new(hp: i32, max_hp: i32, mp: i32, max_mp: i32, skill_num: usize) -> Character {
        Character {
            hp,
            max_hp,
            mp,
            max_mp,
            is_binded_by_skill: false,
            skill_cooltimes_sec: vec![0.0; skill_num],
        }
    }
}
