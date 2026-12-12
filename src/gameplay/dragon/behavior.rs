use super::{
    AttackPattern, DragonAct, DragonActCues, DragonBehavior, DragonBehaviorState,
    STAGGER_CHANCE, STAGGER_COOLDOWN, STAGGER_DURATION,
};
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

/// 被弾時に確率で怯み（Stagger）へ遷移させる。
///
/// Stagger は「攻撃を中断できる隙」を作るためのリアクション。
/// HP の減少で実ダメージを検出する（`damage_detection_total` は
/// `damage_detection` が同フレーム内に消費するため、HP差分の方が確実）。
/// 怯み中はテレグラフが不発になり、突進中なら `DragonLunge` を外して
/// その場で硬直する。既に Stagger 中の再被弾ではタイマーを延長しない。
pub fn update_dragon_stagger(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut commands: Commands,
    mut dragon_query: Query<
        (Entity, &Character, &mut DragonBehavior, &mut DragonActCues),
        With<Dragon>,
    >,
) {
    if pause_menu.open {
        return;
    }

    let dt = time.delta_secs();
    let mut rng = rand::thread_rng();

    for (entity, character, mut behavior, mut cues) in dragon_query.iter_mut() {
        if behavior.stagger_cooldown > 0.0 {
            behavior.stagger_cooldown -= dt;
        }

        // HPが減ったフレーム＝実際にダメージが適用されたフレーム。
        // 回復要素は無いので減少のみを「被弾」とみなす。
        let took_damage = behavior.last_hp > 0 && character.hp < behavior.last_hp;
        behavior.last_hp = character.hp;

        if !should_stagger(
            took_damage,
            behavior.stagger_cooldown,
            behavior.state,
            rng.gen_range(0.0..1.0),
        ) {
            continue;
        }

        // 進行中の行動を中断して怯みに入る。
        behavior.state = DragonBehaviorState::Stagger;
        behavior.state_timer = STAGGER_DURATION;
        behavior.stagger_cooldown = STAGGER_COOLDOWN;
        cues.telegraph_done = false;
        cues.attack_done = false;
        cues.locked_target = None;
        commands
            .entity(entity)
            .remove::<super::attack::DragonLunge>();

        info!("[Dragon] staggered by hit (hp={})", character.hp);
    }
}

/// 怯みへ遷移すべきかの判定（純粋関数・テスト用に抽出）。
/// 実被弾・クールダウン明け・Stagger中でない・乱数が確率未満、の全てを満たす。
fn should_stagger(
    took_damage: bool,
    stagger_cooldown: f32,
    state: DragonBehaviorState,
    roll: f32,
) -> bool {
    took_damage
        && stagger_cooldown <= 0.0
        && state != DragonBehaviorState::Stagger
        && roll < STAGGER_CHANCE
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stagger_requires_real_damage_and_ready_cooldown() {
        // 被弾なしでは絶対に怯まない。
        assert!(!should_stagger(false, 0.0, DragonBehaviorState::Idle, 0.0));
        // クールダウン中は怯まない。
        assert!(!should_stagger(true, 1.0, DragonBehaviorState::Idle, 0.0));
        // Stagger 中の再被弾では怯まない（タイマー延長しない）。
        assert!(!should_stagger(
            true,
            0.0,
            DragonBehaviorState::Stagger,
            0.0
        ));
        // 確率判定：閾値未満で怯み、以上で怯まない。
        assert!(should_stagger(
            true,
            0.0,
            DragonBehaviorState::Idle,
            STAGGER_CHANCE - 0.01
        ));
        assert!(!should_stagger(
            true,
            0.0,
            DragonBehaviorState::Idle,
            STAGGER_CHANCE
        ));
        // テレグラフ・攻撃中でも被弾すれば怯み得る（攻撃中断が目的）。
        assert!(should_stagger(
            true,
            0.0,
            DragonBehaviorState::Telegraph(DragonAct::Charge),
            0.0
        ));
        assert!(should_stagger(
            true,
            0.0,
            DragonBehaviorState::Attack(DragonAct::Breath),
            0.0
        ));
    }
}
