use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::prelude::*;

use crate::gameplay::run_stats::{RunRank, RunStats};
use crate::UiFont;

const RESULT_STAT_COLOR: Color = Color::srgb(0.82, 0.84, 0.9);

/// GameClear/GameOver共通のドラゴン戦戦績4項目を表示する。
pub(crate) fn spawn_run_stats(
    parent: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    stats: &RunStats,
) {
    if !crate::gameplay::SHOW_RUN_STATS_ON_RESULTS {
        return;
    }

    let rows = [
        ("DAMAGE TAKEN", stats.damage_taken.to_string()),
        ("MAX COMBO", stats.max_combo.to_string()),
        ("DODGES", stats.dodge_count.to_string()),
        ("PARRIES", stats.parry_count.to_string()),
    ];

    parent
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|stats_panel| {
            for (label, value) in rows {
                stats_panel.spawn((
                    Text::new(format!("{label} {value}")),
                    TextFont {
                        font: FontSource::Handle(ui_font.0.clone()),
                        font_size: FontSize::Px(16.0),
                        ..default()
                    },
                    TextColor(RESULT_STAT_COLOR),
                ));
            }
        });
}

/// GameClear専用のスコアとS/A/B/C評価を表示する。
pub(crate) fn spawn_run_score(
    parent: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    score: u32,
    rank: RunRank,
) {
    if !crate::gameplay::SHOW_RUN_STATS_ON_RESULTS {
        return;
    }

    parent.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(2.0),
            ..default()
        },
        children![
            (
                Text::new(format!("SCORE {score}")),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::WHITE),
            ),
            (
                Text::new(format!("RANK {}", rank.as_str())),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(28.0),
                    ..default()
                },
                TextColor(rank_color(rank)),
            ),
        ],
    ));
}

fn rank_color(rank: RunRank) -> Color {
    match rank {
        RunRank::S => Color::srgb(1.0, 0.85, 0.3),
        RunRank::A => Color::srgb(0.4, 0.85, 1.0),
        RunRank::B => Color::srgb(0.45, 0.95, 0.5),
        RunRank::C => Color::srgb(0.72, 0.72, 0.78),
    }
}
