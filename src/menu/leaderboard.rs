use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::UiFont;
use crate::gameplay::time_attack;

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
        self.entries.sort_by(|left, right| {
            right
                .score
                .cmp(&left.score)
                .then_with(|| left.clear_time_secs.total_cmp(&right.clear_time_secs))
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
const PANEL_BORDER: Color = Color::srgba(0.85, 0.65, 0.25, 0.8);
const ENTRY_COLOR: Color = Color::srgb(0.82, 0.85, 0.91);
const ONLINE_COLOR: Color = Color::srgb(0.55, 0.75, 0.95);
const HEADER_COLOR: Color = Color::srgb(0.55, 0.6, 0.72);
const TITLE_COLOR: Color = Color::srgb(0.95, 0.8, 0.35);
const DIVIDER_COLOR: Color = Color::srgba(0.85, 0.65, 0.25, 0.35);
/// TOP3 の順位色（金・銀・銅）。4位以降は通常色。
const RANK_COLORS: [Color; 3] = [
    Color::srgb(1.0, 0.84, 0.3),
    Color::srgb(0.85, 0.87, 0.92),
    Color::srgb(0.85, 0.55, 0.3),
];

/// スコアを 3桁区切りで表示する（例: 12,345）。
fn format_score(score: u32) -> String {
    let digits = score.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// 順位テキスト。TOP3 は数字ではなく記号で格を表す
/// （コロッセオの表彰台イメージ）。
fn rank_label(index: usize) -> &'static str {
    match index {
        0 => "1ST",
        1 => "2ND",
        2 => "3RD",
        _ => "",
    }
}

/// ランキング1行分のコンテナ幅。
const ENTRY_ROW_WIDTH: f32 = 480.0;
const ENTRY_NAME_WIDTH: f32 = 190.0;
const ENTRY_SCORE_WIDTH: f32 = 110.0;
const ENTRY_TIME_WIDTH: f32 = 90.0;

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

/// 列見出し行（RANK / NAME / SCORE / TIME）。
fn spawn_column_header(list: &mut ChildSpawnerCommands<'_>, ui_font: &UiFont) {
    list.spawn(Node {
        width: Val::Px(ENTRY_ROW_WIDTH),
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        padding: UiRect::horizontal(Val::Px(8.0)),
        ..default()
    })
    .with_children(|row| {
        for (width, text, align_end) in [
            (40.0, "RANK", false),
            (ENTRY_NAME_WIDTH, "NAME", false),
            (ENTRY_SCORE_WIDTH, "SCORE", true),
            (ENTRY_TIME_WIDTH, "TIME", true),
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
                    width: Val::Px(width),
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

/// エントリ1行。TOP3 はメダル色のバッジ＋強調行、4位以降は
/// 細い区切り線つきのコンパクト行で「表彰台→順位表」の階層を作る。
fn spawn_entry_row(
    list: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    index: usize,
    name: &str,
    score: u32,
    clear_time_secs: f32,
    base_color: Color,
) {
    let is_top3 = index < 3;
    let rank_color = RANK_COLORS.get(index).copied().unwrap_or(HEADER_COLOR);
    let row_bg = if is_top3 {
        BackgroundColor(rank_color.with_alpha(0.10))
    } else {
        BackgroundColor(Color::NONE)
    };
    // 4位以降は行間を細いラインで区切る（表彰台の下の一覧らしく）。
    let row_border = if is_top3 {
        BorderColor::all(Color::NONE)
    } else {
        BorderColor {
            bottom: Color::srgba(0.7, 0.78, 0.9, 0.12),
            ..BorderColor::all(Color::NONE)
        }
    };
    let rank_text = if is_top3 {
        rank_label(index).to_string()
    } else {
        format!("{:02}", index + 1)
    };
    // TOP3 は一段大きく見せて順位の格差を視覚化する。
    let name_size = if is_top3 { 17.0 } else { 14.0 };
    let score_size = if is_top3 { 17.0 } else { 14.0 };

    list.spawn((
        Node {
            width: Val::Px(ENTRY_ROW_WIDTH),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            padding: UiRect::axes(Val::Px(10.0), Val::Px(if is_top3 { 6.0 } else { 4.0 })),
            border: UiRect::bottom(Val::Px(1.0)),
            ..default()
        },
        row_bg,
        row_border,
    ))
    .with_children(|row| {
        // RANK：TOP3 は金・銀・銅のメダルバッジ、以降は番号テキスト。
        row.spawn(Node {
            width: Val::Px(40.0),
            height: Val::Px(26.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|rank_cell| {
            if is_top3 {
                rank_cell
                    .spawn((
                        Node {
                            width: Val::Px(38.0),
                            height: Val::Px(24.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border_radius: BorderRadius::all(Val::Px(12.0)),
                            ..default()
                        },
                        BackgroundColor(rank_color),
                    ))
                    .with_child((
                        Text::new(rank_text),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.06, 0.07, 0.1)),
                    ));
            } else {
                let (font, color) = entry_text_style(ui_font, 13.0, HEADER_COLOR);
                rank_cell.spawn((Text::new(rank_text), font, color));
            }
        });
        // NAME（長い名前は末尾を省略）
        let name = display_name(name);
        let name = if name.chars().count() > 14 {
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
                font_size: FontSize::Px(name_size),
                ..default()
            },
            TextColor(if is_top3 { Color::WHITE } else { base_color }),
            Node {
                width: Val::Px(ENTRY_NAME_WIDTH),
                ..default()
            },
        ));
        // SCORE（3桁区切り・アクセント色）
        row.spawn((
            Text::new(format_score(score)),
            TextFont {
                font: FontSource::Handle(ui_font.0.clone()),
                font_size: FontSize::Px(score_size),
                ..default()
            },
            TextColor(if is_top3 { rank_color } else { base_color }),
            Node {
                width: Val::Px(ENTRY_SCORE_WIDTH),
                justify_content: JustifyContent::FlexEnd,
                ..default()
            },
        ));
        // TIME
        row.spawn((
            Text::new(time_attack::format_time(clear_time_secs)),
            TextFont {
                font: FontSource::Handle(ui_font.0.clone()),
                font_size: FontSize::Px(if is_top3 { 15.0 } else { 13.0 }),
                ..default()
            },
            TextColor(HEADER_COLOR),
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
                        width: Val::Px(600.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(10.0),
                        padding: UiRect::all(Val::Px(26.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(14.0)),
                        ..default()
                    },
                    BorderColor::all(PANEL_BORDER),
                    // 他メニューのパネルと差別化するため、
                    // 濃紺のガラス調カード＋金の縁取りにする。
                    BackgroundColor(Color::srgba(0.03, 0.045, 0.08, 0.94)),
                ))
                .with_children(|content| {
                    content.spawn((
                        Text::new("RANKING"),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(28.0),
                            ..default()
                        },
                        TextColor(TITLE_COLOR),
                    ));
                    content.spawn((
                        Text::new("COLISEUM RECORDS"),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(11.0),
                            ..default()
                        },
                        TextColor(HEADER_COLOR),
                    ));
                    // タイトル下の金のアクセントバー。
                    content.spawn((
                        Node {
                            width: Val::Px(240.0),
                            height: Val::Px(2.0),
                            margin: UiRect::vertical(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.85, 0.65, 0.25, 0.85)),
                    ));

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
                            spawn_local_entry_rows(list, ui_font, leaderboard);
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

fn spawn_local_entry_rows(
    list: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    leaderboard: &Leaderboard,
) {
    spawn_column_header(list, ui_font);
    if leaderboard.entries.is_empty() {
        let (font, color) = entry_text_style(ui_font, 16.0, ENTRY_COLOR);
        list.spawn((Text::new("No clear records yet"), font, color));
        return;
    }
    for (index, entry) in leaderboard.entries.iter().enumerate() {
        spawn_entry_row(
            list,
            ui_font,
            index,
            display_name(&entry.name),
            entry.score,
            entry.clear_time_secs,
            ENTRY_COLOR,
        );
    }
}

fn spawn_online_status_row(list: &mut ChildSpawnerCommands<'_>, ui_font: &UiFont, text: &str) {
    let (font, color) = entry_text_style(ui_font, 16.0, ONLINE_COLOR);
    list.spawn((Text::new(text.to_string()), font, color));
}

fn spawn_online_entry_rows(
    list: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    entries: &[online::OnlineEntry],
) {
    spawn_column_header(list, ui_font);
    for (index, entry) in entries.iter().enumerate() {
        spawn_entry_row(
            list,
            ui_font,
            index,
            display_name(&entry.name),
            entry.score,
            entry.clear_time_secs,
            ONLINE_COLOR,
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
    for (entity, children) in &local_lists {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
        commands.entity(entity).with_children(|list| {
            spawn_local_entry_rows(list, &ui_font, &leaderboard);
        });
    }

    match &online_state.entries {
        Some(Ok(entries)) if !entries.is_empty() => {
            for (entity, children) in &online_lists {
                for child in children.iter() {
                    commands.entity(child).despawn();
                }
                commands.entity(entity).with_children(|list| {
                    spawn_online_entry_rows(list, &ui_font, entries);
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
    fn leaderboard_orders_by_score_then_clear_time_and_keeps_ten() {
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
        assert_eq!(
            &leaderboard.entries[..3],
            &[entry(105, 40.0), entry(105, 45.0), entry(105, 50.0)]
        );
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
