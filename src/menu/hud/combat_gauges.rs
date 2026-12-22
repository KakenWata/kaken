//! 戦闘中のパリィ関連ゲージHUD（左下）。
//!
//! * PARRY  — パリィスタミナ。空振り硬直中は赤く明滅し、
//!   スタミナ不足時はオレンジに沈む。
//! * REACTOR— パリィ成功で溜まる炉心ゲージ。スキル強化の燃料。
//! * BREAK  — ドラゴンの怯みゲージ。満タンで強制Stagger。
//!   ドラゴン未出現の間は行ごと非表示。
//! * COUNTER— パリィ成功後の反撃窓が開いている間だけ金色で点滅。

use bevy::prelude::*;

use crate::gameplay::character::{
    BREAK_GAUGE_MAX, Character, PARRY_STAMINA_COST, PARRY_STAMINA_MAX, REACTOR_SKILL_COST,
};
use crate::gameplay::{Dragon, Player};
use crate::UiFont;

const GAUGE_WIDTH: f32 = 260.0;
const GAUGE_HEIGHT: f32 = 9.0;
const LABEL_WIDTH: f32 = 64.0;

const STAMINA_COLOR: Color = Color::srgb(0.45, 0.8, 1.0);
const STAMINA_LOW_COLOR: Color = Color::srgb(1.0, 0.6, 0.25);
const STAMINA_RECOVERY_COLOR: Color = Color::srgb(1.0, 0.25, 0.2);
const REACTOR_COLOR: Color = Color::srgb(0.72, 0.5, 1.0);
const REACTOR_FULL_COLOR: Color = Color::srgb(1.0, 0.82, 0.3);
const BREAK_COLOR: Color = Color::srgb(1.0, 0.78, 0.28);
const COUNTER_COLOR: Color = Color::srgb(1.0, 0.85, 0.3);
const TRACK_COLOR: Color = Color::srgba(1.0, 1.0, 1.0, 0.12);
const LABEL_COLOR: Color = Color::srgb(0.72, 0.76, 0.85);

#[derive(Component)]
pub(crate) struct CombatGaugesCamera;

#[derive(Component)]
pub(crate) struct CombatGaugesRoot;

#[derive(Component)]
pub(crate) struct StaminaGaugeFill;

#[derive(Component)]
pub(crate) struct ReactorGaugeFill;

#[derive(Component)]
pub(crate) struct BreakGaugeFill;

/// BREAK行全体。ドラゴン出現まで非表示。
#[derive(Component)]
pub(crate) struct BreakGaugeRow;

#[derive(Component)]
pub(crate) struct CounterBadge;

/// ゲージ行を生成し、fillに識別コンポーネントを付ける。
fn spawn_gauge_row(
    parent: &mut ChildSpawnerCommands,
    ui_font: &Handle<Font>,
    label: &'static str,
    fill_marker: impl Component,
    row_marker: Option<impl Component>,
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
                BackgroundColor(STAMINA_COLOR),
            ));
        });
    });
}

pub(crate) fn setup_combat_gauges(mut commands: Commands, ui_font: Res<UiFont>) {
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
                "PARRY",
                StaminaGaugeFill,
                Option::<StaminaGaugeFill>::None,
            );
            spawn_gauge_row(
                root,
                &ui_font.0,
                "REACT",
                ReactorGaugeFill,
                Option::<ReactorGaugeFill>::None,
            );
            spawn_gauge_row(
                root,
                &ui_font.0,
                "BREAK",
                BreakGaugeFill,
                Some(BreakGaugeRow),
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
}

/// 3本のゲージとCOUNTERバッジを毎フレーム同期する。
/// 値が変わった時だけ Node/色を更新してレイアウト負荷を抑える。
pub(crate) fn update_combat_gauges(
    time: Res<Time>,
    player_query: Query<&Character, With<Player>>,
    dragon_query: Query<&Character, (With<Dragon>, Without<Player>)>,
    mut stamina_fills: Query<
        (&mut Node, &mut BackgroundColor),
        (With<StaminaGaugeFill>, Without<ReactorGaugeFill>, Without<BreakGaugeFill>),
    >,
    mut reactor_fills: Query<
        (&mut Node, &mut BackgroundColor),
        (With<ReactorGaugeFill>, Without<StaminaGaugeFill>, Without<BreakGaugeFill>),
    >,
    mut break_fills: Query<
        (&mut Node, &mut BackgroundColor),
        (With<BreakGaugeFill>, Without<StaminaGaugeFill>, Without<ReactorGaugeFill>),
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

    // --- PARRY stamina ---
    let stamina_ratio = (player.parry_stamina / PARRY_STAMINA_MAX).clamp(0.0, 1.0);
    let recovering = player.parry_recovery > 0.0;
    let low = player.parry_stamina < PARRY_STAMINA_COST;
    for (mut node, mut color) in &mut stamina_fills {
        let width = Val::Percent(stamina_ratio * 100.0);
        if node.width != width {
            node.width = width;
        }
        let target = if recovering {
            // 空振り硬直中は赤く明滅。
            let pulse = 0.55 + 0.45 * (time.elapsed_secs() * 14.0).sin();
            Color::srgba(
                STAMINA_RECOVERY_COLOR.to_srgba().red,
                STAMINA_RECOVERY_COLOR.to_srgba().green,
                STAMINA_RECOVERY_COLOR.to_srgba().blue,
                pulse,
            )
        } else if low {
            STAMINA_LOW_COLOR
        } else {
            STAMINA_COLOR
        };
        if color.0 != target {
            color.0 = target;
        }
    }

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

pub(crate) fn cleanup_combat_gauges(
    mut commands: Commands,
    roots: Query<Entity, Or<(With<CombatGaugesRoot>, With<CombatGaugesCamera>)>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
