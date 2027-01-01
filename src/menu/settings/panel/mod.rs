//! 設定パネルのUI構築。
//!
//! 旧 `panel.rs`（約1000行）を責務ごとに分割したモジュール群。
//! - `widgets`: 行ビルダー・スライダー/ステッパー等の共通ウィジェット
//! - `tabs`: Video/Audio/Keybind/Developer/Credit 各タブの構築
//! - `readme`: クレジットタブのREADME表示パネル
//!
//! レイアウトは「左カテゴリナビ＋右設定パネル」の2カラム構成。
//! 横並びタブは廃止し、左ナビの選択状態は `update_settings_nav_style`
//! （handlers/buttons.rs）が `SettingsTab` リソースに同期して描く。

mod readme;
mod tabs;
mod widgets;

#[allow(unused_imports)]
pub use widgets::{SLIDER_THUMB_SIZE, SLIDER_TRACK_HEIGHT, SLIDER_TRACK_WIDTH, SLIDER_TRAVEL};

use readme::*;
use tabs::*;
use widgets::*;

use super::components::*;
use super::ENABLE_DEV_SETTINGS;
use crate::UiFont;
use bevy::prelude::*;

/// 設定画面の配色。ダークグレーの半透明パネル＋白基調の文字。
const PANEL_SILVER: Color = Color::srgba(0.72, 0.77, 0.86, 0.4);
const NAV_TEXT_IDLE: Color = Color::srgb(0.48, 0.52, 0.60);
const NAV_TEXT_SELECTED: Color = Color::srgb(0.96, 0.97, 1.0);
const HEADER_TEXT: Color = Color::srgb(0.85, 0.88, 0.94);

/// 左ナビゲーションの1項目。タブ切替マーカー（VideoTab 等）を
/// そのまま持たせるため `settings_tab_buttons` が無改修で動く。
fn spawn_nav_item<T: DefaultMarker>(
    nav: &mut ChildSpawnerCommands,
    label: &str,
    ui_font: &UiFont,
) {
    nav.spawn((
        T::default_marker(),
        Button,
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(46.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            padding: UiRect::left(Val::Px(20.0)),
            column_gap: Val::Px(12.0),
            ..default()
        },
        BackgroundColor(Color::NONE),
    ))
    .with_children(|item| {
        // 選択中のみ表示する左端の矢印インジケーター。
        item.spawn((
            SettingsNavArrow,
            Node {
                width: Val::Px(3.0),
                height: Val::Px(18.0),
                ..default()
            },
            BackgroundColor(NAV_TEXT_SELECTED),
            Visibility::Hidden,
        ));
        item.spawn((
            SettingsNavLabel,
            Text::new(label),
            text_font(28.0, ui_font),
            TextColor(NAV_TEXT_IDLE),
        ));
    });
}

pub fn create_settings_panel(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
    let f = |s| text_font(s, ui_font);
    parent
        .spawn((
            SettingsPanel,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
        ))
        .with_children(|overlay| {
            // メインカード: 画面の約78%×84%。角丸は抑えめ。
            overlay
                .spawn((
                    Node {
                        width: Val::Percent(78.0),
                        height: Val::Percent(84.0),
                        min_width: Val::Px(860.0),
                        min_height: Val::Px(560.0),
                        flex_direction: FlexDirection::Column,
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BorderColor::all(PANEL_SILVER),
                    BackgroundColor(Color::srgba(0.045, 0.05, 0.07, 0.96)),
                ))
                .with_children(|panel| {
                    // ---- 上部バー: 左上に ESC BACK、中央に小さな題名 ----
                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(48.0),
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            padding: UiRect::horizontal(Val::Px(20.0)),
                            ..default()
                        })
                        .with_children(|top| {
                            top.spawn((
                                SettingsBackButton,
                                Button,
                                Node {
                                    height: Val::Px(30.0),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    padding: UiRect::horizontal(Val::Px(12.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                BorderColor::all(Color::srgba(0.6, 0.65, 0.75, 0.4)),
                                BackgroundColor(Color::srgba(0.1, 0.11, 0.15, 0.8)),
                            ))
                            .with_child((
                                Text::new("ESC BACK"),
                                f(14.0),
                                TextColor(HEADER_TEXT),
                            ));
                            top.spawn((
                                Text::new("SETTINGS"),
                                f(15.0),
                                TextColor(Color::srgb(0.5, 0.54, 0.62)),
                            ));
                            // 右側は RESET/SAVE が下段にあるため空のスペーサ。
                            top.spawn(Node {
                                width: Val::Px(80.0),
                                ..default()
                            });
                        });

                    // ---- 本体: 左ナビ＋右コンテンツ ----
                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_grow: 1.0,
                            flex_direction: FlexDirection::Row,
                            min_height: Val::Px(0.0),
                            ..default()
                        })
                        .with_children(|body| {
                            // 左: カテゴリナビゲーション（縦並び）。
                            body.spawn(Node {
                                width: Val::Px(200.0),
                                height: Val::Percent(100.0),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::Center,
                                row_gap: Val::Px(4.0),
                                padding: UiRect::vertical(Val::Px(12.0)),
                                border: UiRect::right(Val::Px(1.0)),
                                ..default()
                            })
                            .with_children(|nav| {
                                spawn_nav_item::<VideoTab>(nav, "VIDEO", ui_font);
                                spawn_nav_item::<AudioTab>(nav, "AUDIO", ui_font);
                                spawn_nav_item::<KeybindTab>(nav, "KEYBIND", ui_font);
                                if ENABLE_DEV_SETTINGS {
                                    spawn_nav_item::<DeveloperTab>(nav, "DEV", ui_font);
                                }
                                spawn_nav_item::<CreditTab>(nav, "CREDIT", ui_font);
                            });

                            // 右: 選択カテゴリの設定項目。
                            // 各タブは絶対配置でこの領域いっぱいに広がる。
                            body.spawn(Node {
                                flex_grow: 1.0,
                                height: Val::Percent(100.0),
                                position_type: PositionType::Relative,
                                padding: UiRect::all(Val::Px(18.0)),
                                ..default()
                            })
                            .with_children(|content_area| {
                                spawn_video_tab(content_area, ui_font);
                                spawn_audio_tab(content_area, ui_font);
                                spawn_keybind_tab(content_area, ui_font);
                                if ENABLE_DEV_SETTINGS {
                                    spawn_developer_tab(content_area, ui_font);
                                }
                                spawn_credit_tab(content_area, ui_font);
                            });
                        });

                    // ---- 下部バー: 右下に RESET / SAVE ----
                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(52.0),
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::FlexEnd,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(10.0),
                            padding: UiRect::horizontal(Val::Px(20.0)),
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn(menu_button::<SettingsResetButton>("RESET", ui_font));
                            row.spawn(menu_button::<SettingsSaveButton>("SAVE", ui_font));
                        });

                    spawn_readme_panel(panel, ui_font);
                });
        });
}
