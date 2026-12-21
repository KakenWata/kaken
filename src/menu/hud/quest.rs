//! クエストログ：画面左上に「現在の目標」を1つずつ順番に表示する。
//!
//! 進行状態は `gameplay::quest::QuestState` が管理し、このモジュールは
//! 表示だけを担当する。完了したステップは下部のインジケータが光り、
//! 次のステップへ自動で進む。全ステップ完了でコンプリート表示になる。

use bevy::prelude::*;

use crate::UiFont;
use crate::gameplay::JP_FONT;
use crate::gameplay::QUEST_PANEL_TEXTURE;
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

/// 現在ステップ番号（例: 01 / 05）。
#[derive(Component)]
pub(crate) struct QuestStepLabel;

/// 現在の目標テキスト。
#[derive(Component)]
pub(crate) struct QuestCurrentText;

/// 次の目標テキスト（現在の目標と区別するため小さく薄く表示）。
#[derive(Component)]
pub(crate) struct QuestNextText;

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

// カラー：時計UIに寄せたガンメタル＋氷シアン。
const ACCENT: Color = Color::srgb(0.55, 0.88, 1.0);
const ACCENT_DIM: Color = Color::srgba(0.45, 0.78, 0.95, 0.4);
const GOLD: Color = Color::srgb(0.95, 0.82, 0.42);
const TEXT_MAIN: Color = Color::srgb(0.94, 0.96, 0.98);
const TEXT_MUTED: Color = Color::srgba(0.72, 0.78, 0.86, 0.85);
const BAR_TRACK: Color = Color::srgba(1.0, 1.0, 1.0, 0.1);
const DOT_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.14);

fn quest_font(asset_server: &AssetServer, size: f32) -> TextFont {
    TextFont {
        font: FontSource::Handle(asset_server.load(JP_FONT)),
        font_size: FontSize::Px(size),
        ..default()
    }
}

fn ui_font(ui_font: &UiFont, size: f32) -> TextFont {
    TextFont {
        font: FontSource::Handle(ui_font.0.clone()),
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
            // クリスタルはドラゴンHP50%/20%で初めて出現する。
            // 戦闘開始直後から「紫のクリスタルを壊す」を現在の目標に
            // すると、対象が存在しないクエストが表示されてしまうため、
            // 出現するまでは「ドラゴンと戦う」を継続扱いにする。
            3 => state.fight_started && state.crystals_spawned > 0,
            _ => state.crystal_cleared,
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
        1 => format!(
            "木箱を壊す　{}/{}個",
            state.barrels_broken, QUEST_BARREL_GOAL
        ),
        2 => "ドラゴンのもとへ向かう".to_string(),
        3 => "ドラゴンと戦う".to_string(),
        // クリスタル未出現の間は数値を出さず、出現後は破壊数/出現数を表示する。
        _ => {
            if state.crystals_spawned > 0 {
                format!(
                    "紫のクリスタルを壊す　{}/{}個",
                    state.crystals_destroyed, state.crystals_spawned
                )
            } else {
                "紫のクリスタルを壊す".to_string()
            }
        }
    }
}

/// ステップ `index` の見出し（進捗数値なしの静的ラベル）。
/// 「次の目標」表示など、進行前の目標を示す用途に使う。
fn quest_step_label(index: usize) -> &'static str {
    match index {
        0 => "歩き回る",
        1 => "木箱を壊す",
        2 => "ドラゴンのもとへ向かう",
        3 => "ドラゴンと戦う",
        _ => "紫のクリスタルを壊す",
    }
}

/// ステップ `index` の進捗率（0.0〜1.0）。
fn quest_step_progress(state: &QuestState, index: usize) -> f32 {
    match index {
        0 => (state.walk_distance_m / QUEST_WALK_GOAL_METERS).clamp(0.0, 1.0),
        1 => (state.barrels_broken as f32 / QUEST_BARREL_GOAL as f32).clamp(0.0, 1.0),
        4 => {
            if state.crystals_spawned > 0 {
                (state.crystals_destroyed as f32 / state.crystals_spawned as f32)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            }
        }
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
/// `gameplay` 側の目的地マーカー（objective.rs）からも参照する。
pub(crate) fn current_quest_step(state: &QuestState) -> Option<usize> {
    (0..QUEST_STEP_COUNT).find(|&index| !quest_step_done(state, index))
}

/// エレベーター（ドラゴン戦への関門）を使えるクエスト進行か。
/// 「歩き回る」「木箱を壊す」の2ステップが両方完了していること。
/// これを満たさないままエレベーターで先へ進むと、木箱ステップが
/// 永遠に未完了のままクエストが進行しなくなるため、起動自体を
/// ゲートする（`gameplay/elevator` から参照）。
pub(crate) fn quest_allows_elevator(state: &QuestState) -> bool {
    quest_step_done(state, 0) && quest_step_done(state, 1)
}

pub(crate) fn setup_quest_log(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    ui_font_res: Res<UiFont>,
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
            // コンテンツ量で高さが変わるため 9-slice でパネル枠を伸縮させる。
            // Auto だと画像がアスペクト比固定(320px幅→高さ175px)で描画され、
            // 下部のコンテンツが枠の外にはみ出して見える。
            // visual_box を BorderBox にしないと画像がパディングの内側
            // (ContentBox) に描画され、枠と文字位置がずれて見える。
            ImageNode {
                visual_box: VisualBox::BorderBox,
                ..ImageNode::new(asset_server.load(QUEST_PANEL_TEXTURE))
            }
            .with_mode(
                NodeImageMode::Sliced(TextureSlicer {
                    border: BorderRect::all(14.0),
                    center_scale_mode: SliceScaleMode::Stretch,
                    sides_scale_mode: SliceScaleMode::Stretch,
                    max_corner_scale: 1.0,
                }),
            ),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(18.0),
                top: Val::Px(18.0),
                width: Val::Px(320.0),
                min_height: Val::Px(168.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                padding: UiRect {
                    left: Val::Px(28.0),
                    right: Val::Px(22.0),
                    top: Val::Px(18.0),
                    bottom: Val::Px(16.0),
                },
                ..default()
            },
            // パネル画像が本体。読み込み前の一瞬だけ暗幕フォールバック。
            BackgroundColor(Color::NONE),
        ))
        .with_children(|root| {
            // ヘッダー：OBJECTIVE + ステップ番号
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                width: Val::Percent(100.0),
                ..default()
            })
            .with_children(|header| {
                header.spawn((
                    Text::new("OBJECTIVE"),
                    ui_font(&ui_font_res, 13.0),
                    TextColor(ACCENT),
                    QuestTitle,
                ));
                header.spawn((
                    Text::new("01 / 05"),
                    ui_font(&ui_font_res, 12.0),
                    TextColor(TEXT_MUTED),
                    QuestStepLabel,
                ));
            });

            // 細いディバイダ
            root.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(1.0),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.7, 0.82, 0.95, 0.28)),
            ));

            // 現在の目標（長い説明文はパネル幅で折り返す）
            root.spawn((
                Text::new(""),
                quest_font(&asset_server, 20.0),
                TextColor(TEXT_MAIN),
                TextLayout::new(Justify::Left, LineBreak::WordOrCharacter),
                QuestCurrentText,
                Node {
                    width: Val::Percent(100.0),
                    max_width: Val::Percent(100.0),
                    ..default()
                },
            ));

            // 次の目標（現在の目標より一段小さく薄く、区別を明確にする）
            root.spawn((
                Text::new(""),
                quest_font(&asset_server, 14.0),
                TextColor(TEXT_MUTED),
                TextLayout::new(Justify::Left, LineBreak::WordOrCharacter),
                QuestNextText,
                Node {
                    width: Val::Percent(100.0),
                    max_width: Val::Percent(100.0),
                    ..default()
                },
            ));

            // 進捗バー（トラック＋フィル＋端のダイヤモンド感）
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(6.0),
                width: Val::Percent(100.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Node {
                        width: Val::Px(6.0),
                        height: Val::Px(6.0),
                        ..default()
                    },
                    BackgroundColor(ACCENT_DIM),
                ));
                row.spawn((
                    Node {
                        flex_grow: 1.0,
                        height: Val::Px(4.0),
                        ..default()
                    },
                    BackgroundColor(BAR_TRACK),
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
            });

            // ステップインジケータ（菱形っぽい小さめスクエアを回転相当で見せる）
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(8.0),
                align_items: AlignItems::Center,
                margin: UiRect::top(Val::Px(2.0)),
                ..default()
            })
            .with_children(|dots| {
                for index in 0..QUEST_STEP_COUNT {
                    dots.spawn((
                        Node {
                            width: Val::Px(10.0),
                            height: Val::Px(10.0),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(DOT_IDLE),
                        BorderColor::all(Color::srgba(0.7, 0.8, 0.9, 0.25)),
                        QuestStepDot(index),
                    ));
                }
            });

            // コンプリート表示（普段は非表示）
            root.spawn((
                Text::new("全てのクエストを達成！"),
                quest_font(&asset_server, 17.0),
                TextColor(GOLD),
                QuestCompleteText,
                Visibility::Hidden,
            ));
        });
}

/// クエスト状態の変化を表示へ反映する。
pub(crate) fn update_quest_log(
    quest: Res<QuestState>,
    mut current_query: Query<
        &mut Text,
        (
            With<QuestCurrentText>,
            Without<QuestCompleteText>,
            Without<QuestStepLabel>,
            Without<QuestNextText>,
        ),
    >,
    mut next_query: Query<
        &mut Text,
        (
            With<QuestNextText>,
            Without<QuestCurrentText>,
            Without<QuestCompleteText>,
            Without<QuestStepLabel>,
        ),
    >,
    mut step_label_query: Query<
        &mut Text,
        (
            With<QuestStepLabel>,
            Without<QuestCurrentText>,
            Without<QuestCompleteText>,
        ),
    >,
    mut progress_query: Query<
        (&QuestProgressFill, &mut Node),
        (Without<QuestStepDot>, Without<QuestProgressBar>),
    >,
    mut dot_query: Query<
        (&QuestStepDot, &mut BackgroundColor, &mut BorderColor),
        (
            With<QuestStepDot>,
            Without<QuestProgressBar>,
            Without<QuestProgressFill>,
        ),
    >,
    mut complete_query: Query<
        (&mut Text, &mut Visibility),
        (With<QuestCompleteText>, Without<QuestCurrentText>),
    >,
    mut bar_query: Query<
        &mut BackgroundColor,
        (
            With<QuestProgressBar>,
            Without<QuestProgressFill>,
            Without<QuestStepDot>,
        ),
    >,
) {
    let current = current_quest_step(&quest);

    for mut text in &mut current_query {
        let body = match current {
            Some(index) => quest_step_text(&quest, index),
            None => String::new(),
        };
        if text.0 != body {
            text.0 = body;
        }
    }

    for mut text in &mut next_query {
        // 次の目標：現在ステップの1つ先。最終ステップ中・全完了時は空。
        let body =
            match current.and_then(|index| (index + 1 < QUEST_STEP_COUNT).then_some(index + 1)) {
                Some(index) => format!("次：{}", quest_step_label(index)),
                None => String::new(),
            };
        if text.0 != body {
            text.0 = body;
        }
    }

    for mut text in &mut step_label_query {
        let label = match current {
            Some(index) => format!("{:02} / {:02}", index + 1, QUEST_STEP_COUNT),
            None => format!("{:02} / {:02}", QUEST_STEP_COUNT, QUEST_STEP_COUNT),
        };
        if text.0 != label {
            text.0 = label;
        }
    }

    let progress = current
        .map(|i| quest_step_progress(&quest, i))
        .unwrap_or(1.0);
    for (_, mut node) in &mut progress_query {
        let width = Val::Percent(progress * 100.0);
        if node.width != width {
            node.width = width;
        }
    }
    for mut bg in &mut bar_query {
        let color = if current.is_none() { GOLD } else { BAR_TRACK };
        if *bg != BackgroundColor(color) {
            *bg = BackgroundColor(color);
        }
    }

    for (dot, mut bg, mut border) in &mut dot_query {
        let (fill, edge) = match current {
            Some(cur) if dot.0 == cur => (ACCENT, Color::srgba(0.85, 0.95, 1.0, 0.85)),
            _ if quest_step_done(&quest, dot.0) => {
                (ACCENT_DIM, Color::srgba(0.55, 0.8, 0.95, 0.45))
            }
            _ => (DOT_IDLE, Color::srgba(0.7, 0.8, 0.9, 0.25)),
        };
        if *bg != BackgroundColor(fill) {
            *bg = BackgroundColor(fill);
        }
        let want_border = BorderColor::all(edge);
        if *border != want_border {
            *border = want_border;
        }
    }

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
        // クリスタル未出現の間は「ドラゴンと戦う」が継続扱い。
        assert!(!quest_step_done(&state, 3));
        // クリスタルが出現して初めてステップ3が完了扱いになる。
        state.crystals_spawned = 6;
        assert!(quest_step_done(&state, 3));

        // クリスタルは1個壊しただけでは完了しない。
        state.crystals_destroyed = 1;
        assert!(!quest_step_done(&state, 4));
        // 出現済みを全て壊し切ると完了する。
        state.crystals_destroyed = 6;
        state.crystal_cleared = true;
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
        state.crystals_spawned = 6;
        state.crystal_cleared = true;
        assert_eq!(current_quest_step(&state), None);
    }
}
