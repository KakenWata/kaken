//! 現在の日時を右上に表示するデバッグオーバーレイ。
//!
//! 設定 Dev タブの "日時表示" トグル
//! （`GameSettings::show_datetime_debug`）で表示/非表示を切り替える。
//! 文字列は 0.5 秒ごとにだけ再評価し、変化があった時だけ
//! テキストを書き換える（毎フレームの再レイアウトを避ける）。

use bevy::prelude::*;

use crate::menu::hud::debug_column::DebugOverlayColumn;
use crate::menu::settings::GameSettings;

/// 日時テキストの再評価間隔[s]。秒が変わるたびに更新すれば十分。
const DATETIME_UPDATE_INTERVAL: f32 = 0.5;

#[derive(Component)]
pub(crate) struct DateTimeOverlayRoot;

#[derive(Component)]
pub(crate) struct DateTimeOverlayText;

pub(crate) fn setup_datetime_overlay(
    mut commands: Commands,
    settings: Res<GameSettings>,
    columns: Query<Entity, With<DebugOverlayColumn>>,
) {
    let visibility = if settings.show_datetime_debug {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    // 右上カラムがあればその子にして縦積みに参加させる。
    // カラムが無い場合（単体テスト等）は従来通り右上に絶対配置する。
    let in_column = columns.single().is_ok();
    let node = Node {
        position_type: if in_column {
            PositionType::Relative
        } else {
            PositionType::Absolute
        },
        top: if in_column { Val::Auto } else { Val::Px(16.0) },
        right: if in_column { Val::Auto } else { Val::Px(16.0) },
        padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
        border: UiRect::all(Val::Px(1.0)),
        ..default()
    };

    let root_id = {
        let mut root = commands.spawn((
            DateTimeOverlayRoot,
            node,
            visibility,
            BorderColor::all(Color::srgba(0.4, 0.9, 0.7, 0.4)),
            BackgroundColor(Color::srgba(0.04, 0.07, 0.06, 0.75)),
            ZIndex(100),
        ));
        root.with_children(|root| {
            root.spawn((
                DateTimeOverlayText,
                Text::new("Date: --"),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(Color::srgba(0.8, 0.95, 0.85, 0.95)),
            ));
        });
        root.id()
    };
    if let Ok(column) = columns.single() {
        commands.entity(root_id).insert(ChildOf(column));
    }
}

pub(crate) fn sync_datetime_overlay_visibility(
    settings: Res<GameSettings>,
    mut query: Query<&mut Visibility, With<DateTimeOverlayRoot>>,
) {
    if !settings.is_changed() {
        return;
    }

    for mut visibility in &mut query {
        *visibility = if settings.show_datetime_debug {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// ローカル日時を "YYYY-MM-DD HH:MM:SS" 形式で返す。
/// `time` クレートの `now_local` が失敗した場合（タイムゾーン不明な
/// 環境）は UTC にフォールバックし、末尾に "Z" を付けて区別する。
fn local_datetime_text() -> String {
    match time::OffsetDateTime::now_local() {
        Ok(now) => format!(
            "Date: {:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            now.year(),
            now.month() as u8,
            now.day(),
            now.hour(),
            now.minute(),
            now.second(),
        ),
        Err(_) => match time::OffsetDateTime::now_utc().to_offset(time::UtcOffset::UTC) {
            now => format!(
                "Date: {:04}-{:02}-{:02} {:02}:{:02}:{:02}Z",
                now.year(),
                now.month() as u8,
                now.day(),
                now.hour(),
                now.minute(),
                now.second(),
            ),
        },
    }
}

pub(crate) fn update_datetime_overlay(
    settings: Res<GameSettings>,
    time_: Res<Time>,
    mut text_query: Query<&mut Text, With<DateTimeOverlayText>>,
    mut elapsed: Local<f32>,
) {
    if !settings.show_datetime_debug {
        return;
    }

    *elapsed += time_.delta_secs();
    if *elapsed < DATETIME_UPDATE_INTERVAL {
        return;
    }
    *elapsed = 0.0;

    let text = local_datetime_text();
    for mut label in &mut text_query {
        if label.0 != text {
            **label = text.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datetime_text_is_well_formed() {
        let text = local_datetime_text();
        // "Date: YYYY-MM-DD HH:MM:SS" または UTC フォールバックの "...Z"。
        assert!(text.starts_with("Date: "));
        assert!(text.len() >= "Date: 0000-00-00 00:00:00".len());
        let body = &text["Date: ".len()..];
        assert!(body.chars().nth(4) == Some('-'));
        assert!(body.chars().nth(7) == Some('-'));
        assert!(body.chars().nth(10) == Some(' '));
        assert!(body.chars().nth(13) == Some(':'));
        assert!(body.chars().nth(16) == Some(':'));
    }
}
