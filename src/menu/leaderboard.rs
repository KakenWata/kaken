use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::UiFont;

pub mod online;

const LEADERBOARD_FILE_NAME: &str = "leaderboard.ron";
const LEADERBOARD_LIMIT: usize = 10;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LeaderboardEntry {
    /// 記録時のプレイヤー名。旧フォーマット（name無し）とは
    /// `#[serde(default)]` で後方互換に読む。
    #[serde(default)]
    pub name: String,
    pub score: u32,
    pub clear_time_secs: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Leaderboard {
    pub entries: Vec<LeaderboardEntry>,
}

impl Leaderboard {
    fn normalize(&mut self) {
        self.entries
            .retain(|entry| entry.clear_time_secs.is_finite() && entry.clear_time_secs >= 0.0);
        // タイムアタック: クリアタイム昇順が主キー。
        // 同タイム時は既存のスコア降順タイブレークを維持する。
        self.entries.sort_by(|left, right| {
            left.clear_time_secs
                .total_cmp(&right.clear_time_secs)
                .then_with(|| right.score.cmp(&left.score))
        });
        self.entries.truncate(LEADERBOARD_LIMIT);
    }
}

pub fn load() -> Leaderboard {
    load_from(Path::new(LEADERBOARD_FILE_NAME))
}

fn load_from(path: &Path) -> Leaderboard {
    let mut leaderboard = std::fs::read_to_string(path)
        .ok()
        .and_then(|contents| ron::from_str::<Leaderboard>(&contents).ok())
        .unwrap_or_default();
    leaderboard.normalize();
    leaderboard
}

fn save_to(path: &Path, leaderboard: &Leaderboard) {
    match ron::ser::to_string_pretty(leaderboard, ron::ser::PrettyConfig::default()) {
        Ok(contents) => {
            if let Err(error) = std::fs::write(path, contents) {
                warn!("[Leaderboard] Failed to save local leaderboard: {error}");
            }
        }
        Err(error) => warn!("[Leaderboard] Failed to serialize local leaderboard: {error}"),
    }
}

/// Record a completed run and persist the updated top ten.
pub fn record_clear(score: u32, player_name: &str, clear_time_secs: f32) -> Leaderboard {
    let name = crate::menu::name_entry::sanitize_player_name(player_name);
    let mut leaderboard = load();
    if clear_time_secs.is_finite() && clear_time_secs >= 0.0 {
        leaderboard.entries.push(LeaderboardEntry {
            name: name.clone(),
            score,
            clear_time_secs,
        });
        leaderboard.normalize();
        save_to(Path::new(LEADERBOARD_FILE_NAME), &leaderboard);
        // オンラインランキングへも送信する（エンドポイント未設定なら無害）。
        online::submit_score(&name, score, clear_time_secs);
    }
    leaderboard
}

/// GameClear の名前入力で変更された時、記録済みエントリの名前を
/// 更新して保存し直す。同一スコア・タイムのエントリを探す。
pub fn rename_recorded_entry(score: u32, clear_time_secs: f32, player_name: &str) {
    let mut leaderboard = load();
    let name = crate::menu::name_entry::sanitize_player_name(player_name);
    if name.is_empty() {
        return;
    }
    let mut changed = false;
    for entry in &mut leaderboard.entries {
        if entry.score == score && entry.clear_time_secs == clear_time_secs {
            if entry.name != name {
                entry.name = name.clone();
                changed = true;
            }
        }
    }
    if changed {
        leaderboard.normalize();
        save_to(Path::new(LEADERBOARD_FILE_NAME), &leaderboard);
        online::submit_score(&name, score, clear_time_secs);
    }
}

#[derive(Component)]
pub struct LeaderboardPanel;

#[derive(Component)]
pub struct LeaderboardOpenButton;

#[derive(Component)]
pub struct LeaderboardCloseButton;

/// ローカルTOP10の行を並べるコンテナ。`refresh_leaderboard_lists` が
/// データ更新時に子を作り直す。
#[derive(Component)]
pub struct LeaderboardEntryList;

/// オンライン（Supabase）TOP10の行を並べるコンテナ。
#[derive(Component)]
pub struct OnlineLeaderboardList;

const PANEL_BG: Color = Color::srgba(0.02, 0.03, 0.06, 0.97);
/// 機械式時計の文字盤を思わせる銀白の縁取り（金色は使わない）。
const PANEL_BORDER: Color = Color::srgba(0.78, 0.83, 0.92, 0.55);
const CARD_BG: Color = Color::srgba(0.04, 0.06, 0.10, 0.94);
const ENTRY_COLOR: Color = Color::srgb(0.82, 0.85, 0.91);
const ONLINE_COLOR: Color = Color::srgb(0.62, 0.78, 0.95);
const HEADER_COLOR: Color = Color::srgb(0.52, 0.58, 0.70);
const TITLE_COLOR: Color = Color::srgb(0.92, 0.94, 0.99);
const SUBTITLE_COLOR: Color = Color::srgb(0.58, 0.63, 0.74);
const DIVIDER_COLOR: Color = Color::srgba(0.78, 0.83, 0.92, 0.30);
const ROW_DIVIDER_COLOR: Color = Color::srgba(0.78, 0.83, 0.92, 0.12);
/// TOP3 の順位アクセント色（金・銀・氷）。4位以降は通常色。
const RANK_COLORS: [Color; 3] = [
    Color::srgb(0.95, 0.78, 0.40),
    Color::srgb(0.85, 0.88, 0.94),
    Color::srgb(0.62, 0.85, 0.95),
];
/// 自分の記録行の強調色。
const SELF_COLOR: Color = Color::srgb(0.95, 0.90, 0.70);
const YOU_TAG_COLOR: Color = Color::srgb(0.10, 0.11, 0.14);

/// タイムアタックのクリアタイム表記 `MM:SS.cc`（分は2桁ゼロ埋め）。
/// 例: 58.42秒 → "00:58.42"。
fn format_clear_time(secs: f32) -> String {
    let total = secs.max(0.0);
    let minutes = (total / 60.0) as u32;
    let seconds = total - minutes as f32 * 60.0;
    format!("{minutes:02}:{seconds:05.2}")
}

/// 順位テキスト。TOP3 はローマ数字、4位以降はゼロ埋め数字。
fn rank_label(index: usize) -> String {
    match index {
        0 => "I".to_string(),
        1 => "II".to_string(),
        2 => "III".to_string(),
        _ => format!("{:02}", index + 1),
    }
}

/// ランキング一覧の行幅と列幅。
const ENTRY_ROW_WIDTH: f32 = 560.0;
const ENTRY_RANK_WIDTH: f32 = 56.0;
const ENTRY_TIME_WIDTH: f32 = 120.0;

/// セクション見出し（ローカル/グローバル共通）。
fn spawn_section_header(
    parent: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    title: &str,
    color: Color,
) {
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(10.0),
            margin: UiRect::top(Val::Px(8.0)),
            ..default()
        })
        .with_children(|header| {
            header.spawn((
                Text::new(title),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(color),
            ));
            // 見出し右側の細いライン。
            header
                .spawn(Node {
                    flex_grow: 1.0,
                    height: Val::Px(1.0),
                    ..default()
                })
                .with_child((
                    BackgroundColor(DIVIDER_COLOR),
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                ));
        });
}

/// 列見出し行（RANK / PLAYER / CLEAR TIME）。
/// タイムアタック専用: SCORE などの項目は表示しない。
fn spawn_column_header(list: &mut ChildSpawnerCommands<'_>, ui_font: &UiFont) {
    list.spawn(Node {
        width: Val::Px(ENTRY_ROW_WIDTH),
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        padding: UiRect::horizontal(Val::Px(10.0)),
        ..default()
    })
    .with_children(|row| {
        for (width, text, align_end) in [
            (ENTRY_RANK_WIDTH, "RANK", false),
            (0.0, "PLAYER", false),
            (ENTRY_TIME_WIDTH, "CLEAR TIME", true),
        ] {
            row.spawn((
                Text::new(text),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(HEADER_COLOR),
                Node {
                    width: if width > 0.0 {
                        Val::Px(width)
                    } else {
                        Val::Percent(100.0)
                    },
                    flex_grow: if width > 0.0 { 0.0 } else { 1.0 },
                    justify_content: if align_end {
                        JustifyContent::FlexEnd
                    } else {
                        JustifyContent::FlexStart
                    },
                    ..default()
                },
            ));
        }
    });
}

/// 表示用の1エントリ（ローカル/オンライン共通の最小情報）。
struct RankEntry<'a> {
    name: &'a str,
    clear_time_secs: f32,
}

/// TOP3 を「記録プレート」として横並びにする表彰台。
/// 順位そのものを主役にし、1位は一段高く・二重縁、2位は細い銀縁、
/// 3位は氷の装飾線で形状・装飾・サイズを差別化する。
fn spawn_podium(
    list: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    entries: &[RankEntry<'_>],
) {
    let top3: Vec<&RankEntry<'_>> = entries.iter().take(3).collect();
    if top3.is_empty() {
        return;
    }
    list.spawn(Node {
        width: Val::Px(ENTRY_ROW_WIDTH),
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::FlexEnd,
        column_gap: Val::Px(14.0),
        margin: UiRect::vertical(Val::Px(10.0)),
        ..default()
    })
    .with_children(|podium| {
        for (index, entry) in top3.iter().enumerate() {
            let rank_color = RANK_COLORS[index];
            // 1位は一段高い中央プレート、2・3位は一段低い側面プレート。
            let plate_height = if index == 0 { 168.0 } else { 138.0 };
            let plate_width = if index == 0 { 210.0 } else { 180.0 };
            // プレート上端の小さな「栓」装飾（機械式プレートの意匠）。
            let finial_color = rank_color.with_alpha(0.8);
            // 1位は二重縁の特別感、2位は銀の細縁、3位は氷色の細縁。
            let border_alpha = if index == 0 { 0.9 } else { 0.55 };
            podium
                .spawn((
                    Node {
                        width: Val::Px(plate_width),
                        height: Val::Px(plate_height),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::FlexEnd,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(4.0),
                        padding: UiRect::new(
                            Val::Px(12.0),
                            Val::Px(12.0),
                            Val::Px(16.0),
                            Val::Px(14.0),
                        ),
                        border: UiRect::all(Val::Px(if index == 0 { 2.0 } else { 1.0 })),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                    BorderColor::all(rank_color.with_alpha(border_alpha)),
                    BackgroundColor(if index == 0 {
                        Color::srgba(0.10, 0.09, 0.07, 0.95)
                    } else {
                        Color::srgba(0.05, 0.07, 0.11, 0.92)
                    }),
                ))
                .with_children(|plate| {
                    let rank_size = if index == 0 { 34.0 } else { 26.0 };
                    plate.spawn((
                        Text::new(rank_label(index)),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(rank_size),
                            ..default()
                        },
                        TextColor(rank_color),
                    ));
                    // プレイヤー名（12文字制限済みだが保険で短縮）。
                    let name = display_name(entry.name);
                    let name: String = name.chars().take(12).collect();
                    plate.spawn((
                        Text::new(name),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(15.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                        Node {
                            max_width: Val::Px(plate_width - 24.0),
                            ..default()
                        },
                    ));
                    // クリアタイムを最も大きく見せる。
                    plate.spawn((
                        Text::new(format_clear_time(entry.clear_time_secs)),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(20.0),
                            ..default()
                        },
                        TextColor(if index == 0 {
                            Color::WHITE
                        } else {
                            ENTRY_COLOR
                        }),
                    ));
                    // 下端の小さな区切り＋栓モチーフ。
                    plate
                        .spawn(Node {
                            width: Val::Px(46.0),
                            height: Val::Px(2.0),
                            margin: UiRect::top(Val::Px(6.0)),
                            ..default()
                        })
                        .with_children(|divider| {
                            divider.spawn((
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                BackgroundColor(finial_color.with_alpha(0.5)),
                            ));
                        });
                });
        }
    });
}

/// 4位以降の通常一覧行。RANK / PLAYER / CLEAR TIME の3列のみ。
/// `is_self` の行は薄い強調背景＋「YOU」タグで識別する。
fn spawn_entry_row(
    list: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    index: usize,
    name: &str,
    clear_time_secs: f32,
    base_color: Color,
    is_self: bool,
) {
    let row_bg = if is_self {
        BackgroundColor(SELF_COLOR.with_alpha(0.08))
    } else {
        BackgroundColor(Color::NONE)
    };
    let row_border = BorderColor {
        bottom: ROW_DIVIDER_COLOR,
        ..BorderColor::all(Color::NONE)
    };
    // 自分の行は左端に細いアクセントバーを出す。
    let accent_bar = if is_self {
        Some(SELF_COLOR)
    } else {
        None
    };
    let name_color = if is_self { SELF_COLOR } else { base_color };
    let time_color = if is_self { Color::WHITE } else { ENTRY_COLOR };

    list.spawn((
        Node {
            width: Val::Px(ENTRY_ROW_WIDTH),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
            border: UiRect::bottom(Val::Px(1.0)),
            ..default()
        },
        row_bg,
        row_border,
    ))
    .with_children(|row| {
        if let Some(accent) = accent_bar {
            row.spawn(Node {
                width: Val::Px(3.0),
                height: Val::Px(22.0),
                margin: UiRect::right(Val::Px(8.0)),
                ..default()
            })
            .with_child((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                BackgroundColor(accent),
            ));
        }
        // RANK：ゼロ埋め数字。
        row.spawn((
            Text::new(rank_label(index)),
            TextFont {
                font: FontSource::Handle(ui_font.0.clone()),
                font_size: FontSize::Px(14.0),
                ..default()
            },
            TextColor(HEADER_COLOR),
            Node {
                width: Val::Px(ENTRY_RANK_WIDTH),
                ..default()
            },
        ));
        // PLAYER（長い名前は末尾を省略）。
        let name = display_name(name);
        let name: String = if name.chars().count() > 14 {
            let mut shortened: String = name.chars().take(13).collect();
            shortened.push('…');
            shortened
        } else {
            name.to_string()
        };
        row.spawn((
            Text::new(name),
            TextFont {
                font: FontSource::Handle(ui_font.0.clone()),
                font_size: FontSize::Px(15.0),
                ..default()
            },
            TextColor(name_color),
            Node {
                flex_grow: 1.0,
                ..default()
            },
        ));
        // 自分の行には小さな YOU タグ。
        if is_self {
            row.spawn((
                Node {
                    width: Val::Px(34.0),
                    height: Val::Px(18.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    margin: UiRect::right(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(SELF_COLOR.with_alpha(0.85)),
            ))
            .with_child((
                Text::new("YOU"),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(10.0),
                    ..default()
                },
                TextColor(YOU_TAG_COLOR),
            ));
        }
        // CLEAR TIME：右揃え・等幅で桁を揃える。
        row.spawn((
            Text::new(format_clear_time(clear_time_secs)),
            TextFont {
                font: FontSource::Handle(ui_font.0.clone()),
                font_size: FontSize::Px(15.0),
                ..default()
            },
            TextColor(time_color),
            Node {
                width: Val::Px(ENTRY_TIME_WIDTH),
                justify_content: JustifyContent::FlexEnd,
                ..default()
            },
        ));
    });
}

pub fn spawn_panel(
    parent: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    leaderboard: &Leaderboard,
    include_name_entry: bool,
) {
    parent
        .spawn((
            LeaderboardPanel,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(PANEL_BG),
            Visibility::Hidden,
        ))
        .with_children(|panel| {
            panel
                .spawn((
                    Node {
                        width: Val::Px(720.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(8.0),
                        padding: UiRect::axes(Val::Px(28.0), Val::Px(22.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                    BorderColor::all(PANEL_BORDER),
                    // 機械式時計の文字盤を思わせる濃紺ガラス調カード＋銀の縁取り。
                    BackgroundColor(CARD_BG),
                ))
                .with_children(|content| {
                    content.spawn((
                        Text::new("RANKING"),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(30.0),
                            ..default()
                        },
                        TextColor(TITLE_COLOR),
                    ));
                    content.spawn((
                        Text::new("TIME ATTACK // COLISEUM RECORDS"),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(11.0),
                            ..default()
                        },
                        TextColor(SUBTITLE_COLOR),
                    ));
                    // タイトル下の機械的な装飾ライン：細線＋中央の小さな栓。
                    content
                        .spawn(Node {
                            width: Val::Px(320.0),
                            height: Val::Px(8.0),
                            margin: UiRect::vertical(Val::Px(4.0)),
                            ..default()
                        })
                        .with_children(|divider| {
                            divider.spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(0.0),
                                    top: Val::Percent(50.0),
                                    width: Val::Percent(100.0),
                                    height: Val::Px(1.0),
                                    margin: UiRect::top(Val::Px(-0.5)),
                                    ..default()
                                },
                                BackgroundColor(DIVIDER_COLOR),
                            ));
                            divider.spawn((
                                Node {
                                    width: Val::Px(7.0),
                                    height: Val::Px(7.0),
                                    border: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                BorderColor::all(DIVIDER_COLOR),
                                BackgroundColor(Color::NONE),
                            ));
                        });

                    spawn_section_header(content, ui_font, "LOCAL TOP 10", TITLE_COLOR);
                    // ローカル行のコンテナ（refresh で中身を作り直す）。
                    content
                        .spawn((
                            LeaderboardEntryList,
                            Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(1.0),
                                ..default()
                            },
                        ))
                        .with_children(|list| {
                            spawn_local_entry_rows(
                                list,
                                ui_font,
                                leaderboard,
                                &crate::menu::name_entry::load_player_name(),
                            );
                        });

                    spawn_section_header(content, ui_font, "GLOBAL TOP 10", ONLINE_COLOR);
                    content
                        .spawn((
                            OnlineLeaderboardList,
                            Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(1.0),
                                ..default()
                            },
                        ))
                        .with_children(|list| {
                            spawn_online_status_row(list, ui_font, &online::initial_status_text());
                        });

                    if include_name_entry {
                        crate::menu::name_entry::spawn_name_entry(
                            content,
                            ui_font,
                            &crate::menu::name_entry::load_player_name(),
                            None,
                        );
                    }

                    content
                        .spawn((
                            LeaderboardCloseButton,
                            Button,
                            Node {
                                width: Val::Px(180.0),
                                height: Val::Px(42.0),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                margin: UiRect::top(Val::Px(8.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.16, 0.3, 0.48)),
                        ))
                        .with_children(|button| {
                            button.spawn((
                                Text::new("Back"),
                                TextFont {
                                    font: FontSource::Handle(ui_font.0.clone()),
                                    font_size: FontSize::Px(18.0),
                                    ..default()
                                },
                                TextColor(Color::WHITE),
                            ));
                        });
                });
        });
}

pub fn spawn_open_button(parent: &mut ChildSpawnerCommands<'_>, ui_font: &UiFont) {
    parent
        .spawn((
            LeaderboardOpenButton,
            Button,
            Node {
                width: Val::Px(200.0),
                height: Val::Px(46.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.16, 0.3, 0.48)),
        ))
        .with_children(|button| {
            button.spawn((
                Text::new("Leaderboard"),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(20.0),
                    ..default()
                },
                TextColor(Color::WHITE),
            ));
        });
}

fn entry_text_style(ui_font: &UiFont, size: f32, color: Color) -> (TextFont, TextColor) {
    (
        TextFont {
            font: FontSource::Handle(ui_font.0.clone()),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    )
}

fn display_name(name: &str) -> &str {
    if name.is_empty() { "-" } else { name }
}

/// ローカルTOP10を「表彰台（TOP3）＋一覧（4-10位）」で描画する。
/// `player_name` が一致する行には YOU タグと強調を付ける。
fn spawn_local_entry_rows(
    list: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    leaderboard: &Leaderboard,
    player_name: &str,
) {
    if leaderboard.entries.is_empty() {
        let (font, color) = entry_text_style(ui_font, 16.0, ENTRY_COLOR);
        list.spawn((Text::new("No clear records yet"), font, color));
        return;
    }
    let rank_entries: Vec<RankEntry<'_>> = leaderboard
        .entries
        .iter()
        .map(|entry| RankEntry {
            name: &entry.name,
            clear_time_secs: entry.clear_time_secs,
        })
        .collect();
    spawn_podium(list, ui_font, &rank_entries);
    spawn_column_header(list, ui_font);
    for (index, entry) in leaderboard.entries.iter().enumerate().skip(3) {
        spawn_entry_row(
            list,
            ui_font,
            index,
            &entry.name,
            entry.clear_time_secs,
            ENTRY_COLOR,
            is_self_entry(&entry.name, player_name),
        );
    }
}

/// オンライン側の名前が自分の記録かどうか。
fn is_self_entry(entry_name: &str, player_name: &str) -> bool {
    !player_name.is_empty() && entry_name == player_name
}

fn spawn_online_status_row(list: &mut ChildSpawnerCommands<'_>, ui_font: &UiFont, text: &str) {
    let (font, color) = entry_text_style(ui_font, 16.0, ONLINE_COLOR);
    list.spawn((Text::new(text.to_string()), font, color));
}

fn spawn_online_entry_rows(
    list: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    entries: &[online::OnlineEntry],
    player_name: &str,
) {
    let rank_entries: Vec<RankEntry<'_>> = entries
        .iter()
        .map(|entry| RankEntry {
            name: &entry.name,
            clear_time_secs: entry.clear_time_secs,
        })
        .collect();
    spawn_podium(list, ui_font, &rank_entries);
    spawn_column_header(list, ui_font);
    for (index, entry) in entries.iter().enumerate().skip(3) {
        spawn_entry_row(
            list,
            ui_font,
            index,
            &entry.name,
            entry.clear_time_secs,
            ONLINE_COLOR,
            is_self_entry(&entry.name, player_name),
        );
    }
}

/// パネルが開かれた時にオンラインランキングの取得を要求し、
/// 一覧の再描画を予約する。
/// StartMenu / GameOver / GameClear の Update に登録する。
pub fn request_online_on_open(
    panels: Query<&Visibility, (With<LeaderboardPanel>, Changed<Visibility>)>,
    channel: Res<online::OnlineLeaderboardChannel>,
    mut refresh: ResMut<LeaderboardRefresh>,
) {
    for visibility in &panels {
        if *visibility != Visibility::Hidden {
            refresh.dirty = true;
            online::request_top(&channel);
        }
    }
}

/// パネル表示・オンライン取得完了のタイミングで一覧を再描画する。
/// StartMenu / GameOver / GameClear の Update に登録する。
#[derive(Resource, Default)]
pub struct LeaderboardRefresh {
    /// 再描画が必要か（パネルオープン or オンライン結果の更新）。
    dirty: bool,
    /// 最後に描画したオンライン側のバージョン。
    last_online_version: u64,
}

pub fn refresh_leaderboard_lists(
    mut commands: Commands,
    online_state: Res<online::OnlineLeaderboard>,
    ui_font: Res<UiFont>,
    mut refresh: ResMut<LeaderboardRefresh>,
    local_lists: Query<(Entity, &Children), With<LeaderboardEntryList>>,
    online_lists: Query<(Entity, &Children), With<OnlineLeaderboardList>>,
) {
    let online_changed = online_state.version != refresh.last_online_version;
    if !refresh.dirty && !online_changed {
        return;
    }
    refresh.dirty = false;
    refresh.last_online_version = online_state.version;

    // ローカル一覧はファイルから読み直す（record_clear/rename 反映）。
    let leaderboard = load();
    let player_name = crate::menu::name_entry::load_player_name();
    for (entity, children) in &local_lists {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
        commands.entity(entity).with_children(|list| {
            spawn_local_entry_rows(list, &ui_font, &leaderboard, &player_name);
        });
    }

    match &online_state.entries {
        Some(Ok(entries)) if !entries.is_empty() => {
            for (entity, children) in &online_lists {
                for child in children.iter() {
                    commands.entity(child).despawn();
                }
                commands.entity(entity).with_children(|list| {
                    spawn_online_entry_rows(list, &ui_font, entries, &player_name);
                });
            }
        }
        _ => {
            let status = online_state.status_text();
            for (entity, children) in &online_lists {
                for child in children.iter() {
                    commands.entity(child).despawn();
                }
                commands.entity(entity).with_children(|list| {
                    spawn_online_status_row(list, &ui_font, &status);
                });
            }
        }
    }
}

pub fn handle_buttons(
    mut buttons: Query<
        (
            &Interaction,
            Option<&LeaderboardOpenButton>,
            Option<&LeaderboardCloseButton>,
        ),
        (Changed<Interaction>, With<Button>),
    >,
    mut panels: Query<&mut Visibility, With<LeaderboardPanel>>,
) {
    for (interaction, open, close) in &mut buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let visibility = if open.is_some() {
            Visibility::Inherited
        } else if close.is_some() {
            Visibility::Hidden
        } else {
            continue;
        };
        for mut panel in &mut panels {
            *panel = visibility;
        }
    }
}

pub fn close(panels: &mut Query<&mut Visibility, With<LeaderboardPanel>>) {
    for mut panel in panels.iter_mut() {
        *panel = Visibility::Hidden;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(score: u32, clear_time_secs: f32) -> LeaderboardEntry {
        LeaderboardEntry {
            name: String::new(),
            score,
            clear_time_secs,
        }
    }

    #[test]
    fn leaderboard_orders_by_clear_time_then_score_and_keeps_ten() {
        let mut leaderboard = Leaderboard {
            entries: (0..12)
                .map(|index| entry(100 - index, 100.0 - index as f32))
                .collect(),
        };
        leaderboard
            .entries
            .extend([entry(105, 50.0), entry(105, 40.0), entry(105, 45.0)]);

        leaderboard.normalize();

        assert_eq!(leaderboard.entries.len(), LEADERBOARD_LIMIT);
        // クリアタイム昇順が主キー: 最速3件（同スコア105）はタイム順に並ぶ。
        assert_eq!(
            &leaderboard.entries[..3],
            &[entry(105, 40.0), entry(105, 45.0), entry(105, 50.0)]
        );
        // 4位以降もタイム昇順（89.0→99.0 のうち上位7件）。
        assert!(leaderboard.entries.windows(2).all(|pair| {
            pair[0].clear_time_secs <= pair[1].clear_time_secs
        }));
    }

    #[test]
    fn faster_time_outranks_higher_score() {
        // タイムアタック: スコアが高くてもタイムが遅ければ下位。
        let mut leaderboard = Leaderboard {
            entries: vec![entry(999, 90.0), entry(1, 30.0)],
        };
        leaderboard.normalize();
        assert_eq!(leaderboard.entries[0], entry(1, 30.0));
        assert_eq!(leaderboard.entries[1], entry(999, 90.0));
    }

    #[test]
    fn leaderboard_persists_and_loads_entries() {
        let path = std::env::current_dir()
            .unwrap()
            .join(format!("leaderboard-test-{}.ron", std::process::id()));
        let expected = Leaderboard {
            entries: vec![entry(12_345, 98.75), entry(11_000, 112.5)],
        };
        save_to(&path, &expected);

        let loaded = load_from(&path);

        let _ = std::fs::remove_file(path);
        assert_eq!(loaded, expected);
    }

    #[test]
    fn malformed_times_are_not_kept() {
        let mut leaderboard = Leaderboard {
            entries: vec![entry(100, f32::NAN), entry(90, -1.0), entry(80, 20.0)],
        };

        leaderboard.normalize();

        assert_eq!(leaderboard.entries, vec![entry(80, 20.0)]);
    }
}
