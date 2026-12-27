//! コンバット状態・アニメーション再生・入力バッファを可視化する
//! 開発者向けデバッグHUD。
//!
//! 設定 Dev タブの「コンバットデバッグ」トグル
//! （`GameSettings::show_combat_debug`）で表示/非表示を切り替える。
//! 通常プレイでは非表示。表示する値は全て実行時のゲーム状態・
//! アニメーションプレイヤー・入力状態から取得しており、
//! 固定文字列や推測値は使わない。

use bevy::prelude::*;

use super::debug_column::DebugOverlayColumn;
use crate::gameplay::character::{
    CombatState, DODGE_ACTIVE_SECS, DefenseResultKind, JUST_DODGE_WINDOW_SECS,
};
use crate::gameplay::ik::IkState;
use crate::gameplay::player::animation::{
    PlayerAnimationKind, attack_clip_kind, collect_descendants, kind_of_node,
};
use crate::gameplay::player::attack::SwordAttack;
use crate::gameplay::player::weapon::HeldSword;
use crate::gameplay::{
    Character, Dragon, DragonAct, DragonAttack, DragonBehavior, DragonBehaviorState, DragonSwoop,
    PauseMenuState, Player, PlayerAnimations, get_pattern_by_act,
};
use crate::menu::settings::GameSettings;

#[derive(Component)]
pub(crate) struct CombatDebugRoot;

#[derive(Component)]
pub(crate) struct CombatDebugText;

pub(crate) fn setup_combat_debug_overlay(
    mut commands: Commands,
    settings: Res<GameSettings>,
    columns: Query<Entity, With<DebugOverlayColumn>>,
) {
    let visibility = if settings.show_combat_debug {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    // 右上カラムがあれば子にして縦積みに参加させる。
    // カラムが無い場合（単体テスト等）は従来通り右上に絶対配置する。
    let in_column = columns.single().is_ok();
    let root_id = {
        let mut root = commands.spawn((
            CombatDebugRoot,
            Node {
                position_type: if in_column {
                    PositionType::Relative
                } else {
                    PositionType::Absolute
                },
                top: if in_column { Val::Auto } else { Val::Px(16.0) },
                right: if in_column { Val::Auto } else { Val::Px(16.0) },
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            visibility,
            BorderColor::all(Color::srgba(0.2, 0.7, 0.75, 0.55)),
            BackgroundColor(Color::srgba(0.03, 0.07, 0.08, 0.8)),
            ZIndex(100),
        ));
        root.with_children(|root| {
            root.spawn((
                CombatDebugText,
                Text::new("Combat: --"),
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(Color::srgba(0.75, 0.95, 0.95, 0.95)),
            ));
        });
        root.id()
    };
    if let Ok(column) = columns.single() {
        commands.entity(root_id).insert(ChildOf(column));
    }
}

pub(crate) fn sync_combat_debug_visibility(
    settings: Res<GameSettings>,
    mut query: Query<&mut Visibility, With<CombatDebugRoot>>,
) {
    if !settings.is_changed() {
        return;
    }

    for mut visibility in &mut query {
        *visibility = if settings.show_combat_debug {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

fn combat_state_label(state: CombatState) -> &'static str {
    match state {
        CombatState::Idle => "待機",
        CombatState::Attacking => "攻撃中",
        CombatState::Dodging => "回避",
        CombatState::CastingSkillA => "詠唱A",
        CombatState::CastingSkillB => "詠唱B",
    }
}

fn dragon_act_label(act: DragonAct) -> &'static str {
    match act {
        DragonAct::Idle => "待機",
        DragonAct::Telegraph => "予兆",
        DragonAct::Breath => "ブレス",
        DragonAct::Charge => "突進",
        DragonAct::TailSweep => "尻尾払い",
        DragonAct::Bite => "噛みつき",
        DragonAct::Swoop => "急降下",
        DragonAct::Stagger => "怯み",
        DragonAct::Recover => "硬直",
    }
}

fn dragon_state_label(state: DragonBehaviorState) -> String {
    match state {
        DragonBehaviorState::Idle => "待機".to_string(),
        DragonBehaviorState::Telegraph(act) => {
            format!("予兆({})", dragon_act_label(act))
        }
        DragonBehaviorState::Attack(act) => {
            format!("攻撃({})", dragon_act_label(act))
        }
        DragonBehaviorState::Recover => "回復".to_string(),
        DragonBehaviorState::Stagger => "怯み".to_string(),
    }
}

/// 攻撃の属性を日本語ラベルで返す（パリィ可否・色の対応）。
fn act_attribute_label(act: DragonAct) -> &'static str {
    if act.is_parryable() {
        "パリィ可（黄）"
    } else if act.is_interruptible() {
        "中断可（青）"
    } else {
        "パリィ不可（赤）"
    }
}

fn defense_result_label(kind: DefenseResultKind) -> &'static str {
    match kind {
        DefenseResultKind::ParrySuccess => "パリィ成功",
        DefenseResultKind::ParryWhiff => "パリィ空振り",
        DefenseResultKind::ParryBlocked => "パリィ不可攻撃",
        DefenseResultKind::JustDodge => "ジャスト回避",
        DefenseResultKind::Dodge => "通常回避",
        DefenseResultKind::Hurt => "被弾",
        DefenseResultKind::StaminaDepleted => "スタミナ枯渇",
        DefenseResultKind::InterruptSuccess => "中断成功",
        DefenseResultKind::BreakTriggered => "ブレイク発動",
        DefenseResultKind::CounterHit => "カウンター",
    }
}

/// 攻撃サイクル（予兆→判定）の経過をASCIIバーで描くタイムライン。
/// 幅40。`│` が予兆/判定の境界、`█` が経過済み、`░` が未到来。
/// アニメーションと実際の判定タイミングのズレを目視確認するためのもの。
fn attack_timeline(elapsed_cycle: f32, cycle_total: f32, telegraph_total: f32) -> String {
    const WIDTH: usize = 40;
    if cycle_total <= f32::EPSILON {
        return String::new();
    }
    let boundary = ((telegraph_total / cycle_total) * WIDTH as f32)
        .round()
        .clamp(1.0, (WIDTH - 1) as f32) as usize;
    let filled = ((elapsed_cycle / cycle_total) * WIDTH as f32)
        .round()
        .clamp(0.0, WIDTH as f32) as usize;
    let mut bar = String::with_capacity(WIDTH + 2);
    bar.push('[');
    for i in 0..WIDTH {
        if i == boundary {
            bar.push('│');
        } else {
            bar.push(if i < filled { '█' } else { '░' });
        }
    }
    bar.push(']');
    bar
}

fn anim_kind_label(kind: PlayerAnimationKind) -> &'static str {
    match kind {
        PlayerAnimationKind::Idle => "待機",
        PlayerAnimationKind::Walk => "歩行",
        PlayerAnimationKind::Sprint => "走行",
        PlayerAnimationKind::Run => "走行(連続)",
        PlayerAnimationKind::SprintLeft => "左ダッシュ",
        PlayerAnimationKind::JogDiagonal => "斜め走",
        PlayerAnimationKind::SideStep => "横移動",
        PlayerAnimationKind::Jump => "ジャンプ",
        PlayerAnimationKind::Roll => "回避",
        PlayerAnimationKind::Guard => "パリィ構え",
        PlayerAnimationKind::Cast => "詠唱",
        PlayerAnimationKind::AttackSlash1 => "攻撃Slash1",
        PlayerAnimationKind::AttackSlash3 => "攻撃Slash3",
        PlayerAnimationKind::AttackSlash4 => "攻撃Slash4",
        PlayerAnimationKind::AttackSlash5 => "攻撃Slash5",
        PlayerAnimationKind::AttackHeavy => "攻撃Heavy",
        PlayerAnimationKind::AttackImpact => "攻撃Impact",
        PlayerAnimationKind::AttackSpin => "攻撃Spin",
        PlayerAnimationKind::AttackSlide => "攻撃Slide",
        PlayerAnimationKind::AttackJump => "攻撃Jump",
        PlayerAnimationKind::Hurt => "被弾",
        PlayerAnimationKind::Death => "死亡",
    }
}

/// 直近に優勢だったアニメーションクリップを覚えておき、
/// 遷移元→遷移先を表示するためのローカル状態。
type LastDominantAnim = Option<PlayerAnimationKind>;

/// コンバット診断テキストを毎フレーム更新する。
/// 値が変わった時だけ Text を書き換える。
pub(crate) fn update_combat_debug(
    settings: Res<GameSettings>,
    mouse: Res<ButtonInput<MouseButton>>,
    pause_menu: Option<Res<PauseMenuState>>,
    animations: Option<Res<PlayerAnimations>>,
    mut last_dominant: Local<LastDominantAnim>,
    mut text_query: Query<&mut Text, With<CombatDebugText>>,
    player_query: Query<
        (
            Entity,
            &Character,
            &GlobalTransform,
            &Children,
            Option<&IkState>,
        ),
        With<Player>,
    >,
    children_query: Query<&Children>,
    attack_query: Query<(&SwordAttack, &HeldSword)>,
    anim_players: Query<&AnimationPlayer>,
    dragon_query: Query<(&DragonBehavior, &GlobalTransform), With<Dragon>>,
    hitbox_query: Query<(), Or<(With<DragonAttack>, With<DragonSwoop>)>>,
) {
    if !settings.show_combat_debug {
        return;
    }

    let Some((player_entity, character, player_transform, children, ik_state)) =
        player_query.iter().next()
    else {
        for mut label in &mut text_query {
            let text = "Combat: (ゲーム外)".to_string();
            if label.0 != text {
                **label = text;
            }
        }
        return;
    };

    // このプレイヤーの進行中の近接攻撃（SwordAttack は剣エンティティ側に付く）。
    let attack = attack_query
        .iter()
        .find(|(_, held)| held.player == player_entity)
        .map(|(attack, _)| attack);

    // ---- 戦闘状態セクション ----
    let mut combat_lines = format!(
        "【戦闘状態】\n状態: {}",
        combat_state_label(character.combat_state)
    );
    combat_lines.push_str(&format!(
        "\nコンボ段階: {}  連撃数: {}",
        character.combo_step, character.attack_chain_count
    ));
    combat_lines.push_str(&format!("\nコンボ残時間: {:.2}s", character.combo_timer));

    if let Some(attack) = attack {
        let progress = attack.timer.fraction();
        let clip_duration = attack.clip.duration();
        let elapsed = attack.timer.elapsed_secs();
        combat_lines.push_str(&format!(
            "\n攻撃: {:?} 進行 {:.0}%  残 {:.2}s",
            attack.clip,
            progress * 100.0,
            (clip_duration - elapsed).max(0.0)
        ));
        combat_lines.push_str(&format!(
            "\nヒット登録: {}",
            if attack.combo_registered {
                "済"
            } else {
                "未"
            }
        ));

        // キャンセル可否：バッファがあればヒットウィンドウ後に
        // 早期終了できる。無くてもタイマー終了で自然に終わる
        // （バッファ済み入力があれば終了フレームで即チェイン）。
        let cancel_at = attack.clip.cancel_progress();
        let can_cancel_now = progress > cancel_at;
        combat_lines.push_str(&format!(
            "\nキャンセル帯: {} (進行度>{:.0}%)",
            if can_cancel_now {
                "到達"
            } else {
                "未到達"
            },
            cancel_at * 100.0
        ));
        if character.attack_input_buffer_remaining > 0.0 {
            combat_lines.push_str("\nバッファ入力: あり（次攻撃へ予約済み）");
        } else {
            combat_lines.push_str("\nバッファ入力: なし");
        }
        let chain_now = character.attack_input_buffer_remaining > 0.0 || can_cancel_now;
        combat_lines.push_str(&format!(
            "\nコンボ継続: {}",
            if chain_now {
                "可能"
            } else if can_cancel_now {
                "入力待ち"
            } else {
                "不可（回復中）"
            }
        ));
        combat_lines.push_str(&format!(
            "\nアイドル復帰: {}",
            if character.attack_input_buffer_remaining > 0.0 {
                "チェイン予定（復帰しない）"
            } else {
                "終了後に復帰"
            }
        ));
    } else {
        combat_lines.push_str("\n攻撃: なし");
        combat_lines.push_str("\nバッファ入力: なし");
        combat_lines.push_str("\nコンボ継続: 非攻撃中");
        combat_lines.push_str("\nアイドル復帰: 現在アイドル系");
    }

    // ---- パリィ状態 ----
    combat_lines.push_str(&format!(
        "\nパリィ窓: {}  クールダウン: {:.2}s",
        if character.parry_window > 0.0 {
            format!("開放中 残{:.2}s", character.parry_window)
        } else {
            "なし".to_string()
        },
        character.parry_cooldown
    ));
    combat_lines.push_str(&format!(
        "\nスタミナ: {:.0}/{:.0}  硬直: {:.2}s",
        character.parry_stamina,
        crate::gameplay::character::PARRY_STAMINA_MAX,
        character.parry_recovery
    ));
    combat_lines.push_str(&format!(
        "\n反撃窓: {}  リアクター: {:.0}",
        if character.parry_counter_timer > 0.0 {
            format!("残{:.2}s", character.parry_counter_timer)
        } else {
            "なし".to_string()
        },
        character.reactor_gauge
    ));
    if character.pending_unparryable {
        combat_lines.push_str("\n保留ダメージ: パリィ不可を含む");
    }

    // ---- 防御判定セクション（回避・ジャスト回避・直近の判定結果）----
    let dodge_label = match character.combat_state {
        CombatState::Dodging => {
            let just_remaining =
                character.dodge_timer - (DODGE_ACTIVE_SECS - JUST_DODGE_WINDOW_SECS);
            if just_remaining > 0.0 {
                format!(
                    "回避中 残{:.2}s | ジャスト窓 残{:.2}s",
                    character.dodge_timer, just_remaining
                )
            } else {
                format!("回避中 残{:.2}s | ジャスト窓外", character.dodge_timer)
            }
        }
        _ => "なし".to_string(),
    };
    combat_lines.push_str(&format!("\n回避: {}", dodge_label));
    if let Some(kind) = character.last_defense_result {
        combat_lines.push_str(&format!(
            "\n最後の判定: {} (残{:.1}s)",
            defense_result_label(kind),
            character.last_defense_timer
        ));
    } else {
        combat_lines.push_str("\n最後の判定: なし");
    }

    // ---- ドラゴン攻撃セクション（タイミング分析用）----
    let mut dragon_lines = String::from("【ドラゴン攻撃】");
    if let Some((behavior, dragon_transform)) = dragon_query.iter().next() {
        dragon_lines.push_str(&format!("\n状態: {}", dragon_state_label(behavior.state)));

        // 攻撃サイクル（予兆→判定）の経過をタイムラインで可視化する。
        // state_timer は現在フェーズの残り時間なので、パターンの
        // telegraph/attack 時間と突き合わせてサイクル全体の経過を復元する。
        let (act, phase) = match behavior.state {
            DragonBehaviorState::Telegraph(act) => (Some(act), 0),
            DragonBehaviorState::Attack(act) => (Some(act), 1),
            _ => (None, -1),
        };
        if let Some(act) = act {
            let pattern = get_pattern_by_act(behavior, act);
            let telegraph_total = pattern.map(|p| p.telegraph_duration).unwrap_or(1.0);
            let attack_total = pattern.map(|p| p.attack_duration).unwrap_or(1.0);
            let cycle_total = telegraph_total + attack_total;
            let elapsed_cycle = if phase == 0 {
                telegraph_total - behavior.state_timer
            } else {
                telegraph_total + (attack_total - behavior.state_timer)
            };
            let time_to_hit = if phase == 0 {
                behavior.state_timer
            } else {
                0.0
            };
            dragon_lines.push_str(&format!(
                "\n技: {}  属性: {}",
                dragon_act_label(act),
                act_attribute_label(act)
            ));
            dragon_lines.push_str(&format!(
                "\nサイクル経過: {:.2}s / {:.2}s  判定まで: {:.2}s",
                elapsed_cycle, cycle_total, time_to_hit
            ));
            dragon_lines.push_str(&format!(
                "\nTL[予兆|判定]: {}",
                attack_timeline(elapsed_cycle, cycle_total, telegraph_total)
            ));
        } else {
            dragon_lines.push_str("\n（攻撃サイクル外）");
        }

        let hitbox_active = !hitbox_query.is_empty();
        dragon_lines.push_str(&format!(
            "\nヒットボックス: {}",
            if hitbox_active { "有効" } else { "無効" }
        ));
        let delta = player_transform.translation() - dragon_transform.translation();
        dragon_lines.push_str(&format!(
            "\n距離: {:.1}m（水平 {:.1}m）",
            delta.length(),
            Vec2::new(delta.x, delta.z).length()
        ));
    } else {
        dragon_lines.push_str("\n（ドラゴン未出現）");
    }

    // ---- アニメーションセクション ----
    let mut anim_lines = String::from("【アニメーション】");
    let mut descendants = Vec::new();
    collect_descendants(children, &children_query, &mut descendants);
    let anim_player = descendants
        .iter()
        .find_map(|entity| anim_players.get(*entity).ok());

    match (animations.as_deref(), anim_player) {
        (Some(animations_res), Some(player_anim)) => {
            // 再生中ノードを重み順に並べ、優勢/混合を表示する。
            let mut playing: Vec<(PlayerAnimationKind, f32, f32, f32, bool)> = player_anim
                .playing_animations()
                .map(|(node, anim)| {
                    (
                        kind_of_node(*node, animations_res),
                        anim.weight(),
                        anim.elapsed(),
                        anim.speed(),
                        anim.is_finished(),
                    )
                })
                .collect();
            playing.sort_by(|a, b| b.1.total_cmp(&a.1));

            if let Some((kind, weight, elapsed, speed, finished)) = playing.first() {
                anim_lines.push_str(&format!(
                    "\n現在: {} ({:.0}%)",
                    anim_kind_label(*kind),
                    weight * 100.0
                ));
                anim_lines.push_str(&format!(
                    "\n時間: {:.2}s  速度: {:.2}x{}",
                    elapsed,
                    speed,
                    if *finished { "  [終了]" } else { "" }
                ));

                // 遷移元→遷移先：優勢クリップが変わった時だけ記録する。
                if *last_dominant != Some(*kind) {
                    let prev = last_dominant.map(anim_kind_label).unwrap_or("なし");
                    anim_lines.push_str(&format!("\n遷移: {} → {}", prev, anim_kind_label(*kind)));
                    *last_dominant = Some(*kind);
                }

                // ブレンド中の第2クリップ（重み5%以上）。
                if let Some((kind2, weight2, _, _, _)) = playing.get(1) {
                    if *weight2 > 0.05 {
                        anim_lines.push_str(&format!(
                            "\nブレンド: {} ({:.0}%)",
                            anim_kind_label(*kind2),
                            weight2 * 100.0
                        ));
                    }
                }

                // 攻撃中は「期待される攻撃クリップ」と実際の優勢
                // クリップが一致するかを照合し、割り込みを検出する。
                if let Some(attack) = attack {
                    let expected = attack_clip_kind(attack.clip);
                    anim_lines.push_str(&format!(
                        "\n攻撃期待: {} / 実効: {}{}",
                        anim_kind_label(expected),
                        anim_kind_label(*kind),
                        if expected == *kind {
                            ""
                        } else {
                            "  [不一致=遷移中/割込]"
                        }
                    ));
                }
            } else {
                anim_lines.push_str("\n再生中のアニメーションなし");
            }
        }
        _ => {
            anim_lines.push_str("\n(アニメーション未準備)");
        }
    }

    // ---- 入力セクション ----
    let attack_edge = mouse.just_pressed(MouseButton::Left);
    let attack_held = mouse.pressed(MouseButton::Left);
    let input_state = if attack_edge {
        "押下エッジ"
    } else if attack_held {
        "押下中"
    } else {
        "なし"
    };
    let verdict = if pause_menu.as_deref().is_some_and(|p| p.open) {
        "ポーズ中: 入力停止"
    } else {
        match character.combat_state {
            CombatState::Attacking => {
                if character.attack_input_buffer_remaining > 0.0 {
                    "受付済み: 次攻撃へバッファ"
                } else if attack_held || attack_edge {
                    "バッファ登録（このフレームで保持）"
                } else {
                    "入力なし"
                }
            }
            CombatState::Idle => {
                if attack_held || attack_edge {
                    "受付: 新規攻撃"
                } else {
                    "入力なし"
                }
            }
            other => {
                if attack_held || attack_edge {
                    match other {
                        CombatState::Dodging => "破棄: 回避中は攻撃不可",
                        CombatState::CastingSkillA | CombatState::CastingSkillB => {
                            "破棄: 詠唱中は攻撃不可"
                        }
                        _ => "入力なし",
                    }
                } else {
                    "入力なし"
                }
            }
        }
    };

    let grounded_label = ik_state
        .map(|ik| if ik.grounded { "接地" } else { "空中" })
        .unwrap_or("不明");

    let text = format!(
        "{}\n{}\n{}\n【入力】\n攻撃ボタン: {}\n接地: {}\n判定: {}",
        combat_lines, dragon_lines, anim_lines, input_state, grounded_label, verdict
    );

    for mut label in &mut text_query {
        if label.0 != text {
            **label = text.clone();
        }
    }
}
