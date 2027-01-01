//! プレイヤー名の入力・永続化。
//!
//! Bevy UI にテキスト入力は無いので、`KeyboardInput` メッセージの
//! `text` を拾って1文字ずつ追記する簡易実装。和文入力は OS の IME が
//! `Ime::Commit` で確定文字列を届けるため、こちらも併せて拾う
//! （`KeyboardInput.text` には IME 確定文字は乗らない）。
//! 名前は `player_name.txt` に保存し、ランキング記録時の既定名になる。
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
    /// IME の変換中テキスト（Preedit）。確定（Commit）されるまで
    /// `name` には入れず、入力欄には「変換中」として表示だけする。
    pub preedit: String,
    /// GameClear の記録済みエントリへ名前を反映するための
    /// (score, clear_time)。ランキングパネルでは None。
    pub record_target: Option<(u32, f32)>,
}

/// 入力欄内の現在値テキスト。
#[derive(Component)]
pub struct NameEntryValue;

/// 入力欄のルートノード（境界色の更新用）
#[derive(Component)]
pub struct NameEntryRoot;

const NAME_ENTRY_BG: Color = Color::srgba(0.03, 0.04, 0.08, 0.95);
const NAME_ENTRY_FG: Color = Color::srgb(0.9, 0.92, 0.98);
const NAME_ENTRY_LABEL: Color = Color::srgb(0.6, 0.65, 0.75);
const NAME_ENTRY_BORDER: Color = Color::srgba(0.4, 0.5, 0.7, 0.6);
const NAME_ENTRY_BORDER_ACTIVE: Color = Color::srgba(0.7, 0.8, 1.0, 0.9);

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
                preedit: String::new(),
                record_target,
            },
            NameEntryRoot,
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                padding: UiRect::axes(Val::Px(16.0), Val::Px(10.0)),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BorderColor::all(NAME_ENTRY_BORDER_ACTIVE),
            BackgroundColor(NAME_ENTRY_BG),
        ))
        .with_children(|entry| {
            entry.spawn((
                Text::new("PLAYER NAME"),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(NAME_ENTRY_LABEL),
                Node {
                    margin: UiRect::bottom(Val::Px(2.0)),
                    ..default()
                },
            ));
            entry.spawn((
                NameEntryValue,
                Text::new(sanitize_player_name(initial_name)),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(24.0),
                    ..default()
                },
                TextColor(NAME_ENTRY_FG),
                Node {
                    min_width: Val::Px(200.0),
                    min_height: Val::Px(32.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ));
            entry.spawn((
                Text::new("Type to edit · Backspace to delete"),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(NAME_ENTRY_LABEL),
                Node {
                    margin: UiRect::top(Val::Px(2.0)),
                    ..default()
                },
            ));
        });
}

/// Ranking footer用のコンパクトな名前入力欄。
pub fn spawn_ranking_name_entry(
    parent: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    initial_name: &str,
) {
    parent
        .spawn((
            NameEntryField {
                name: sanitize_player_name(initial_name),
                preedit: String::new(),
                record_target: None,
            },
            NameEntryRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(36.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(Val::Px(8.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(NAME_ENTRY_BORDER_ACTIVE),
            BackgroundColor(Color::srgba(8.0 / 255.0, 13.0 / 255.0, 22.0 / 255.0, 0.8)),
        ))
        .with_children(|entry| {
            entry.spawn((
                NameEntryValue,
                Text::new(sanitize_player_name(initial_name)),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgb(0.945, 0.961, 0.976)),
                Node {
                    width: Val::Percent(100.0),
                    min_height: Val::Px(36.0),
                    justify_content: JustifyContent::FlexStart,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ));
        });
}

/// 入力欄が存在するステート（StartMenu/GameOver/GameClear）で登録する。
/// キーボード入力と IME 確定文字を拾って名前を更新し、
/// `player_name.txt` へ保存する。末尾には点滅キャレットを表示して
/// 「今入力できる」ことを分かりやすくする。
pub fn update_name_entry(
    mut keyboard_events: MessageReader<bevy::input::keyboard::KeyboardInput>,
    mut ime_events: MessageReader<bevy::window::Ime>,
    buttons: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut fields: Query<(
        &mut NameEntryField,
        &Children,
        &InheritedVisibility,
        &mut BorderColor,
    )>,
    mut value_texts: Query<&mut Text, With<NameEntryValue>>,
) {
    let backspace = buttons.just_pressed(KeyCode::Backspace);
    let mut typed: Vec<char> = keyboard_events
        .read()
        .filter(|event| event.state == ButtonState::Pressed)
        .filter_map(|event| event.text.as_deref())
        .flat_map(|text| text.chars())
        .filter(|c| is_name_char(*c))
        .collect();
    // IME の確定文字列（ひらがな→漢字変換の結果など）を追記する。
    // Preedit（変換中の未確定文字）は `name` には入れず、
    // 入力欄への表示だけに使う。変換中であることが見えるように
    // 最新の Preedit を保持し、Commit/Disabled でクリアする。
    let mut preedit_update: Option<String> = None;
    for event in ime_events.read() {
        debug!("[NameEntry] IME event: {event:?}");
        match event {
            bevy::window::Ime::Commit { value, .. } => {
                typed.extend(value.chars().filter(|c| is_name_char(*c)));
                // 確定したので変換中文字列は消す。
                preedit_update = Some(String::new());
            }
            bevy::window::Ime::Preedit { value, .. } => {
                preedit_update = Some(value.clone());
            }
            bevy::window::Ime::Disabled { .. } => {
                preedit_update = Some(String::new());
            }
            _ => {}
        }
    }

    // キャレットの点滅（0.5秒周期）。名前が変わった時だけでなく
    // 毎フレーム評価して、入力が無い間も点滅し続ける。
    let caret_on = (time.elapsed_secs() * 2.0).floor() as i64 % 2 == 0;
    let caret = if caret_on { "▌" } else { "" };

    // 境界の点滅（1秒周期でより目立つ）
    let border_on = (time.elapsed_secs() * 1.0).floor() as i64 % 2 == 0;
    let current_border_color = if border_on {
        NAME_ENTRY_BORDER_ACTIVE
    } else {
        NAME_ENTRY_BORDER
    };

    for (mut field, children, inherited_visibility, mut border_color) in &mut fields {
        // パネル/リザルトが非表示の間は入力を受け付けない
        // （動画再生中やランキングを閉じている間の誤入力を防ぐ）。
        if !inherited_visibility.get() {
            continue;
        }

        // 境界色を更新（点滅効果）
        *border_color = BorderColor::all(current_border_color);

        // 変換中テキストを反映（イベントがあったフレームのみ更新）。
        if let Some(preedit) = &preedit_update {
            field.preedit = preedit.clone();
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
        if field.name != before {
            save_player_name(&field.name);
            if let Some((score, clear_time)) = field.record_target {
                crate::menu::leaderboard::rename_recorded_entry(score, clear_time, &field.name);
            }
        }
        // 名前＋変換中文字列＋キャレットを毎フレーム同期する
        // （点滅と Preedit の追従のため）。
        for child in children {
            if let Ok(mut text) = value_texts.get_mut(*child) {
                let display = format!("{}{}{}", field.name, field.preedit, caret);
                if **text != display {
                    **text = display;
                }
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
