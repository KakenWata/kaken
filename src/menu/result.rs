use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::prelude::*;

use crate::UiFont;
use crate::gameplay::run_stats::{RunRank, RunStats};
use crate::menu::video;

const RESULT_STAT_COLOR: Color = Color::srgb(0.82, 0.84, 0.9);

/// リザルトパネル（結果表示のかたまり）。
/// 結果動画の再生中は隠し、終了後に `update_result_reveal` が表示する。
#[derive(Component)]
pub(crate) struct ResultPanel;

/// 動画終了後に画面を黒からゆっくりフェードさせる全面オーバーレイ。
#[derive(Component)]
pub(crate) struct ResultFadeOverlay;

/// フェードオーバーレイの進行状態。
#[derive(Component, Default)]
pub(crate) struct ResultFadePhase {
    /// フェードを開始したか（動画終了を検出したフレームで true）。
    started: bool,
    /// フェード開始からの経過秒。
    elapsed: f32,
}

/// 動画終了からリザルト画面が見え始めるまでのフェード秒数。
/// 「ゆっくり遷移」要件のため 1 秒超に設定する。
pub(crate) const RESULT_REVEAL_FADE_SECS: f32 = 1.4;

/// 結果動画の終了を検出してリザルトを公開する共有システム。
/// GameOver / GameClear の Update に `in_state` 付きで登録する。
///
/// * 動画再生中: パネルは Hidden、フェード帯も非表示。
/// * 動画終了後: パネルを表示し、最前面の黒帯を不透明→透明へ
///   `RESULT_REVEAL_FADE_SECS` 秒かけて薄める（ゆっくり遷移）。
/// * ffmpeg 非搭載など動画が無い環境では即座にパネルを表示する。
pub(crate) fn update_result_reveal(
    time: Res<Time>,
    video: Option<Res<video::ResultVideo>>,
    mut panels: Query<&mut Visibility, (With<ResultPanel>, Without<ResultFadeOverlay>)>,
    mut overlays: Query<
        (&mut Visibility, &mut BackgroundColor, &mut ResultFadePhase),
        (With<ResultFadeOverlay>, Without<ResultPanel>),
    >,
) {
    // B0001対策: 2つのQueryが &mut Visibility を共有するため
    // Without で disjoint にする（パネルと帯は別コンポーネント）。
    let video_done = video.as_ref().is_none_or(|v| v.is_finished());

    for mut visibility in &mut panels {
        let want = if video_done {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
    }

    for (mut visibility, mut background, mut phase) in &mut overlays {
        if !phase.started {
            if !video_done {
                continue;
            }
            phase.started = true;
            *visibility = Visibility::Inherited;
            *background = BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 1.0));
        }
        phase.elapsed += time.delta_secs();
        let t = (phase.elapsed / RESULT_REVEAL_FADE_SECS).clamp(0.0, 1.0);
        *background = BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 1.0 - t));
        if t >= 1.0 {
            *visibility = Visibility::Hidden;
        }
    }
}

/// GameClear/GameOver共通のドラゴン戦戦績4項目を表示する。
pub(crate) fn spawn_run_stats(
    parent: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    stats: &RunStats,
) {
    if !crate::gameplay::SHOW_RUN_STATS_ON_RESULTS {
        return;
    }

    // 称号：戦績の特徴を一言で称える。獲得条件は軽量な実績
    // （menu::achievements）と同じ閾値を使う。
    let mut titles: Vec<&'static str> = Vec::new();
    if stats.damage_taken == 0 {
        titles.push("FLAWLESS");
    }
    if stats.parry_count >= 5 {
        titles.push("PARRY ACE");
    }
    if stats.max_combo >= crate::gameplay::player::attack::COMBO_MAX_STEP {
        titles.push("COMBO KING");
    }
    if stats.dodge_count >= 10 {
        titles.push("EVADE ACE");
    }

    let parry_rate_pct = (stats.parry_success_rate() * 100.0).round() as u32;
    let rows = [
        ("DAMAGE TAKEN", stats.damage_taken.to_string()),
        ("MAX COMBO", stats.max_combo.to_string()),
        ("DODGES", stats.dodge_count.to_string()),
        ("PARRIES", stats.parry_count.to_string()),
        (
            "PARRY RATE",
            format!(
                "{}% ({}/{})",
                parry_rate_pct, stats.parry_count, stats.parry_attempts
            ),
        ),
    ];

    parent
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|stats_panel| {
            for title in &titles {
                stats_panel.spawn((
                    Text::new(format!("★ {title}")),
                    TextFont {
                        font: FontSource::Handle(ui_font.0.clone()),
                        font_size: FontSize::Px(17.0),
                        ..default()
                    },
                    TextColor(Color::srgb(1.0, 0.85, 0.3)),
                ));
            }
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
