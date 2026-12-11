use super::super::components::*;
use super::widgets::*;
use crate::UiFont;
use bevy::prelude::*;
use bevy::ui::{Overflow, OverflowAxis, RelativeCursorPosition};

const README_MARKDOWN: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"));

pub(super) fn spawn_readme_panel(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
    let f = |s| text_font(s, ui_font);
    parent
        .spawn((
            ReadmePanel,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(16.0)),
                row_gap: Val::Px(8.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BorderColor::all(Color::srgb(0.45, 0.45, 0.6)),
            BackgroundColor(Color::srgba(0.05, 0.05, 0.08, 0.98)),
        ))
        .with_children(|panel| {
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(40.0),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|header| {
                    header.spawn((
                        Text::new("README"),
                        f(28.0),
                        TextColor(Color::WHITE),
                    ));
                    header.spawn((
                        ReadmeCloseButton,
                        Button,
                        Node {
                            width: Val::Px(90.0),
                            height: Val::Px(32.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
                        children![(
                            Text::new("Close"),
                            f(18.0),
                            TextColor(Color::WHITE),
                        )],
                    ));
                });

            panel
                .spawn((
                    SettingsScrollArea,
                    RelativeCursorPosition::default(),
                    Node {
                        width: Val::Percent(100.0),
                        flex_grow: 1.0,
                        overflow: Overflow {
                            y: OverflowAxis::Scroll,
                            ..Overflow::DEFAULT
                        },
                        ..default()
                    },
                ))
                .with_children(|scroll| {
                    scroll.spawn((
                        Text::new(readme_plain_text()),
                        f(15.0),
                        TextColor(Color::srgb(0.82, 0.82, 0.88)),
                        Node {
                            width: Val::Percent(100.0),
                            ..default()
                        },
                    ));
                });
        });
}

/// README のマークダウン装飾（見出し・強調・コード・リンク）を除去した
/// プレーンテキストを返す。
pub(super) fn readme_plain_text() -> String {
    README_MARKDOWN
        .lines()
        .map(|line| {
            let mut s = line.trim();
            while let Some(rest) = s.strip_prefix('#') {
                s = rest.trim_start();
            }
            let linked = strip_md_links(s);
            let cleaned = linked
                .replace("**", "")
                .replace('`', "")
                .replace('*', "")
                .replace('|', " ");
            cleaned
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn strip_md_links(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(open) = rest.find('[') {
        result.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        if let Some(close) = after.find("](") {
            let text = &after[..close];
            let url_start = close + 2;
            if let Some(paren) = after[url_start..].find(')') {
                let url = &after[url_start..url_start + paren];
                result.push_str(text);
                result.push_str(" (");
                result.push_str(url);
                result.push(')');
                rest = &after[url_start + paren + 1..];
                continue;
            }
        }
        result.push('[');
        rest = after;
    }
    result.push_str(rest);
    result
}

