//! クエストログ：画面左上にクエストのステップ一覧を表示する。
//!
//! 進行状態は `gameplay::quest::QuestState` が管理し、
//! このモジュールは表示だけを担当する。完了したステップは
//! マーカーが ✔・緑になり、本文が淡色になる。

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

/// 各行のマーカー（・/✔）テキスト。インデックスは `QuestStepBody` と対応。
#[derive(Component)]
pub(crate) struct QuestStepMarker(usize);

/// 各行の本文テキスト。
#[derive(Component)]
pub(crate) struct QuestStepBody(usize);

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
                row_gap: Val::Px(6.0),
                padding: UiRect::all(Val::Px(14.0)),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.05, 0.08, 0.85)),
            BorderColor::all(Color::srgba(0.7, 0.75, 0.9, 0.6)),
        ))
        .with_children(|root| {
            root.spawn((
                Text::new("クエスト"),
                quest_font(&asset_server, 22.0),
                TextColor(Color::srgb(0.9, 0.93, 1.0)),
            ));

            for index in 0..QUEST_STEP_COUNT {
                root.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(10.0),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Text::new("・"),
                        quest_font(&asset_server, 20.0),
                        TextColor(Color::srgb(0.6, 0.6, 0.65)),
                        QuestStepMarker(index),
                    ));
                    row.spawn((
                        Text::new(""),
                        quest_font(&asset_server, 18.0),
                        TextColor(Color::srgb(0.9, 0.9, 0.92)),
                        QuestStepBody(index),
                    ));
                });
            }
        });
}

/// クエスト状態の変化をテキストへ反映する。
/// 値が変わった時だけ書き込み、Text の dirty 化を抑える。
pub(crate) fn update_quest_log(
    quest: Res<QuestState>,
    mut marker_query: Query<(&QuestStepMarker, &mut Text, &mut TextColor)>,
    mut body_query: Query<(&QuestStepBody, &mut Text, &mut TextColor), Without<QuestStepMarker>>,
) {
    for (marker, mut text, mut color) in &mut marker_query {
        let done = quest_step_done(&quest, marker.0);
        let (marker_text, marker_color) = if done {
            ("✔", Color::srgb(0.4, 0.9, 0.5))
        } else {
            ("・", Color::srgb(0.6, 0.6, 0.65))
        };
        if text.0 != marker_text {
            text.0 = marker_text.to_string();
        }
        if *color != TextColor(marker_color) {
            *color = TextColor(marker_color);
        }
    }

    for (body, mut text, mut color) in &mut body_query {
        let done = quest_step_done(&quest, body.0);
        let body_text = quest_step_text(&quest, body.0);
        if text.0 != body_text {
            text.0 = body_text;
        }
        let body_color = if done {
            Color::srgb(0.55, 0.55, 0.6)
        } else {
            Color::srgb(0.9, 0.9, 0.92)
        };
        if *color != TextColor(body_color) {
            *color = TextColor(body_color);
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
}
