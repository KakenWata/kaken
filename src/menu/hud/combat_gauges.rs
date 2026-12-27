//! 戦闘中のパリィ関連ゲージHUD（左下）＋タイミングバー（下部中央）。
//!
//! * REACTOR— パリィ成功で溜まる炉心ゲージ。スキル強化の燃料。
//! * BREAK  — ドラゴンの怯みゲージ。満タンで強制Stagger。
//!   ドラゴン未出現の間は行ごと非表示。
//! * COUNTER— パリィ成功後の反撃窓が開いている間だけ金色で点滅。
//! * TIMING — パリィ判定窓／回避無敵時間の残りを示す細いバー。
//!   パリィ窓が開くと金色、回避中は水色で残り時間ぶんだけ減っていく。
//!   （パリィのスタミナゲージは右下スキルアイコンのクールダウン表示に
//!   集約したため左下からは撤去。）

use bevy::prelude::*;

use crate::UiFont;
use crate::gameplay::character::{
    BREAK_GAUGE_MAX, Character, CombatState, DODGE_ACTIVE_SECS, PARRY_WINDOW_SECS,
    REACTOR_SKILL_COST,
};
use crate::gameplay::{Dragon, Player, SHOW_COMBAT_TIMING_BAR, TelegraphKind, TelegraphMarker};

const GAUGE_WIDTH: f32 = 260.0;
const GAUGE_HEIGHT: f32 = 9.0;
const LABEL_WIDTH: f32 = 64.0;
const TIMING_BAR_WIDTH: f32 = 280.0;
const TIMING_BAR_HEIGHT: f32 = 6.0;

const REACTOR_COLOR: Color = Color::srgb(0.72, 0.5, 1.0);
const REACTOR_FULL_COLOR: Color = Color::srgb(1.0, 0.82, 0.3);
const BREAK_COLOR: Color = Color::srgb(1.0, 0.78, 0.28);
const COUNTER_COLOR: Color = Color::srgb(1.0, 0.85, 0.3);
const PARRY_WINDOW_COLOR: Color = Color::srgb(1.0, 0.85, 0.3);
const DODGE_ACTIVE_COLOR: Color = Color::srgb(0.45, 0.85, 1.0);
const TRACK_COLOR: Color = Color::srgba(1.0, 1.0, 1.0, 0.12);
const LABEL_COLOR: Color = Color::srgb(0.72, 0.76, 0.85);

#[derive(Component)]
pub(crate) struct CombatGaugesCamera;

#[derive(Component)]
pub(crate) struct CombatGaugesRoot;

#[derive(Component)]
pub(crate) struct ReactorGaugeFill;

#[derive(Component)]
pub(crate) struct BreakGaugeFill;

/// BREAK行全体。ドラゴン出現まで非表示。
#[derive(Component)]
pub(crate) struct BreakGaugeRow;

#[derive(Component)]
pub(crate) struct CounterBadge;

/// パリィ可能攻撃の予兆中に表示するタイミング示唆プロンプト。
#[derive(Component)]
pub(crate) struct ParryPromptText;

#[derive(Component)]
pub(crate) struct DefenseResultHudText;

/// パリィ可能攻撃の予兆中に表示するRクリック案内アイコン。
#[derive(Component)]
pub(crate) struct ParryPromptIcon;

/// タイミングバー全体（パリィ窓／回避無敵の残り時間表示）。
#[derive(Component)]
pub(crate) struct TimingBarRoot;

#[derive(Component)]
pub(crate) struct TimingBarLabel;

#[derive(Component)]
pub(crate) struct TimingBarFill;

/// ゲージ行を生成し、fillに識別コンポーネントを付ける。
fn spawn_gauge_row(
    parent: &mut ChildSpawnerCommands,
    ui_font: &Handle<Font>,
    label: &'static str,
    fill_marker: impl Component,
    row_marker: Option<impl Component>,
    fill_color: Color,
) {
    let mut row = parent.spawn(Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: Val::Px(8.0),
        ..default()
    });
    if let Some(marker) = row_marker {
        row.insert(marker);
    }
    row.with_children(|r| {
        r.spawn((
            Text::new(label),
            TextFont {
                font: FontSource::Handle(ui_font.clone()),
                font_size: FontSize::Px(12.0),
                ..default()
            },
            TextColor(LABEL_COLOR),
            Node {
                width: Val::Px(LABEL_WIDTH),
                ..default()
            },
        ));
        r.spawn((
            Node {
                width: Val::Px(GAUGE_WIDTH),
                height: Val::Px(GAUGE_HEIGHT),
                ..default()
            },
            BackgroundColor(TRACK_COLOR),
        ))
        .with_children(|track| {
            track.spawn((
                Node {
                    width: Val::Percent(0.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                fill_marker,
                BackgroundColor(fill_color),
            ));
        });
    });
}

pub(crate) fn setup_combat_gauges(
    mut commands: Commands,
    ui_font: Res<UiFont>,
    asset_server: Res<AssetServer>,
) {
    commands.spawn((
        CombatGaugesCamera,
        Camera2d,
        Camera {
            order: 56,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));

    commands
        .spawn((
            CombatGaugesRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(20.0),
                bottom: Val::Px(24.0),
                width: Val::Px(GAUGE_WIDTH + LABEL_WIDTH + 8.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                ..default()
            },
        ))
        .with_children(|root| {
            spawn_gauge_row(
                root,
                &ui_font.0,
                "REACT",
                ReactorGaugeFill,
                Option::<ReactorGaugeFill>::None,
                REACTOR_COLOR,
            );
            spawn_gauge_row(
                root,
                &ui_font.0,
                "BREAK",
                BreakGaugeFill,
                Some(BreakGaugeRow),
                BREAK_COLOR,
            );
            root.spawn((
                CounterBadge,
                Text::new("COUNTER ×1.5"),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(15.0),
                    ..default()
                },
                TextColor(COUNTER_COLOR),
                Visibility::Hidden,
            ));
        });

    // タイミングバー：パリィ判定窓・回避無敵時間の残りを
    // 画面下部中央（HPバーの少し上）に表示する。
    commands
        .spawn((
            TimingBarRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                bottom: Val::Percent(25.0),
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(3.0),
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn((
                TimingBarLabel,
                Text::new(""),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(PARRY_WINDOW_COLOR),
            ));
            // 予兆中の入力案内（パリィ時はRクリック画像 + テキスト）
            root.spawn((Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                ..default()
            },))
                .with_children(|row| {
                    row.spawn((
                        ParryPromptIcon,
                        ImageNode::new(asset_server.load("hud/buttons/after/r_click.png")),
                        Node {
                            width: Val::Px(44.0),
                            height: Val::Px(44.0),
                            ..default()
                        },
                        Visibility::Hidden,
                    ));
                    row.spawn((
                        ParryPromptText,
                        Text::new(""),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(18.0),
                            ..default()
                        },
                        TextColor(Color::srgba(1.0, 0.9, 0.35, 0.95)),
                        Visibility::Hidden,
                    ));
                });
            // ??????????/?????
            root.spawn((
                DefenseResultHudText,
                Text::new(""),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgba(1.0, 1.0, 1.0, 0.0)),
            ));
            root.spawn((
                Node {
                    width: Val::Px(TIMING_BAR_WIDTH),
                    height: Val::Px(TIMING_BAR_HEIGHT),
                    ..default()
                },
                BackgroundColor(TRACK_COLOR),
            ))
            .with_children(|track| {
                track.spawn((
                    TimingBarFill,
                    Node {
                        width: Val::Percent(0.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(PARRY_WINDOW_COLOR),
                ));
            });
        });
}

/// 3本のゲージとCOUNTERバッジを毎フレーム同期する。
/// 値が変わった時だけ Node/色を更新してレイアウト負荷を抑える。
pub(crate) fn update_combat_gauges(
    time: Res<Time>,
    player_query: Query<&Character, With<Player>>,
    dragon_query: Query<&Character, (With<Dragon>, Without<Player>)>,
    mut reactor_fills: Query<
        (&mut Node, &mut BackgroundColor),
        (With<ReactorGaugeFill>, Without<BreakGaugeFill>),
    >,
    mut break_fills: Query<
        (&mut Node, &mut BackgroundColor),
        (With<BreakGaugeFill>, Without<ReactorGaugeFill>),
    >,
    mut break_rows: Query<&mut Visibility, (With<BreakGaugeRow>, Without<CounterBadge>)>,
    mut badges: Query<
        (&mut Visibility, &mut TextColor),
        (With<CounterBadge>, Without<BreakGaugeRow>),
    >,
) {
    let Ok(player) = player_query.single() else {
        return;
    };

    // --- REACTOR gauge (display saturates at the skill cost) ---
    let reactor_ratio = (player.reactor_gauge / REACTOR_SKILL_COST).clamp(0.0, 1.0);
    let reactor_ready = player.reactor_gauge >= REACTOR_SKILL_COST;
    for (mut node, mut color) in &mut reactor_fills {
        let width = Val::Percent(reactor_ratio * 100.0);
        if node.width != width {
            node.width = width;
        }
        let pulse = 0.75 + 0.25 * (time.elapsed_secs() * 6.0).sin();
        let target = if reactor_ready {
            Color::srgba(
                REACTOR_FULL_COLOR.to_srgba().red,
                REACTOR_FULL_COLOR.to_srgba().green,
                REACTOR_FULL_COLOR.to_srgba().blue,
                pulse,
            )
        } else {
            REACTOR_COLOR
        };
        if color.0 != target {
            color.0 = target;
        }
    }

    // --- BREAK gauge (dragon only) ---
    let dragon_exists = !dragon_query.is_empty();
    for mut visibility in &mut break_rows {
        let want = if dragon_exists {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
    }
    if let Some(dragon) = dragon_query.iter().next() {
        let break_ratio = (dragon.break_gauge / BREAK_GAUGE_MAX).clamp(0.0, 1.0);
        let nearly_full = break_ratio > 0.75;
        for (mut node, mut color) in &mut break_fills {
            let width = Val::Percent(break_ratio * 100.0);
            if node.width != width {
                node.width = width;
            }
            let pulse = 0.7 + 0.3 * (time.elapsed_secs() * 10.0).sin();
            let target = if nearly_full {
                Color::srgba(
                    BREAK_COLOR.to_srgba().red,
                    BREAK_COLOR.to_srgba().green,
                    BREAK_COLOR.to_srgba().blue,
                    pulse,
                )
            } else {
                BREAK_COLOR
            };
            if color.0 != target {
                color.0 = target;
            }
        }
    }

    // --- COUNTER badge ---
    let counter_active = player.parry_counter_timer > 0.0;
    for (mut visibility, mut color) in &mut badges {
        let want = if counter_active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
        if counter_active {
            let pulse = 0.65 + 0.35 * (time.elapsed_secs() * 8.0).sin();
            let target = Color::srgba(
                COUNTER_COLOR.to_srgba().red,
                COUNTER_COLOR.to_srgba().green,
                COUNTER_COLOR.to_srgba().blue,
                pulse,
            );
            if color.0 != target {
                color.0 = target;
            }
        }
    }
}

/// パリィ判定窓・回避無敵時間の残りを下部中央のバーで表示する。
/// パリィ窓（0.22s）は金色で残り時間ぶんだけ細くなり、
/// 回避中は水色でロールの無敵時間を示す。両方が同時に
/// 成立することはない（パリィはIdle時のみ入力可）ので優先順位は不要。
pub(crate) fn update_timing_bar(
    time: Res<Time>,
    player_query: Query<&Character, With<Player>>,
    telegraphs: Query<&TelegraphMarker>,
    mut roots: Query<&mut Visibility, With<TimingBarRoot>>,
    mut labels: Query<
        (&mut Text, &mut TextColor),
        (
            With<TimingBarLabel>,
            Without<ParryPromptText>,
            Without<DefenseResultHudText>,
        ),
    >,
    mut fills: Query<
        (&mut Node, &mut BackgroundColor),
        (With<TimingBarFill>, Without<ParryPromptText>),
    >,
    mut prompt_texts: Query<
        (&mut Text, &mut TextColor),
        (
            With<ParryPromptText>,
            Without<TimingBarLabel>,
            Without<DefenseResultHudText>,
        ),
    >,
    mut prompt_icons: Query<&mut Visibility, (With<ParryPromptIcon>, Without<TimingBarRoot>)>,
    mut defense_result_texts: Query<
        (&mut Text, &mut TextColor),
        (
            With<DefenseResultHudText>,
            Without<TimingBarLabel>,
            Without<ParryPromptText>,
        ),
    >,
) {
    if !SHOW_COMBAT_TIMING_BAR {
        for mut visibility in &mut roots {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
        }
        for mut vis in &mut prompt_icons {
            *vis = Visibility::Hidden;
        }
        for (mut text, mut c) in &mut defense_result_texts {
            if !text.0.is_empty() {
                *text = Text::new("");
            }
            *c = TextColor(Color::NONE);
        }
        return;
    }

    let Ok(player) = player_query.single() else {
        return;
    };

    // 予兆種別ごとの最短残り時間（パリィ可を優先）。
    let mut parryable_remaining: Option<f32> = None;
    let mut interrupt_remaining: Option<f32> = None;
    let mut dodge_remaining: Option<f32> = None;
    for marker in &telegraphs {
        let remaining = marker.timer.remaining_secs();
        if remaining <= 0.0 {
            continue;
        }
        match marker.kind {
            TelegraphKind::Parryable => {
                parryable_remaining =
                    Some(parryable_remaining.map_or(remaining, |c| c.min(remaining)));
            }
            TelegraphKind::Interruptible => {
                interrupt_remaining =
                    Some(interrupt_remaining.map_or(remaining, |c| c.min(remaining)));
            }
            TelegraphKind::Unparryable => {
                dodge_remaining = Some(dodge_remaining.map_or(remaining, |c| c.min(remaining)));
            }
        }
    }

    // (ラベル, 残り比率, 色)。パリィ窓を優先表示する。
    let timing = if player.parry_window > 0.0 {
        Some((
            "PARRY",
            (player.parry_window / PARRY_WINDOW_SECS).clamp(0.0, 1.0),
            PARRY_WINDOW_COLOR,
        ))
    } else if player.combat_state == CombatState::Dodging && player.dodge_timer > 0.0 {
        Some((
            "DODGE",
            (player.dodge_timer / DODGE_ACTIVE_SECS).clamp(0.0, 1.0),
            DODGE_ACTIVE_COLOR,
        ))
    } else {
        None
    };

    let show_parry_prompt = parryable_remaining.is_some() && player.parry_window <= 0.0;
    let show_interrupt_prompt = !show_parry_prompt && interrupt_remaining.is_some();
    let show_dodge_prompt =
        !show_parry_prompt && !show_interrupt_prompt && dodge_remaining.is_some();
    let show_prompt = show_parry_prompt || show_interrupt_prompt || show_dodge_prompt;
    let defense_result_active =
        player.last_defense_timer > 0.0 && player.last_defense_result.is_some();
    let show_root = timing.is_some() || show_prompt || defense_result_active;

    if !show_root {
        for mut visibility in &mut roots {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
        }
        for mut vis in &mut prompt_icons {
            *vis = Visibility::Hidden;
        }
        for (mut text, mut c) in &mut defense_result_texts {
            if !text.0.is_empty() {
                *text = Text::new("");
            }
            *c = TextColor(Color::NONE);
        }
        return;
    }

    for mut visibility in &mut roots {
        if *visibility != Visibility::Inherited {
            *visibility = Visibility::Inherited;
        }
    }

    // 予兆プロンプト（色で行動を示す）
    let icon_vis = if show_parry_prompt {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let _text_vis = if show_prompt {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut prompt_icons {
        if *vis != icon_vis {
            *vis = icon_vis;
        }
    }
    // text visibility is controlled by setting empty/visible via query below; we also need to set Visibility on text nodes.
    // (ParryPromptText nodes don't carry Visibility in query; we set text content/color only.)

    let (msg, color) = if show_parry_prompt {
        let remaining = parryable_remaining.unwrap_or(1.0);
        let urgent = remaining <= 0.45;
        let msg = if urgent { "PARRY!" } else { "PARRY" };
        let pulse = if urgent {
            0.65 + 0.35 * (time.elapsed_secs() * 18.0).sin().abs()
        } else {
            0.75 + 0.25 * (time.elapsed_secs() * 6.0).sin().abs()
        };
        (msg, Color::srgba(1.0, 0.88, 0.28, pulse))
    } else if show_interrupt_prompt {
        let pulse = 0.7 + 0.3 * (time.elapsed_secs() * 7.0).sin().abs();
        ("INTERRUPT", Color::srgba(0.45, 0.78, 1.0, pulse))
    } else if show_dodge_prompt {
        let remaining = dodge_remaining.unwrap_or(1.0);
        let urgent = remaining <= 0.35;
        let msg = if urgent { "DODGE!" } else { "DODGE" };
        let pulse = if urgent {
            0.7 + 0.3 * (time.elapsed_secs() * 14.0).sin().abs()
        } else {
            0.75 + 0.25 * (time.elapsed_secs() * 6.0).sin().abs()
        };
        (msg, Color::srgba(1.0, 0.45, 0.35, pulse))
    } else {
        ("", Color::NONE)
    };
    for (mut text, mut c) in &mut prompt_texts {
        if text.0 != msg {
            *text = Text::new(msg);
        }
        *c = TextColor(color);
    }

    // ???????????
    {
        let (msg, color) = if defense_result_active {
            match player.last_defense_result {
                Some(crate::gameplay::DefenseResultKind::ParrySuccess) => {
                    ("PARRY!", Color::srgba(1.0, 0.95, 0.35, 0.98))
                }
                Some(crate::gameplay::DefenseResultKind::ParryBlocked) => {
                    ("UNPARRYABLE", Color::srgba(1.0, 0.45, 0.35, 0.95))
                }
                Some(crate::gameplay::DefenseResultKind::ParryWhiff) => {
                    ("MISS", Color::srgba(0.9, 0.75, 0.35, 0.90))
                }
                Some(crate::gameplay::DefenseResultKind::StaminaDepleted) => {
                    ("NO STAMINA", Color::srgba(0.6, 0.85, 1.0, 0.95))
                }
                Some(crate::gameplay::DefenseResultKind::JustDodge) => {
                    ("JUST DODGE", Color::srgba(0.5, 1.0, 0.9, 0.95))
                }
                Some(crate::gameplay::DefenseResultKind::CounterHit) => {
                    ("COUNTER", Color::srgba(1.0, 0.75, 0.2, 0.95))
                }
                Some(crate::gameplay::DefenseResultKind::Hurt) => {
                    ("HIT", Color::srgba(1.0, 0.35, 0.35, 0.85))
                }
                _ => ("", Color::NONE),
            }
        } else {
            ("", Color::NONE)
        };
        for (mut text, mut c) in &mut defense_result_texts {
            if text.0 != msg {
                *text = Text::new(msg);
            }
            *c = TextColor(color);
        }
    }

    let Some((label, ratio, base_color)) = timing else {
        // 予兆はあるがパリィ窓/回避窓はない：バーは空で待機表示
        for (mut text, mut color) in &mut labels {
            if text.0 != "PARRY READY" {
                *text = Text::new("PARRY READY");
            }
            let pulse = 0.55 + 0.25 * (time.elapsed_secs() * 4.0).sin().abs();
            color.0 = Color::srgba(1.0, 0.85, 0.3, pulse);
        }
        for (mut node, mut color) in &mut fills {
            if node.width != Val::Percent(0.0) {
                node.width = Val::Percent(0.0);
            }
            color.0 = Color::srgba(1.0, 0.85, 0.3, 0.15);
        }
        return;
    };

    // 短い窓ほど点滅を速くして「今がタイミング」を強調する。
    let pulse = if player.parry_window > 0.0 {
        0.8 + 0.2 * (time.elapsed_secs() * 30.0).sin()
    } else {
        1.0
    };
    let active_color = Color::srgba(
        base_color.to_srgba().red,
        base_color.to_srgba().green,
        base_color.to_srgba().blue,
        pulse,
    );

    for (mut text, mut color) in &mut labels {
        if text.0 != label {
            *text = Text::new(label);
        }
        if color.0 != active_color {
            color.0 = active_color;
        }
    }
    for (mut node, mut color) in &mut fills {
        let width = Val::Percent(ratio * 100.0);
        if node.width != width {
            node.width = width;
        }
        if color.0 != active_color {
            color.0 = active_color;
        }
    }
}

pub(crate) fn cleanup_combat_gauges(
    mut commands: Commands,
    roots: Query<
        Entity,
        Or<(
            With<CombatGaugesRoot>,
            With<CombatGaugesCamera>,
            With<TimingBarRoot>,
        )>,
    >,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
