use bevy::prelude::*;
pub mod damage;



#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatState {
    Idle,
    Attacking,
    Guarding,
    Dodging,
    CastingSkillA,
    CastingSkillB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardLevel {
    None,
    Level1, // 20% damage reduction
    Level2, // 50% damage reduction
    Level3, // 100% damage reduction
}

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
    pub team: damage::Team,
    pub invincibility_timer: Timer,
    pub damage_detection_total: i32, // Total damage of hitting damage detections.

    // Combat system fields
    pub combat_state: CombatState,
    pub guard_level: GuardLevel,
    pub guard_charge_time: f32,
    pub attack_cooldown: f32,
    pub attack_max_cooldown: f32,
    pub magic_a_cooldown: f32,
    pub magic_a_max_cooldown: f32,
    pub magic_b_cooldown: f32,
    pub magic_b_max_cooldown: f32,
    pub guard_cooldown: f32,
    pub guard_max_cooldown: f32,
    pub sprint_cooldown: f32,
    pub sprint_max_cooldown: f32,
    pub dodge_cooldown: f32,
    pub dodge_direction: Option<Vec3>,
    pub is_invincible: bool,
}

impl Character {
    pub fn new(
        hp: i32,
        max_hp: i32,
        mp: i32,
        max_mp: i32,
        skill_num: usize,
        damage_detection_scale: Vec3,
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
            team,
            invincibility_timer: Timer::new(std::time::Duration::new(0, 0), TimerMode::Once),
            damage_detection_total: 0,

            // Combat system initialization
            combat_state: CombatState::Idle,
            guard_level: GuardLevel::None,
            guard_charge_time: 0.0,
            attack_cooldown: 0.0,
            attack_max_cooldown: 0.5,
            magic_a_cooldown: 0.0,
            magic_a_max_cooldown: 3.0,
            magic_b_cooldown: 0.0,
            magic_b_max_cooldown: 5.0,
            guard_cooldown: 0.0,
            guard_max_cooldown: 0.0,
            sprint_cooldown: 0.0,
            sprint_max_cooldown: 0.0,
            dodge_cooldown: 0.0,
            dodge_direction: None,
            is_invincible: false,
        }
    }
}

pub fn calculate_guard_damage_reduction(guard_level: GuardLevel) -> f32 {
    match guard_level {
        GuardLevel::None => 0.0,
        GuardLevel::Level1 => 0.2,
        GuardLevel::Level2 => 0.5,
        GuardLevel::Level3 => 1.0,
    }
}

pub struct SkillCondition {
    pub time: f64,
    pub skill_index: Option<usize>,
}
