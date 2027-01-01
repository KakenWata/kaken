use super::{
    AttackPattern, BITE_SELECT_RANGE, DragonAct, DragonActCues, DragonBehavior,
    DragonBehaviorState, DragonSpawnIntro, STAGGER_CHANCE, STAGGER_COOLDOWN, STAGGER_DURATION,
};
use crate::gameplay::character::{BREAK_GAUGE_DECAY_PER_SEC, BREAK_GAUGE_MAX};
use crate::gameplay::{Character, Dragon, PauseMenuState, Player};
use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use rand::Rng;

fn telegraph_can_release(state_timer: f32, cues: &DragonActCues) -> bool {
    state_timer <= 0.0 && cues.telegraph_done
}

pub fn update_dragon_behavior(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    player_query: Query<(&GlobalTransform, &LinearVelocity), (With<Player>, Without<Dragon>)>,
    mut dragon_query: Query<
        (
            &Transform,
            &mut DragonBehavior,
            &Character,
            &mut super::DragonActCues,
        ),
        (With<Dragon>, Without<DragonSpawnIntro>),
    >,
) {
    if pause_menu.open {
        return;
    }

    let player_state = player_query.single().ok().map(|(transform, velocity)| {
        (
            transform.translation(),
            Vec2::new(velocity.x, velocity.z).length(),
        )
    });

    for (transform, mut behavior, character, mut cues) in dragon_query.iter_mut() {
        let dt = time.delta_secs();

        if behavior.cooldown_timer > 0.0 {
            behavior.cooldown_timer -= dt;
        }
        if behavior.grounded_timer > 0.0 {
            behavior.grounded_timer = (behavior.grounded_timer - dt).max(0.0);
        }
        // ポーズで止まる orbit_phase タイマー（M-2 修正）。
        // ポーズ中は update_dragon_behavior 自体が早期リターンするため、
        // ここに書くだけでポーズ中は進まない。
        behavior.orbit_phase += dt;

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
                    // 高さを含めるとドラゴン原点（足元より約9.5m上）との
                    // 3D距離が常に Bite の選択範囲を超えてしまうため、
                    // 足元同士の水平距離で判定する。
                    let distance_to_player = player_state.map(|(player, _)| {
                        let delta = transform.translation - player;
                        Vec2::new(delta.x, delta.z).length()
                    });
                    let height_delta =
                        player_state.map(|(player, _)| player.y - transform.translation.y);
                    let player_speed = player_state.map(|(_, speed)| speed).unwrap_or(0.0);
                    if let Some((pattern, act)) = select_attack_pattern(
                        &behavior,
                        distance_to_player,
                        height_delta,
                        player_speed,
                    )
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
                        begin_telegraph(&mut behavior, &mut cues, &pattern, act);
                    }
                }
            }
            super::DragonBehaviorState::Telegraph(act) => {
                behavior.state_timer -= dt;
                // 攻撃マーカーを生成するシステムがテレグラフを消費するまで、
                // 攻撃へ進めない（短いフレーム/大きなdeltaでも予兆を落とさない）。
                if telegraph_can_release(behavior.state_timer, &cues) {
                    behavior.state = super::DragonBehaviorState::Attack(act);
                    cues.attack_done = false;
                    cues.attack_cue_done = false;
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
                        let aggression = behavior.profile.phase_aggression
                            [behavior.phase.saturating_sub(1).min(2) as usize]
                            .max(0.1);
                        behavior.cooldown_timer =
                            cooldown * cooldown_scale(behavior.phase) / aggression;
                    } else {
                        behavior.state_timer = 1.0;
                        behavior.cooldown_timer = 5.0;
                    }
                }
            }
            super::DragonBehaviorState::Recover | super::DragonBehaviorState::Stagger => {
                let was_recover = matches!(behavior.state, super::DragonBehaviorState::Recover);
                behavior.state_timer -= dt;
                if behavior.state_timer <= 0.0 {
                    behavior.state = super::DragonBehaviorState::Idle;

                    // コンボチェイン（Phase2/3）: Recover 明けに確率で
                    // クールダウンを無視した連続攻撃へ直行する。
                    // 攻撃自体は必ずテレグラフから始まるため、
                    // プレイヤーには常に予告がある（公平性を維持）。
                    // Stagger（怯み）明けはチェインしない。
                    if was_recover
                        && crate::gameplay::combat::ENABLE_DRAGON_COMBO_CHAINS
                        && behavior.phase >= 2
                    {
                        let chance = if behavior.phase >= 3 {
                            COMBO_CHAIN_CHANCE_PHASE3
                        } else {
                            COMBO_CHAIN_CHANCE_PHASE2
                        };
                        if rand::thread_rng().gen_range(0.0..1.0) < chance {
                            let distance_to_player = player_state.map(|(player, _)| {
                                let delta = transform.translation - player;
                                Vec2::new(delta.x, delta.z).length()
                            });
                            let height_delta =
                                player_state.map(|(player, _)| player.y - transform.translation.y);
                            let player_speed = player_state.map(|(_, speed)| speed).unwrap_or(0.0);
                            if let Some((pattern, act)) = select_attack_pattern(
                                &behavior,
                                distance_to_player,
                                height_delta,
                                player_speed,
                            )
                            .map(|(pattern, act)| (pattern.clone(), act))
                            {
                                info!(
                                    "dragon: combo chain -> {} (phase {})",
                                    pattern.name, behavior.phase
                                );
                                begin_telegraph(&mut behavior, &mut cues, &pattern, act);
                            }
                        }
                    }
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
        (
            Entity,
            &mut Character,
            &mut DragonBehavior,
            &mut DragonActCues,
        ),
        (With<Dragon>, Without<DragonSpawnIntro>),
    >,
) {
    if pause_menu.open {
        return;
    }

    let dt = time.delta_secs();
    let mut rng = rand::thread_rng();

    for (entity, mut character, mut behavior, mut cues) in dragon_query.iter_mut() {
        if behavior.stagger_cooldown > 0.0 {
            behavior.stagger_cooldown -= dt;
        }

        // HPが減ったフレーム＝実際にダメージが適用されたフレーム。
        // 回復要素は無いので減少のみを「被弾」とみなす。
        let took_damage = behavior.last_hp > 0 && character.hp < behavior.last_hp;
        behavior.last_hp = character.hp;

        // Break gauge decays over time so follow-up pressure is required.
        character.break_gauge = (character.break_gauge - BREAK_GAUGE_DECAY_PER_SEC * dt).max(0.0);
        let break_ready = character.break_gauge >= BREAK_GAUGE_MAX;

        // Interrupt rule (blue telegraph): landing a hit while an
        // interruptible attack is still telegraphing staggers the dragon
        // before the attack is released — deterministic, no RNG.
        let interrupt_hit = took_damage
            && matches!(
                behavior.state,
                DragonBehaviorState::Telegraph(act) if act.is_interruptible()
            );

        if !break_ready
            && !interrupt_hit
            && !should_stagger(
                took_damage,
                behavior.stagger_cooldown,
                behavior.state,
                rng.gen_range(0.0..1.0),
            )
        {
            continue;
        }

        // 進行中の行動を中断して怯みに入る。
        behavior.state = DragonBehaviorState::Stagger;
        behavior.state_timer = STAGGER_DURATION;
        behavior.stagger_cooldown = STAGGER_COOLDOWN;
        // The break gauge is spent by the stagger itself.
        character.break_gauge = 0.0;
        cues.telegraph_done = false;
        cues.attack_done = false;
        cues.attack_cue_done = false;
        cues.locked_target = None;
        commands
            .entity(entity)
            .remove::<super::attack::DragonLunge>();
        commands
            .entity(entity)
            .remove::<super::attack::DragonSwoop>();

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

/// 重み: [Breath, Charge, TailSweep, Bite, Swoop]。
///
/// プレイヤーとの水平距離で重みを増減させ、各技が状況に応じて
/// 選ばれるようにする（距離が取れない場合は補正なし）：
/// - 密着時（`BITE_SELECT_RANGE` 以内）: 足元を薙ぐ TailSweep と
///   噛みつく Bite を厚くし、距離を詰める Charge/Swoop は控えめに。
/// - 離れている時: Breath を抑え、距離を詰める Charge/Swoop を優先し、
///   足元を薙ぐ TailSweep はほぼ出さない。
fn attack_weights(
    phase: u32,
    distance_to_player: Option<f32>,
    player_height_delta: Option<f32>,
    player_speed: f32,
    recent_acts: [Option<DragonAct>; 2],
    profile: &super::DragonBehaviorProfile,
) -> [f32; 5] {
    let close = distance_to_player
        .map(|distance| distance <= BITE_SELECT_RANGE)
        .unwrap_or(false);
    let far = distance_to_player
        .map(|distance| distance > BITE_SELECT_RANGE)
        .unwrap_or(false);

    let bite = if close {
        match phase {
            1 => 0.15,
            2 => 0.25,
            _ => 0.34,
        }
    } else {
        0.0
    };

    // 尻尾払いはゾーン中心がプレイヤー方向へ range*0.7 寄り半径 range の
    // 円なので、実効射程は遠距離でも十分ある。密着時に厚くするが、
    // 遠距離でも封じない（×0.4 ではほぼ選ばれず「技が存在しない」状態に
    // なっていた）。
    let (mut breath, mut charge, mut tail, mut swoop) = match phase {
        1 => (0.55, 0.15, 0.17, 0.12),
        2 => (0.45, 0.15, 0.16, 0.18),
        _ => (0.38, 0.13, 0.16, 0.22),
    };

    if close {
        tail *= 1.8;
        charge *= 0.6;
        breath *= 0.85;
        swoop *= 0.8;
    } else if far {
        charge *= 2.2;
        tail *= 0.35;
        breath *= 0.55;
        swoop *= 1.8;
    }

    // 空中の相手には追尾が弱い地上突進を減らし、ブレスを選びやすくする。
    // 逆にドラゴンが高所なら、着地して距離を詰める急降下を選びやすくする。
    if let Some(height_delta) = player_height_delta {
        if height_delta > 2.5 {
            breath *= 1.4;
            charge *= 0.65;
            swoop *= 0.75;
        } else if height_delta < -2.5 {
            swoop *= 1.5;
        }
    }

    // 走って距離を作る相手には、予測不能な先読みではなく接近技の比率で応答。
    if player_speed >= profile.moving_player_speed_threshold {
        breath *= 0.75;
        charge *= 1.35;
        swoop *= 1.25;
    }

    let mut weights = [
        breath * profile.aerial_attack_bias.max(0.0),
        charge * profile.ground_attack_bias.max(0.0),
        tail * profile.ground_attack_bias.max(0.0),
        bite * profile.ground_attack_bias.max(0.0),
        swoop * profile.aerial_attack_bias.max(0.0),
    ];
    for (index, recent_act) in recent_acts.into_iter().enumerate() {
        let Some(act) = recent_act else {
            continue;
        };
        let act_index = match act {
            DragonAct::Breath => 0,
            DragonAct::Charge => 1,
            DragonAct::TailSweep => 2,
            DragonAct::Bite => 3,
            DragonAct::Swoop => 4,
            _ => continue,
        };
        weights[act_index] *= if index == 0 { 0.35 } else { 0.65 };
    }
    weights
}

/// Recover 明けのコンボチェイン発動確率。
/// Phase2 は抑えめ、Phase3（瀕死）でやや積極的にする。
const COMBO_CHAIN_CHANCE_PHASE2: f32 = 0.30;
const COMBO_CHAIN_CHANCE_PHASE3: f32 = 0.45;

/// テレグラフ状態へ遷移し、攻撃に必要なタイマーとキューを初期化する。
/// 通常の Idle→Telegraph と コンボチェインの Recover→Telegraph で共用。
fn begin_telegraph(
    behavior: &mut DragonBehavior,
    cues: &mut DragonActCues,
    pattern: &AttackPattern,
    act: DragonAct,
) {
    behavior.state = super::DragonBehaviorState::Telegraph(act);
    behavior.state_timer = pattern.telegraph_duration;
    behavior.recent_acts[1] = behavior.recent_acts[0];
    behavior.recent_acts[0] = Some(act);
    // 地上に留まる時間を確保する。ブレスは飛行し続ける
    // ため 0、その他の技は「テレグラフ〜回復の全工程＋
    // 余韻」の時間だけ接地タイマーを積む。
    // Swoop は攻撃末尾で着地するため同じ扱いでよい
    // （飛行中は altitude_target_offset が高度を握る）。
    behavior.grounded_timer = if act == DragonAct::Breath {
        0.0
    } else {
        pattern.telegraph_duration
            + pattern.attack_duration
            + pattern.recover_duration
            + behavior.profile.grounded_dwell
    };
    cues.telegraph_done = false;
    cues.attack_done = false;
    cues.attack_cue_done = false;
    cues.locked_target = None;
}

fn act_of(pattern: &AttackPattern) -> DragonAct {
    match pattern.name {
        "Charge" => DragonAct::Charge,
        "TailSweep" => DragonAct::TailSweep,
        "Bite" => DragonAct::Bite,
        "Swoop" => DragonAct::Swoop,
        _ => DragonAct::Breath,
    }
}

pub(crate) fn select_attack_pattern(
    behavior: &DragonBehavior,
    distance_to_player: Option<f32>,
    player_height_delta: Option<f32>,
    player_speed: f32,
) -> Option<(&AttackPattern, DragonAct)> {
    if behavior.attack_patterns.is_empty() {
        return None;
    }

    let weights = attack_weights(
        behavior.phase,
        distance_to_player,
        player_height_delta,
        player_speed,
        behavior.recent_acts,
        &behavior.profile,
    );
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
        DragonAct::Bite => behavior.attack_patterns.iter().find(|p| p.name == "Bite"),
        DragonAct::Swoop => behavior.attack_patterns.iter().find(|p| p.name == "Swoop"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telegraph_waits_until_its_marker_has_been_spawned() {
        let mut cues = DragonActCues::default();
        assert!(!telegraph_can_release(0.0, &cues));

        cues.telegraph_done = true;
        assert!(!telegraph_can_release(0.01, &cues));
        assert!(telegraph_can_release(0.0, &cues));
    }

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

    /// 距離に応じて技の重みが変わり、Charge/TailSweep が
    /// 実際に選択されることを確認する回帰テスト。
    /// 過去にこれらがほぼ選ばれず「AIに組み込まれていない」
    /// 状態だったため、分布を直接検証する。
    #[test]
    fn distance_aware_weights_make_ground_attacks_selectable() {
        let profile = crate::gameplay::dragon::DragonBehaviorProfile::default();
        // 密着時：TailSweep の重みが Charge を上回る。
        let close = attack_weights(
            1,
            Some(BITE_SELECT_RANGE),
            Some(0.0),
            0.0,
            [None; 2],
            &profile,
        );
        assert!(
            close[2] > close[1],
            "close: tail={:?} charge={:?}",
            close[2],
            close[1]
        );
        // 遠距離時：Charge の重みが TailSweep を上回る。
        let far = attack_weights(
            1,
            Some(BITE_SELECT_RANGE + 10.0),
            Some(0.0),
            0.0,
            [None; 2],
            &profile,
        );
        assert!(
            far[1] > far[2],
            "far: charge={:?} tail={:?}",
            far[1],
            far[2]
        );
        for phase in 1..=3 {
            let far = attack_weights(
                phase,
                Some(BITE_SELECT_RANGE + 10.0),
                Some(0.0),
                0.0,
                [None; 2],
                &profile,
            );
            assert!(
                far[1] + far[4] > far[0],
                "phase {phase}: closing attacks should outweigh breath at range"
            );
        }
        // プレイヤーが取れない場合は Bite を出さない。
        assert_eq!(
            attack_weights(1, None, None, 0.0, [None; 2], &profile)[3],
            0.0
        );

        let recent_breath = attack_weights(
            1,
            Some(20.0),
            Some(0.0),
            0.0,
            [Some(DragonAct::Breath), None],
            &profile,
        );
        assert!(recent_breath[0] < far[0]);

        let moving_player = attack_weights(
            1,
            Some(20.0),
            Some(0.0),
            profile.moving_player_speed_threshold + 1.0,
            [None; 2],
            &profile,
        );
        assert!(moving_player[1] > far[1]);
        assert!(moving_player[0] < far[0]);

        let airborne_player = attack_weights(1, Some(20.0), Some(4.0), 0.0, [None; 2], &profile);
        assert!(airborne_player[0] > far[0]);

        let ground_focused_profile = crate::gameplay::dragon::DragonBehaviorProfile {
            ground_attack_bias: 2.0,
            ..crate::gameplay::dragon::DragonBehaviorProfile::default()
        };
        let ground_focused = attack_weights(
            1,
            Some(20.0),
            Some(0.0),
            0.0,
            [None; 2],
            &ground_focused_profile,
        );
        assert_eq!(ground_focused[0], far[0]);
        assert_eq!(ground_focused[4], far[4]);
        assert!(ground_focused[1] > far[1]);

        let aerial_focused_profile = crate::gameplay::dragon::DragonBehaviorProfile {
            aerial_attack_bias: 2.0,
            ..crate::gameplay::dragon::DragonBehaviorProfile::default()
        };
        let aerial_focused = attack_weights(
            1,
            Some(20.0),
            Some(0.0),
            0.0,
            [None; 2],
            &aerial_focused_profile,
        );
        assert!(aerial_focused[0] > far[0]);
        assert_eq!(aerial_focused[1], far[1]);

        // 実際の選択で両技が出ること（遠距離で Charge、密着で TailSweep）。
        let behavior = DragonBehavior::default();
        let mut charge_count = 0usize;
        let mut tail_count = 0usize;
        for _ in 0..5000 {
            if let Some((pattern, _)) =
                select_attack_pattern(&behavior, Some(BITE_SELECT_RANGE + 10.0), Some(0.0), 0.0)
            {
                if pattern.name == "Charge" {
                    charge_count += 1;
                }
            }
            if let Some((pattern, _)) = select_attack_pattern(&behavior, Some(3.0), Some(0.0), 0.0)
            {
                if pattern.name == "TailSweep" {
                    tail_count += 1;
                }
            }
        }
        assert!(
            charge_count > 200,
            "Charge selected only {charge_count}/5000 at range"
        );
        assert!(
            tail_count > 200,
            "TailSweep selected only {tail_count}/5000 up close"
        );
    }
}
