//! 設定パネルのUI構築。
//!
//! 旧 `panel.rs`（約1000行）を責務ごとに分割したモジュール群。
//! - `widgets`: 行ビルダー・スライダー/ステッパー等の共通ウィジェット
//! - `tabs`: Video/Audio/Keybind/Developer/Credit 各タブの構築
//! - `readme`: クレジットタブのREADME表示パネル

mod readme;
mod tabs;
mod widgets;

#[allow(unused_imports)]
pub use widgets::{
    SLIDER_THUMB_SIZE, SLIDER_TRACK_HEIGHT, SLIDER_TRACK_WIDTH, SLIDER_TRAVEL,
};

use readme::*;
use tabs::*;
use widgets::*;

use super::components::*;
use crate::UiFont;
use bevy::prelude::*;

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
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    Node {
                        width: Val::Px(640.0),
                        height: Val::Px(520.0),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::FlexStart,
                        align_items: AlignItems::Stretch,
                        padding: UiRect::all(Val::Px(16.0)),
                        row_gap: Val::Px(12.0),
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    BorderColor::all(Color::srgb(0.45, 0.45, 0.6)),
                    BackgroundColor(Color::srgba(0.05, 0.05, 0.08, 0.95)),
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Text::new("Settings"),
                        f(32.0),
                        TextColor(Color::WHITE),
                        Node {
                            align_self: AlignSelf::Center,
                            margin: UiRect::bottom(Val::Px(4.0)),
                            ..default()
                        },
                    ));

                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(48.0),
                            justify_content: JustifyContent::SpaceEvenly,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn(tab_button::<VideoTab>("Video", ui_font));
                            row.spawn(tab_button::<AudioTab>("Audio", ui_font));
                            row.spawn(tab_button::<KeybindTab>("Keybind", ui_font));
                            row.spawn(tab_button::<DeveloperTab>("Dev", ui_font));
                            row.spawn(tab_button::<CreditTab>("Credit", ui_font));
                        });

                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_grow: 1.0,
                            position_type: PositionType::Relative,
                            ..default()
                        })
                        .with_children(|content_area| {
                            spawn_video_tab(content_area, ui_font);
                            spawn_audio_tab(content_area, ui_font);
                            spawn_keybind_tab(content_area, ui_font);
                            spawn_developer_tab(content_area, ui_font);
                            spawn_credit_tab(content_area, ui_font);
                        });

                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::SpaceEvenly,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn(menu_button::<SettingsResetButton>("Reset", ui_font));
                            row.spawn(menu_button::<SettingsSaveButton>("Save", ui_font));
                            row.spawn(menu_button::<SettingsBackButton>("Back", ui_font));
                        });

                    spawn_readme_panel(panel, ui_font);
                });
        });
}
