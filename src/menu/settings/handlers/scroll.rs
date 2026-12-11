use super::super::components::*;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

/// 設定タブのコンテンツをマウスホイールでスクロールする。
/// ScrollPosition のクランプは bevy_ui のレイアウト側で行われる。
pub fn scroll_developer_tab(
    mut wheel_events: MessageReader<MouseWheel>,
    mut areas: Query<(&RelativeCursorPosition, &mut ScrollPosition), With<SettingsScrollArea>>,
) {
    let mut delta = 0.0f32;
    for event in wheel_events.read() {
        let scale = match event.unit {
            MouseScrollUnit::Line => 40.0,
            MouseScrollUnit::Pixel => 1.0,
        };
        delta += event.y * scale;
    }
    if delta == 0.0 {
        return;
    }

    for (cursor, mut scroll) in &mut areas {
        if cursor.cursor_over() {
            scroll.0.y -= delta;
        }
    }
}
