use bevy::prelude::*;

use crate::UiFont;
use crate::gameplay::{JP_FONT, SHOW_CONTROLS_TUTORIAL};

/// チュートリアル専用カメラ。HPバー(60)・スキルHUD(50)より手前に描画する。
#[derive(Component)]
pub(crate) struct TutorialCamera;

/// チュートリアルオーバーレイのルート。任意のキー/ボタン入力で消える。
#[derive(Component)]
pub(crate) struct ControlsTutorialRoot;

struct TutorialRow {
    key: &'static str,
    description: &'static str,
}

const TUTORIAL_ROWS: &[TutorialRow] = &[
    TutorialRow {
        key: "W A S D",
        description: "移動",
    },
    TutorialRow {
        key: "マウス",
        description: "視点操作",
    },
    TutorialRow {
        key: "Space",
        description: "ジャンプ",
    },
    TutorialRow {
        key: "Shift",
        description: "ダッシュ",
    },
    TutorialRow {
        key: "左クリック",
        description: "攻撃（連続でコンボ）",
    },
    TutorialRow {
        key: "右クリック",
        description: "パリィ（被弾直前に押す・連打不可）",
    },
    TutorialRow {
        key: "Q",
        description: "スキルA：追尾する氷の剣",
    },
    TutorialRow {
        key: "E",
        description: "スキルB：氷の範囲攻撃",
    },
    TutorialRow {
        key: "Esc",
        description: "ポーズメニュー",
    },
];

fn tutorial_font(asset_server: &AssetServer, size: f32) -> TextFont {
    TextFont {
        font: FontSource::Handle(asset_server.load(JP_FONT)),
        font_size: FontSize::Px(size),
        ..default()
    }
}

pub(crate) fn setup_controls_tutorial(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    ui_font: Res<UiFont>,
) {
    if !SHOW_CONTROLS_TUTORIAL {
        return;
    }

    commands.spawn((
        TutorialCamera,
        Camera2d,
        Camera {
            order: 70,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));

    commands
        .spawn((
            ControlsTutorialRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                display: Display::Flex,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|root| {
            // 全画面の暗転（ゲーム画面は透かして見える）
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
            ));

            // 中央パネル
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(14.0),
                    padding: UiRect::all(Val::Px(36.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.05, 0.08, 0.92)),
                BorderColor::all(Color::srgba(0.7, 0.75, 0.9, 0.8)),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("操作方法"),
                    tutorial_font(&asset_server, 34.0),
                    TextColor(Color::srgb(0.9, 0.93, 1.0)),
                ));

                panel
                    .spawn((Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        margin: UiRect::vertical(Val::Px(8.0)),
                        ..default()
                    },))
                    .with_children(|rows| {
                        for row in TUTORIAL_ROWS {
                            rows.spawn((Node {
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(20.0),
                                align_items: AlignItems::Center,
                                ..default()
                            },))
                                .with_children(|line| {
                                    line.spawn((
                                        Text::new(row.key),
                                        tutorial_font(&asset_server, 22.0),
                                        TextColor(Color::srgb(0.55, 0.8, 1.0)),
                                    ));
                                    line.spawn((
                                        Text::new(row.description),
                                        tutorial_font(&asset_server, 20.0),
                                        TextColor(Color::srgb(0.9, 0.9, 0.92)),
                                    ));
                                });
                        }
                    });

                panel.spawn((
                    Text::new("何かキーを押すと閉じます"),
                    TextFont {
                        font: FontSource::Handle(ui_font.0.clone()),
                        font_size: FontSize::Px(18.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.6, 0.6, 0.65)),
                ));
            });
        });
}

/// 何かキー/マウスボタンが押されたらチュートリアルを閉じる。
pub(crate) fn dismiss_controls_tutorial(
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    tutorial_roots: Query<Entity, With<ControlsTutorialRoot>>,
    mut commands: Commands,
) {
    let Ok(root) = tutorial_roots.single() else {
        return;
    };

    let key_pressed = keys.get_just_pressed().next().is_some();
    let mouse_pressed = mouse_buttons.get_just_pressed().next().is_some();

    if key_pressed || mouse_pressed {
        commands.entity(root).despawn();
    }
}

/// InGame を抜ける際に残っていれば掃除する。
pub(crate) fn cleanup_controls_tutorial(
    mut commands: Commands,
    tutorial_entities: Query<Entity, Or<(With<ControlsTutorialRoot>, With<TutorialCamera>)>>,
) {
    for entity in &tutorial_entities {
        commands.entity(entity).despawn();
    }
}
