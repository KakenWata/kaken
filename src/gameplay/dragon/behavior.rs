use super::{AttackPattern, DragonAct, DragonBehavior};
use crate::gameplay::{Character, Dragon, PauseMenuState};
use bevy::prelude::*;
use rand::Rng;

pub fn update_dragon_behavior(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut dragon_query: Query<
        (&mut DragonBehavior, &Character, &mut super::DragonActCues),
        With<Dragon>,
    >,
) {
    if pause_menu.open {
        return;
    }

    for (mut behavior, character, mut cues) in dragon_query.iter_mut() {
        let dt = time.delta_secs();

        if behavior.cooldown_timer > 0.0 {
            behavior.cooldown_timer -= dt;
        }

        let hp_percent = character.hp as f32 / character.max_hp as f32;
        behavior.phase = if hp_percent <= 0.25 {
            3
        } else if hp_percent <= 0.5 {
            2
        } else {
            1
        };

        match behavior.state {
            super::DragonBehaviorState::Idle => {
                if behavior.cooldown_timer <= 0.0 {
                    if let Some((pattern, act)) = select_attack_pattern(&behavior)
                        .map(|(pattern, act)| (pattern.clone(), act))
                    {
                        if cfg!(debug_assertions) {
                            info!(
                                "dragon: next attack = {} (phase {}, cooldown {:.1}s)",
                                pattern.name,
                                behavior.phase,
                                pattern.cooldown * cooldown_scale(behavior.phase)
                            );
                        }
                        behavior.state = super::DragonBehaviorState::Telegraph(act);
                        behavior.state_timer = pattern.telegraph_duration;
                        cues.telegraph_done = false;
                        cues.attack_done = false;
                        cues.locked_target = None;
                    }
                }
            }
            super::DragonBehaviorState::Telegraph(act) => {
                behavior.state_timer -= dt;
                if behavior.state_timer <= 0.0 {
                    behavior.state = super::DragonBehaviorState::Attack(act);
                    cues.attack_done = false;
                    behavior.state_timer = get_pattern_by_act(&behavior, act)
                        .map(|pattern| pattern.attack_duration)
                        .unwrap_or(1.0);
                }
            }
            super::DragonBehaviorState::Attack(act) => {
                behavior.state_timer -= dt;
                if behavior.state_timer <= 0.0 {
                    behavior.state = super::DragonBehaviorState::Recover;
                    if let Some((recover_duration, cooldown)) = get_pattern_by_act(&behavior, act)
                        .map(|pattern| (pattern.recover_duration, pattern.cooldown))
                    {
                        behavior.state_timer = recover_duration;
                        behavior.cooldown_timer = cooldown * cooldown_scale(behavior.phase);
                    } else {
                        behavior.state_timer = 1.0;
                        behavior.cooldown_timer = 5.0;
                    }
                }
            }
            super::DragonBehaviorState::Recover | super::DragonBehaviorState::Stagger => {
                behavior.state_timer -= dt;
                if behavior.state_timer <= 0.0 {
                    behavior.state = super::DragonBehaviorState::Idle;
                }
            }
        }
    }
}

pub(crate) fn cooldown_scale(phase: u32) -> f32 {
    match phase {
        1 => 1.0,
        2 => 0.85,
        _ => 0.70,
    }
}

fn attack_weights(phase: u32) -> [f32; 3] {
    match phase {
        1 => [0.60, 0.25, 0.15],
        2 => [0.45, 0.30, 0.25],
        _ => [0.35, 0.30, 0.35],
    }
}

fn act_of(pattern: &AttackPattern) -> DragonAct {
    match pattern.name {
        "Charge" => DragonAct::Charge,
        "TailSweep" => DragonAct::TailSweep,
        _ => DragonAct::Breath,
    }
}

pub(crate) fn select_attack_pattern(
    behavior: &DragonBehavior,
) -> Option<(&AttackPattern, DragonAct)> {
    if behavior.attack_patterns.is_empty() {
        return None;
    }

    let weights = attack_weights(behavior.phase);
    let total: f32 = weights.iter().sum();
    let mut roll = rand::thread_rng().gen_range(0.0..total.max(f32::EPSILON));

    for (index, pattern) in behavior.attack_patterns.iter().enumerate() {
        let weight = weights.get(index).copied().unwrap_or(0.0);
        if roll < weight {
            return Some((pattern, act_of(pattern)));
        }
        roll -= weight;
    }

    behavior
        .attack_patterns
        .last()
        .map(|pattern| (pattern, act_of(pattern)))
}

pub(crate) fn get_pattern_by_act(
    behavior: &DragonBehavior,
    act: DragonAct,
) -> Option<&AttackPattern> {
    match act {
        DragonAct::Breath => behavior.attack_patterns.iter().find(|p| p.name == "Breath"),
        DragonAct::Charge => behavior.attack_patterns.iter().find(|p| p.name == "Charge"),
        DragonAct::TailSweep => behavior
            .attack_patterns
            .iter()
            .find(|p| p.name == "TailSweep"),
        _ => None,
    }
}
