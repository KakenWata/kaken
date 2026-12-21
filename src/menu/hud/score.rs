//! 戦闘中のスコアHUD。
//!
//! ドラゴン出現後（`RunStats::is_tracking`）だけ、画面上部中央に
//! 現在のランのスコアをリアルタイム表示する。リザルトと同じ
//! `calculate_run_score` を使い、経過時間を現在値として
//! 投影スコアを出す（クリア時の確定値とは一致しない）。

use bevy::prelude::*;

use crate::UiFont;
use crate::gameplay::run_stats::{self, RunRank, RunStats};
use crate::gameplay::time_attack::RunTimer;

#[derive(Component)]
pub(crate) struct ScoreHudCamera;

/// スコア表示のルート。ドラゴン戦開始まで非表示。
#[derive(Component)]
pub(crate) struct ScoreHudRoot;

#[derive(Component)]
pub(crate) struct ScoreValueText;

#[derive(Component)]
pub(crate) struct ScoreRankText;

const SCORE_COLOR: Color = Color::srgb(0.95, 0.85, 0.45);
const RANK_S_COLOR: Color = Color::srgb(1.0, 0.85, 0.3);
const RANK_A_COLOR: Color = Color::srgb(0.6, 0.85, 1.0);
const RANK_B_COLOR: Color = Color::srgb(0.7, 0.9, 0.6);
const RANK_C_COLOR: Color = Color::srgb(0.6, 0.65, 0.75);

fn rank_color(rank: RunRank) -> Color {
    match rank {
        RunRank::S => RANK_S_COLOR,
        RunRank::A => RANK_A_COLOR,
        RunRank::B => RANK_B_COLOR,
        RunRank::C => RANK_C_COLOR,
    }
}

/// 3桁区切り（リーダーボードと同じ表記）。
fn format_score(score: u32) -> String {
    let digits = score.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub(crate) fn setup_score_hud(mut commands: Commands, ui_font: Res<UiFont>) {
    commands.spawn((
        ScoreHudCamera,
        Camera2d,
        Camera {
            order: 55,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));

    commands
        .spawn((
            ScoreHudRoot,
            Node {
                position_type: PositionType::Absolute,
                // 画面上部・水平中央。ドラゴンHPバー（〜153px）と
                // コンボ表示（top:180、実効下端〜275px）の下に配置。
                top: Val::Px(285.0),
                left: Val::Percent(50.0),
                width: Val::Px(340.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(2.0),
                padding: UiRect::axes(Val::Px(20.0), Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(Color::srgba(0.9, 0.7, 0.3, 0.65)),
            BackgroundColor(Color::srgba(0.02, 0.03, 0.06, 0.82)),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new("SCORE"),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(Color::srgb(0.75, 0.78, 0.85)),
            ));
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Baseline,
                column_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    ScoreValueText,
                    Text::new("0"),
                    TextFont {
                        font: FontSource::Handle(ui_font.0.clone()),
                        font_size: FontSize::Px(40.0),
                        ..default()
                    },
                    TextColor(SCORE_COLOR),
                    // 暗い背景でも数字が沈まないよう影を落とす。
                    TextShadow {
                        offset: Vec2::new(0.0, 2.0),
                        color: Color::srgba(0.0, 0.0, 0.0, 0.85),
                    },
                ));
                row.spawn((
                    ScoreRankText,
                    Text::new("C"),
                    TextFont {
                        font: FontSource::Handle(ui_font.0.clone()),
                        font_size: FontSize::Px(26.0),
                        ..default()
                    },
                    TextColor(RANK_C_COLOR),
                    TextShadow {
                        offset: Vec2::new(0.0, 2.0),
                        color: Color::srgba(0.0, 0.0, 0.0, 0.85),
                    },
                ));
            });
        });
}

/// ドラゴン戦中だけスコアを更新・表示する。
/// 値が変わった時だけテキストを更新して負荷を抑える。
pub(crate) fn update_score_hud(
    stats: Res<RunStats>,
    run_timer: Res<RunTimer>,
    mut roots: Query<&mut Visibility, With<ScoreHudRoot>>,
    mut score_texts: Query<&mut Text, (With<ScoreValueText>, Without<ScoreRankText>)>,
    mut rank_texts: Query<
        (&mut Text, &mut TextColor),
        (With<ScoreRankText>, Without<ScoreValueText>),
    >,
    mut last_score: Local<u32>,
) {
    let tracking = stats.is_tracking();
    for mut visibility in &mut roots {
        let want = if tracking {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
    }
    if !tracking {
        *last_score = u32::MAX;
        return;
    }

    // 経過時間を現在のクリアタイムとして投影スコアを計算する。
    // リザルト確定値は撃破時の最終タイムで再計算される。
    let score = run_stats::calculate_run_score(&stats, run_timer.elapsed_secs);
    if score == *last_score {
        return;
    }
    *last_score = score;

    let rank = run_stats::rank_for_score(score);
    for mut text in &mut score_texts {
        **text = format_score(score);
    }
    for (mut text, mut color) in &mut rank_texts {
        **text = rank.as_str().to_string();
        color.0 = rank_color(rank);
    }
}

pub(crate) fn cleanup_score_hud(
    mut commands: Commands,
    roots: Query<Entity, With<ScoreHudRoot>>,
    cameras: Query<Entity, With<ScoreHudCamera>>,
) {
    for entity in roots.iter().chain(cameras.iter()) {
        commands.entity(entity).despawn();
    }
}
