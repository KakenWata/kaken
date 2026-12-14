//! クエストログ：画面左上に「現在の目標」を1つずつ順番に表示する。
//!
//! 進行状態は `gameplay::quest::QuestState` が管理し、このモジュールは
//! 表示だけを担当する。完了したステップは下部のインジケータが光り、
//! 次のステップへ自動で進む。全ステップ完了でコンプリート表示になる。

use bevy::prelude::*;

use crate::UiFont;
use crate::gameplay::JP_FONT;
use crate::gameplay::quest::{
    QUEST_BARREL_GOAL, QUEST_STEP_COUNT, QUEST_WALK_GOAL_METERS, QuestState,
};

/// クエストログ専用カメラ。HPバー(60)・チュートリアル(70)より手前に描画する。
#[derive(Component)]
pub(crate) struct QuestLogCamera;

/// クエストログのルート。InGame 突入時にスポーンされる。
#[derive(Component)]
pub(crate) struct QuestLogRoot;

/// 「QUEST」ヘッダーのタイトル文字。
#[derive(Component)]
pub(crate) struct QuestTitle;

/// 現在の目標テキスト。
#[derive(Component)]
pub(crate) struct QuestCurrentText;

/// 目標の進捗バーの塗り部分（幅%で更新）。
#[derive(Component)]
pub(crate) struct QuestProgressFill;

/// 進捗バー全体。数値を持たないステップでは薄く表示する。
#[derive(Component)]
pub(crate) struct QuestProgressBar;

/// 各ステップのインジケータ（完了=点灯、現在=点滅、未到達=暗い）。
#[derive(Component)]
pub(crate) struct QuestStepDot(usize);

/// 全ステップ完了時のテキスト。
#[derive(Component)]
pub(crate) struct QuestCompleteText;

// カラーパレット：ダークネイビー基調にシアンのアクセント。
const PANEL_BG: Color = Color::srgba(0.03, 0.05, 0.09, 0.88);
const ACCENT: Color = Color::srgb(0.35, 0.85, 1.0);
const ACCENT_DIM: Color = Color::srgba(0.35, 0.85, 1.0, 0.35);
const GOLD: Color = Color::srgb(1.0, 0.85, 0.4);
const TEXT_MAIN: Color = Color::srgb(0.92, 0.96, 1.0);

fn quest_font(asset_server: &AssetServer, size: f32) -> TextFont {
    TextFont {
        font: FontSource::Handle(asset_server.load(JP_FONT)),
        font_size: FontSize::Px(size),
        ..default()
    }
}

/// クエストステップ `index` の完了判定。
fn quest_step_done(state: &QuestState, index: usize) -> bool {
    match index {
        0 => state.walk_distance_m >= QUEST_WALK_GOAL_METERS,
        1 => state.barrels_broken >= QUEST_BARREL_GOAL,
        _ => match index {
            2 => state.reached_dragon,
            3 => state.fight_started,
            _ => state.crystal_destroyed,
        },
    }
}

/// クエストステップ `index` の本文（進捗つき）。
fn quest_step_text(state: &QuestState, index: usize) -> String {
    match index {
        0 => format!(
            "歩き回る　{:.0}/{:.0}m",
            state.walk_distance_m, QUEST_WALK_GOAL_METERS
        ),
        1 => format!("木箱を壊す　{}/{}個", state.barrels_broken, QUEST_BARREL_GOAL),
        2 => "ドラゴンのもとへ向かう".to_string(),
        3 => "ドラゴンと戦う".to_string(),
        _ => "紫のクリスタルを壊す".to_string(),
    }
}

/// ステップ `index` の進捗率（0.0〜1.0）。数値を持たないステップは
/// 完了=1.0 / 未完了=0.0 の2値。
fn quest_step_progress(state: &QuestState, index: usize) -> f32 {
    match index {
        0 => (state.walk_distance_m / QUEST_WALK_GOAL_METERS).clamp(0.0, 1.0),
        1 => (state.barrels_broken as f32 / QUEST_BARREL_GOAL as f32).clamp(0.0, 1.0),
        _ => {
            if quest_step_done(state, index) {
                1.0
            } else {
                0.0
            }
        }
    }
}

/// 最初の未完了ステップのインデックス。全完了なら None。
fn current_quest_step(state: &QuestState) -> Option<usize> {
    (0..QUEST_STEP_COUNT).find(|&index| !quest_step_done(state, index))
}

pub(crate) fn setup_quest_log(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    _ui_font: Res<UiFont>,
) {
    commands.spawn((
        QuestLogCamera,
        Camera2d,
        Camera {
            order: 65,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));

    commands
        .spawn((
            QuestLogRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(20.0),
                top: Val::Px(20.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                padding: UiRect {
                    left: Val::Px(16.0),
                    right: Val::Px(20.0),
                    top: Val::Px(12.0),
                    bottom: Val::Px(12.0),
                },
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(PANEL_BG),
            // 左端のシアンラインで「クエストUI」らしさを出す。
            BorderColor {
                left: ACCENT_DIM,
                ..default()
            },
        ))
        .with_children(|root| {
            // ヘッダー行：タイトル＋ステップ数表示
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: Val::Px(16.0),
                ..default()
            })
            .with_children(|header| {
                header.spawn((
                    Text::new("◆ QUEST"),
                    quest_font(&asset_server, 15.0),
                    TextColor(ACCENT),
                    QuestTitle,
                ));
            });

            // 現在の目標（大きめ・目立つ表示）
            root.spawn((
                Text::new(""),
                quest_font(&asset_server, 21.0),
                TextColor(TEXT_MAIN),
                QuestCurrentText,
            ));

            // 進捗バー（背景＋塗り）
            root.spawn((
                Node {
                    width: Val::Px(240.0),
                    height: Val::Px(5.0),
                    ..default()
                },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)),
                QuestProgressBar,
            ))
            .with_child((
                Node {
                    width: Val::Percent(0.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                BackgroundColor(ACCENT),
                QuestProgressFill,
            ));

            // ステップインジケータ（ドット列）
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(7.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|dots| {
                for index in 0..QUEST_STEP_COUNT {
                    dots.spawn((
                        Node {
                            width: Val::Px(9.0),
                            height: Val::Px(9.0),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.15)),
                        QuestStepDot(index),
                    ));
                }
            });

            // コンプリート表示（普段は非表示）
            root.spawn((
                Text::new("全てのクエストを達成！"),
                quest_font(&asset_server, 18.0),
                TextColor(GOLD),
                QuestCompleteText,
                Visibility::Hidden,
            ));
        });
}

/// クエスト状態の変化を表示へ反映する。
/// 値が変わった時だけ書き込み、Text/スタイルの dirty 化を抑える。
pub(crate) fn update_quest_log(
    quest: Res<QuestState>,
    mut current_query: Query<&mut Text, (With<QuestCurrentText>, Without<QuestCompleteText>)>,
    mut progress_query: Query<
        (&QuestProgressFill, &mut Node),
        (Without<QuestStepDot>, Without<QuestProgressBar>),
    >,
    mut dot_query: Query<(
        &QuestStepDot,
        &mut BackgroundColor,
    ), (With<QuestStepDot>, Without<QuestProgressBar>, Without<QuestProgressFill>)>,
    mut complete_query: Query<
        (&mut Text, &mut Visibility),
        (With<QuestCompleteText>, Without<QuestCurrentText>),
    >,
    mut bar_query: Query<
        &mut BackgroundColor,
        (With<QuestProgressBar>, Without<QuestProgressFill>, Without<QuestStepDot>),
    >,
) {
    let current = current_quest_step(&quest);

    // 現在の目標テキスト
    for mut text in &mut current_query {
        let body = match current {
            Some(index) => format!("▶ {}", quest_step_text(&quest, index)),
            None => String::new(),
        };
        if text.0 != body {
            text.0 = body;
        }
    }

    // 進捗バー：現在ステップの進捗率を幅%で反映。
    let progress = current.map(|i| quest_step_progress(&quest, i)).unwrap_or(1.0);
    for (_, mut node) in &mut progress_query {
        let width = Val::Percent(progress * 100.0);
        if node.width != width {
            node.width = width;
        }
    }
    for mut bg in &mut bar_query {
        // 全完了時は金色に。
        let color = if current.is_none() {
            GOLD
        } else {
            Color::srgba(1.0, 1.0, 1.0, 0.12)
        };
        if *bg != BackgroundColor(color) {
            *bg = BackgroundColor(color);
        }
    }

    // ステップドット：完了=シアン、現在=明るいシアン、未到達=暗い。
    for (dot, mut bg) in &mut dot_query {
        let color = match current {
            Some(cur) if dot.0 == cur => ACCENT,
            _ if quest_step_done(&quest, dot.0) => ACCENT_DIM,
            _ => Color::srgba(1.0, 1.0, 1.0, 0.15),
        };
        if *bg != BackgroundColor(color) {
            *bg = BackgroundColor(color);
        }
    }

    // コンプリート表示
    for (mut text, mut visibility) in &mut complete_query {
        let done = current.is_none();
        let want = if done {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
        if done && text.0.is_empty() {
            text.0 = "全てのクエストを達成！".to_string();
        }
    }
}

/// InGame を抜ける際に残っていれば掃除する。
pub(crate) fn cleanup_quest_log(
    mut commands: Commands,
    roots: Query<Entity, Or<(With<QuestLogRoot>, With<QuestLogCamera>)>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gameplay::quest::QuestState;

    #[test]
    fn quest_step_done_tracks_each_goal() {
        let mut state = QuestState::default();
        assert!(!quest_step_done(&state, 0));
        state.walk_distance_m = QUEST_WALK_GOAL_METERS;
        assert!(quest_step_done(&state, 0));

        state.barrels_broken = QUEST_BARREL_GOAL;
        assert!(quest_step_done(&state, 1));

        state.reached_dragon = true;
        assert!(quest_step_done(&state, 2));
        state.fight_started = true;
        assert!(quest_step_done(&state, 3));
        state.crystal_destroyed = true;
        assert!(quest_step_done(&state, 4));
    }

    #[test]
    fn quest_step_text_shows_progress_for_numeric_steps() {
        let mut state = QuestState::default();
        state.walk_distance_m = 12.5;
        state.barrels_broken = 2;
        assert!(quest_step_text(&state, 0).contains("12"));
        assert!(quest_step_text(&state, 1).contains("2/6"));
        assert_eq!(quest_step_text(&state, 2), "ドラゴンのもとへ向かう");
        assert_eq!(quest_step_text(&state, 4), "紫のクリスタルを壊す");
    }

    #[test]
    fn current_quest_step_is_first_incomplete() {
        let mut state = QuestState::default();
        assert_eq!(current_quest_step(&state), Some(0));
        state.walk_distance_m = QUEST_WALK_GOAL_METERS;
        assert_eq!(current_quest_step(&state), Some(1));
        state.barrels_broken = QUEST_BARREL_GOAL;
        state.reached_dragon = true;
        state.fight_started = true;
        state.crystal_destroyed = true;
        assert_eq!(current_quest_step(&state), None);
    }
}
