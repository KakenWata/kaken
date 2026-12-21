//! プレイヤー名の入力・永続化。
//!
//! Bevy UI にテキスト入力は無いので、`KeyboardInput` メッセージの
//! `text` を拾って1文字ずつ追記する簡易実装。名前は
//! `player_name.txt` に保存し、ランキング記録時の既定名になる。
//! GameClear のリザルトとランキングパネルに入力欄を置ける。

use bevy::camera::visibility::InheritedVisibility;
use bevy::input::ButtonState;
use bevy::prelude::*;

use crate::UiFont;

pub const PLAYER_NAME_FILE_NAME: &str = "player_name.txt";
pub const MAX_PLAYER_NAME_LEN: usize = 12;
const DEFAULT_PLAYER_NAME: &str = "PLAYER";

/// 名前として受け付ける文字。制御文字と空白のみを弾く
/// （和文・記号も NotoSansJP/Orbitron で表示できる範囲なら許容）。
fn is_name_char(c: char) -> bool {
    !c.is_control() && !c.is_whitespace()
}

pub fn sanitize_player_name(name: &str) -> String {
    let filtered: String = name.chars().filter(|c| is_name_char(*c)).collect();
    filtered
        .chars()
        .take(MAX_PLAYER_NAME_LEN)
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn load_player_name() -> String {
    std::fs::read_to_string(PLAYER_NAME_FILE_NAME)
        .ok()
        .map(|text| sanitize_player_name(text.trim()))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| DEFAULT_PLAYER_NAME.to_string())
}

pub fn save_player_name(name: &str) {
    let name = sanitize_player_name(name);
    if name.is_empty() {
        return;
    }
    if let Err(error) = std::fs::write(PLAYER_NAME_FILE_NAME, format!("{name}\n")) {
        warn!("[NameEntry] Failed to save player name: {error}");
    }
}

/// 入力欄のルート。現在の名前を保持する。
#[derive(Component)]
pub struct NameEntryField {
    pub name: String,
    /// GameClear の記録済みエントリへ名前を反映するための
    /// (score, clear_time)。ランキングパネルでは None。
    pub record_target: Option<(u32, f32)>,
}

/// 入力欄内の現在値テキスト。
#[derive(Component)]
pub struct NameEntryValue;

const NAME_ENTRY_BG: Color = Color::srgba(0.03, 0.04, 0.08, 0.9);
const NAME_ENTRY_FG: Color = Color::srgb(0.9, 0.92, 0.98);
const NAME_ENTRY_LABEL: Color = Color::srgb(0.6, 0.65, 0.75);

/// 名前入力欄を `parent` に追加する。
/// `record_target` を渡すと、変更時に `leaderboard::rename_recorded_entry`
/// で記録済みエントリの名前も更新する。
pub fn spawn_name_entry(
    parent: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    initial_name: &str,
    record_target: Option<(u32, f32)>,
) {
    parent
        .spawn((
            NameEntryField {
                name: sanitize_player_name(initial_name),
                record_target,
            },
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(4.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(Color::srgba(0.4, 0.5, 0.7, 0.5)),
            BackgroundColor(NAME_ENTRY_BG),
        ))
        .with_children(|entry| {
            entry.spawn((
                Text::new("PLAYER NAME"),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(NAME_ENTRY_LABEL),
            ));
            entry.spawn((
                NameEntryValue,
                Text::new(sanitize_player_name(initial_name)),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(20.0),
                    ..default()
                },
                TextColor(NAME_ENTRY_FG),
            ));
            entry.spawn((
                Text::new("type to edit"),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(NAME_ENTRY_LABEL),
            ));
        });
}

/// 入力欄が存在するステート（StartMenu/GameOver/GameClear）で登録する。
/// キーボード入力を拾って名前を更新し、`player_name.txt` へ保存する。
pub fn update_name_entry(
    mut keyboard_events: MessageReader<bevy::input::keyboard::KeyboardInput>,
    buttons: Res<ButtonInput<KeyCode>>,
    mut fields: Query<(&mut NameEntryField, &Children, &InheritedVisibility)>,
    mut value_texts: Query<&mut Text, With<NameEntryValue>>,
) {
    let backspace = buttons.just_pressed(KeyCode::Backspace);
    let typed: Vec<char> = keyboard_events
        .read()
        .filter(|event| event.state == ButtonState::Pressed)
        .filter_map(|event| event.text.as_deref())
        .flat_map(|text| text.chars())
        .filter(|c| is_name_char(*c))
        .collect();
    if typed.is_empty() && !backspace {
        return;
    }

    for (mut field, children, inherited_visibility) in &mut fields {
        // パネル/リザルトが非表示の間は入力を受け付けない
        // （動画再生中やランキングを閉じている間の誤入力を防ぐ）。
        if !inherited_visibility.get() {
            continue;
        }
        let before = field.name.clone();
        for c in &typed {
            if field.name.chars().count() < MAX_PLAYER_NAME_LEN {
                field.name.push(*c);
            }
        }
        if backspace {
            field.name.pop();
        }
        if field.name == before {
            continue;
        }
        save_player_name(&field.name);
        if let Some((score, clear_time)) = field.record_target {
            crate::menu::leaderboard::rename_recorded_entry(score, clear_time, &field.name);
        }
        for child in children {
            if let Ok(mut text) = value_texts.get_mut(*child) {
                **text = field.name.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_truncates_and_drops_control_chars() {
        assert_eq!(sanitize_player_name("abc\u{7}def"), "abcdef");
        assert_eq!(sanitize_player_name("  pad  "), "pad");
        let long = "a".repeat(20);
        assert_eq!(sanitize_player_name(&long).len(), MAX_PLAYER_NAME_LEN);
    }
}
