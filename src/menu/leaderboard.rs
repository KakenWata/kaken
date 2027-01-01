use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::UiFont;

pub mod online;

const LEADERBOARD_FILE_NAME: &str = "leaderboard.ron";
const LEADERBOARD_LIMIT: usize = 10;
const PANEL_WIDTH: f32 = 820.0;
const PANEL_HEIGHT: f32 = 640.0;
const PODIUM_HEIGHT: f32 = 116.0;
const ROW_HEIGHT: f32 = 32.0;
const TAB_ANIMATION_SECONDS: f32 = 0.18;
const PANEL_ANIMATION_SECONDS: f32 = 0.2;

const OVERLAY_COLOR: Color = Color::srgba(8.0 / 255.0, 13.0 / 255.0, 22.0 / 255.0, 0.86);
const PANEL_COLOR: Color = Color::srgba(16.0 / 255.0, 24.0 / 255.0, 38.0 / 255.0, 0.94);
const HAIRLINE_COLOR: Color = Color::srgba(148.0 / 255.0, 179.0 / 255.0, 214.0 / 255.0, 0.16);
const TEXT_PRIMARY: Color = Color::srgb(241.0 / 255.0, 245.0 / 255.0, 249.0 / 255.0);
const TEXT_SECONDARY: Color = Color::srgb(148.0 / 255.0, 163.0 / 255.0, 184.0 / 255.0);
const ICE_CYAN: Color = Color::srgb(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0);
const PODIUM_COLORS: [Color; 3] = [
    Color::srgb(212.0 / 255.0, 175.0 / 255.0, 55.0 / 255.0),
    Color::srgb(203.0 / 255.0, 213.0 / 255.0, 225.0 / 255.0),
    Color::srgb(180.0 / 255.0, 123.0 / 255.0, 86.0 / 255.0),
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LeaderboardEntry {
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
        online::submit_score(&name, score, clear_time_secs);
    }
    leaderboard
}

pub fn rename_recorded_entry(score: u32, clear_time_secs: f32, player_name: &str) {
    let mut leaderboard = load();
    let name = crate::menu::name_entry::sanitize_player_name(player_name);
    if name.is_empty() {
        return;
    }
    let mut changed = false;
    for entry in &mut leaderboard.entries {
        if entry.score == score && entry.clear_time_secs == clear_time_secs && entry.name != name {
            entry.name = name.clone();
            changed = true;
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

#[derive(Component)]
pub struct LeaderboardEntryList;

#[derive(Component)]
pub struct OnlineLeaderboardList;

#[derive(Component)]
pub(super) struct LeaderboardCard;

#[derive(Component)]
pub(super) struct LeaderboardCardMotion {
    elapsed: f32,
}

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum LeaderboardTab {
    #[default]
    Local,
    Global,
}

#[derive(Resource, Default)]
pub struct LeaderboardActiveTab(LeaderboardTab);

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct LeaderboardTabSyncSet;

#[derive(Component)]
pub(super) struct LeaderboardTabButton(LeaderboardTab);

#[derive(Component)]
pub(super) struct LeaderboardTabPane(LeaderboardTab);

#[derive(Component)]
pub(super) struct LeaderboardRetryButton;

#[derive(Component)]
pub(super) struct LeaderboardRow {
    is_self: bool,
}

#[derive(Component)]
pub(super) struct TabIndicator {
    position: f32,
    target: f32,
    elapsed: f32,
}

fn text_style(ui_font: &UiFont, size: f32, color: Color) -> (TextFont, TextColor) {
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

fn format_clear_time(secs: f32) -> String {
    let total = secs.max(0.0);
    let minutes = (total / 60.0) as u32;
    let seconds = total - minutes as f32 * 60.0;
    format!("{minutes:02}:{seconds:05.2}")
}

fn rank_label(index: usize) -> String {
    format!("{:02}", index + 1)
}

fn is_self_entry(entry_name: &str, player_name: &str) -> bool {
    !player_name.is_empty() && entry_name == player_name
}

fn spawn_hairline(parent: &mut ChildSpawnerCommands<'_>) {
    parent.spawn((
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(1.0),
            align_self: AlignSelf::Center,
            ..default()
        },
        BackgroundColor(HAIRLINE_COLOR),
    ));
}

fn spawn_tab_button(
    parent: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    tab: LeaderboardTab,
    label: &str,
) {
    parent
        .spawn((
            Button,
            LeaderboardTabButton(tab),
            Node {
                width: Val::Percent(50.0),
                height: Val::Px(36.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::NONE),
        ))
        .with_child((Text::new(label), text_style(ui_font, 13.0, TEXT_SECONDARY)));
}

fn spawn_header(parent: &mut ChildSpawnerCommands<'_>, ui_font: &UiFont) {
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            min_height: Val::Px(48.0),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: Val::Px(16.0),
            ..default()
        })
        .with_children(|header| {
            header
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.0),
                    ..default()
                })
                .with_children(|title| {
                    title.spawn((
                        Text::new("RANKING"),
                        text_style(ui_font, 26.0, TEXT_PRIMARY),
                    ));
                    title.spawn((
                        Text::new("TIME ATTACK // COLOSSEUM RECORDS"),
                        text_style(ui_font, 10.0, TEXT_SECONDARY),
                    ));
                });

            header
                .spawn((
                    Node {
                        width: Val::Px(192.0),
                        height: Val::Px(36.0),
                        flex_direction: FlexDirection::Row,
                        position_type: PositionType::Relative,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(
                        148.0 / 255.0,
                        163.0 / 255.0,
                        184.0 / 255.0,
                        0.08,
                    )),
                ))
                .with_children(|tabs| {
                    spawn_tab_button(tabs, ui_font, LeaderboardTab::Local, "LOCAL");
                    spawn_tab_button(tabs, ui_font, LeaderboardTab::Global, "GLOBAL");
                    tabs.spawn((
                        TabIndicator {
                            position: 0.0,
                            target: 0.0,
                            elapsed: TAB_ANIMATION_SECONDS,
                        },
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Percent(0.0),
                            bottom: Val::Px(0.0),
                            width: Val::Percent(50.0),
                            height: Val::Px(2.0),
                            ..default()
                        },
                        BackgroundColor(ICE_CYAN),
                    ));
                });
        });
}

struct RankEntry<'a> {
    name: &'a str,
    clear_time_secs: f32,
}

fn spawn_you_badge(parent: &mut ChildSpawnerCommands<'_>, ui_font: &UiFont, width: f32) {
    parent
        .spawn((
            Node {
                width: Val::Px(width),
                height: Val::Px(18.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(ICE_CYAN),
            BackgroundColor(Color::NONE),
        ))
        .with_child((Text::new("YOU"), text_style(ui_font, 9.0, ICE_CYAN)));
}

fn spawn_podium(
    list: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    entries: &[RankEntry<'_>],
    player_name: &str,
) {
    list.spawn(Node {
        width: Val::Percent(100.0),
        height: Val::Px(PODIUM_HEIGHT),
        flex_direction: FlexDirection::Row,
        column_gap: Val::Px(8.0),
        ..default()
    })
    .with_children(|podium| {
        for index in 0..3 {
            let rank_color = PODIUM_COLORS[index];
            let entry = entries.get(index);
            let is_self = entry.is_some_and(|entry| is_self_entry(entry.name, player_name));
            podium
                .spawn((
                    Node {
                        flex_grow: 1.0,
                        min_width: Val::Px(0.0),
                        height: Val::Px(PODIUM_HEIGHT),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(8.0),
                        padding: UiRect::all(Val::Px(8.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(
                        148.0 / 255.0,
                        163.0 / 255.0,
                        184.0 / 255.0,
                        0.035,
                    )),
                ))
                .with_children(|card| {
                    card.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            top: Val::Px(0.0),
                            width: Val::Percent(100.0),
                            height: Val::Px(2.0),
                            ..default()
                        },
                        BackgroundColor(rank_color),
                    ));
                    card.spawn((
                        Text::new(rank_label(index)),
                        text_style(ui_font, 22.0, rank_color),
                    ));
                    let name = entry.map(|entry| display_name(entry.name)).unwrap_or("—");
                    let name: String = name.chars().take(12).collect();
                    card.spawn((
                        Text::new(name),
                        text_style(ui_font, 12.0, if is_self { ICE_CYAN } else { TEXT_PRIMARY }),
                        Node {
                            max_width: Val::Percent(100.0),
                            ..default()
                        },
                    ));
                    if let Some(entry) = entry {
                        card.spawn((
                            Text::new(format_clear_time(entry.clear_time_secs)),
                            text_style(ui_font, 16.0, TEXT_PRIMARY),
                        ));
                    } else {
                        card.spawn((
                            Text::new("--:--.--"),
                            text_style(ui_font, 16.0, TEXT_SECONDARY),
                        ));
                    }
                    if is_self {
                        spawn_you_badge(card, ui_font, 36.0);
                    }
                });
        }
    });
}

fn spawn_column_header(list: &mut ChildSpawnerCommands<'_>, ui_font: &UiFont) {
    list.spawn(Node {
        width: Val::Percent(100.0),
        height: Val::Px(24.0),
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        padding: UiRect::horizontal(Val::Px(8.0)),
        column_gap: Val::Px(8.0),
        ..default()
    })
    .with_children(|row| {
        for (label, width, align_end) in [
            ("RANK", 48.0, false),
            ("PLAYER", 0.0, false),
            ("BADGE", 64.0, true),
            ("CLEAR TIME", 108.0, true),
        ] {
            row.spawn((
                Text::new(label),
                text_style(ui_font, 10.0, TEXT_SECONDARY),
                Node {
                    width: if width == 0.0 {
                        Val::Auto
                    } else {
                        Val::Px(width)
                    },
                    flex_grow: if width == 0.0 { 1.0 } else { 0.0 },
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

fn spawn_entry_row(
    list: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    index: usize,
    name: &str,
    clear_time_secs: f32,
    is_self: bool,
) {
    let name = display_name(name);
    let name: String = if name.chars().count() > 18 {
        let mut shortened: String = name.chars().take(17).collect();
        shortened.push('…');
        shortened
    } else {
        name.to_string()
    };
    list.spawn((
        Button,
        LeaderboardRow { is_self },
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(ROW_HEIGHT),
            min_height: Val::Px(ROW_HEIGHT),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(Val::Px(8.0)),
            column_gap: Val::Px(8.0),
            border: UiRect::bottom(Val::Px(1.0)),
            ..default()
        },
        BorderColor::all(HAIRLINE_COLOR),
        BackgroundColor(if is_self {
            Color::srgba(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0, 0.08)
        } else {
            Color::NONE
        }),
    ))
    .with_children(|row| {
        if is_self {
            row.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    width: Val::Px(2.0),
                    ..default()
                },
                BackgroundColor(ICE_CYAN),
            ));
        }
        row.spawn((
            Text::new(rank_label(index)),
            text_style(ui_font, 13.0, TEXT_SECONDARY),
            Node {
                width: Val::Px(48.0),
                ..default()
            },
        ));
        row.spawn((
            Text::new(name),
            text_style(
                ui_font,
                13.0,
                if is_self {
                    TEXT_PRIMARY
                } else {
                    TEXT_SECONDARY
                },
            ),
            Node {
                flex_grow: 1.0,
                min_width: Val::Px(0.0),
                ..default()
            },
        ));
        row.spawn(Node {
            width: Val::Px(64.0),
            justify_content: JustifyContent::FlexEnd,
            ..default()
        })
        .with_children(|badge| {
            if is_self {
                spawn_you_badge(badge, ui_font, 36.0);
            }
        });
        row.spawn((
            Text::new(format_clear_time(clear_time_secs)),
            text_style(ui_font, 13.0, TEXT_PRIMARY),
            Node {
                width: Val::Px(108.0),
                justify_content: JustifyContent::FlexEnd,
                ..default()
            },
        ));
    });
}

fn spawn_local_entry_rows(
    list: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    leaderboard: &Leaderboard,
    player_name: &str,
) {
    let rank_entries: Vec<RankEntry<'_>> = leaderboard
        .entries
        .iter()
        .map(|entry| RankEntry {
            name: &entry.name,
            clear_time_secs: entry.clear_time_secs,
        })
        .collect();
    spawn_podium(list, ui_font, &rank_entries, player_name);
    spawn_column_header(list, ui_font);
    list.spawn(Node {
        width: Val::Percent(100.0),
        flex_grow: 1.0,
        min_height: Val::Px(0.0),
        flex_direction: FlexDirection::Column,
        overflow: Overflow {
            y: OverflowAxis::Clip,
            ..Overflow::DEFAULT
        },
        ..default()
    })
    .with_children(|rows| {
        if leaderboard.entries.is_empty() {
            rows.spawn((
                Text::new("NO CLEAR RECORDS YET"),
                text_style(ui_font, 13.0, TEXT_SECONDARY),
                Node {
                    width: Val::Percent(100.0),
                    flex_grow: 1.0,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ));
        } else {
            for (index, entry) in leaderboard.entries.iter().enumerate().skip(3) {
                spawn_entry_row(
                    rows,
                    ui_font,
                    index,
                    &entry.name,
                    entry.clear_time_secs,
                    is_self_entry(&entry.name, player_name),
                );
            }
        }
    });
}

fn spawn_online_status(list: &mut ChildSpawnerCommands<'_>, ui_font: &UiFont, status: &str) {
    list.spawn(Node {
        width: Val::Percent(100.0),
        flex_grow: 1.0,
        min_height: Val::Px(0.0),
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        row_gap: Val::Px(12.0),
        ..default()
    })
    .with_children(|area| {
        let label = if status.starts_with("Offline") {
            "OFFLINE"
        } else if status == "Loading..." {
            "CONNECTING"
        } else {
            "NO GLOBAL RECORDS YET"
        };
        area.spawn((Text::new(label), text_style(ui_font, 18.0, TEXT_SECONDARY)));
        if status.starts_with("Offline") && online::online_leaderboard_enabled() {
            area.spawn((
                Button,
                LeaderboardRetryButton,
                Node {
                    min_width: Val::Px(104.0),
                    height: Val::Px(36.0),
                    padding: UiRect::horizontal(Val::Px(16.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(
                    56.0 / 255.0,
                    189.0 / 255.0,
                    248.0 / 255.0,
                    0.12,
                )),
            ))
            .with_child((Text::new("RETRY"), text_style(ui_font, 12.0, ICE_CYAN)));
        } else if status.starts_with("Offline") {
            area.spawn((
                Text::new("LOCAL RECORDS ARE AVAILABLE IN LOCAL"),
                text_style(ui_font, 11.0, TEXT_SECONDARY),
            ));
        }
    });
}

fn leaderboard_tab_pane_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        min_height: Val::Px(0.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(8.0),
        ..default()
    }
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
    spawn_podium(list, ui_font, &rank_entries, player_name);
    spawn_column_header(list, ui_font);
    list.spawn(Node {
        width: Val::Percent(100.0),
        flex_grow: 1.0,
        min_height: Val::Px(0.0),
        flex_direction: FlexDirection::Column,
        overflow: Overflow {
            y: OverflowAxis::Clip,
            ..Overflow::DEFAULT
        },
        ..default()
    })
    .with_children(|rows| {
        for (index, entry) in entries.iter().enumerate().skip(3) {
            spawn_entry_row(
                rows,
                ui_font,
                index,
                &entry.name,
                entry.clear_time_secs,
                is_self_entry(&entry.name, player_name),
            );
        }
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
            BackgroundColor(OVERLAY_COLOR),
            Visibility::Hidden,
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    LeaderboardCard,
                    LeaderboardCardMotion { elapsed: 0.0 },
                    Node {
                        width: Val::Percent(88.0),
                        height: Val::Percent(88.0),
                        max_width: Val::Px(PANEL_WIDTH),
                        max_height: Val::Px(PANEL_HEIGHT),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Stretch,
                        row_gap: Val::Px(12.0),
                        padding: UiRect::all(Val::Px(24.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(PANEL_COLOR.with_alpha(0.0)),
                ))
                .with_children(|card| {
                    spawn_header(card, ui_font);
                    spawn_hairline(card);

                    card.spawn(Node {
                        position_type: PositionType::Relative,
                        width: Val::Percent(100.0),
                        flex_grow: 1.0,
                        min_height: Val::Px(0.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Stretch,
                        overflow: Overflow {
                            y: OverflowAxis::Clip,
                            ..Overflow::DEFAULT
                        },
                        ..default()
                    })
                    .with_children(|content| {
                        content
                            .spawn((
                                LeaderboardTabPane(LeaderboardTab::Local),
                                leaderboard_tab_pane_node(),
                                Visibility::Inherited,
                            ))
                            .with_children(|pane| {
                                pane.spawn((
                                    LeaderboardEntryList,
                                    Node {
                                        width: Val::Percent(100.0),
                                        flex_grow: 1.0,
                                        min_height: Val::Px(0.0),
                                        flex_direction: FlexDirection::Column,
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
                            });

                        content
                            .spawn((
                                LeaderboardTabPane(LeaderboardTab::Global),
                                leaderboard_tab_pane_node(),
                                Visibility::Hidden,
                            ))
                            .with_children(|pane| {
                                pane.spawn((
                                    OnlineLeaderboardList,
                                    Node {
                                        width: Val::Percent(100.0),
                                        flex_grow: 1.0,
                                        min_height: Val::Px(0.0),
                                        flex_direction: FlexDirection::Column,
                                        ..default()
                                    },
                                ))
                                .with_children(|list| {
                                    spawn_online_status(
                                        list,
                                        ui_font,
                                        &online::initial_status_text(),
                                    );
                                });
                            });
                    });

                    spawn_hairline(card);
                    card.spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::FlexEnd,
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: Val::Px(16.0),
                        ..default()
                    })
                    .with_children(|footer| {
                        if include_name_entry {
                            footer
                                .spawn(Node {
                                    flex_grow: 1.0,
                                    min_width: Val::Px(0.0),
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(4.0),
                                    ..default()
                                })
                                .with_children(|name| {
                                    name.spawn((
                                        Text::new("PLAYER NAME"),
                                        text_style(ui_font, 10.0, TEXT_SECONDARY),
                                    ));
                                    crate::menu::name_entry::spawn_ranking_name_entry(
                                        name,
                                        ui_font,
                                        &crate::menu::name_entry::load_player_name(),
                                    );
                                    name.spawn((
                                        Text::new("TYPE TO EDIT · BACKSPACE DELETE · AUTO-SAVED"),
                                        text_style(ui_font, 9.0, TEXT_SECONDARY),
                                    ));
                                });
                        }

                        footer
                            .spawn((
                                LeaderboardCloseButton,
                                Button,
                                Node {
                                    width: Val::Px(120.0),
                                    height: Val::Px(40.0),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(
                                    56.0 / 255.0,
                                    189.0 / 255.0,
                                    248.0 / 255.0,
                                    0.16,
                                )),
                            ))
                            .with_child((Text::new("BACK"), text_style(ui_font, 13.0, ICE_CYAN)));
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
        .with_child((
            Text::new("Leaderboard"),
            TextFont {
                font: FontSource::Handle(ui_font.0.clone()),
                font_size: FontSize::Px(20.0),
                ..default()
            },
            TextColor(Color::WHITE),
        ));
}

pub(super) fn request_online_on_open(
    panels: Query<&Visibility, (With<LeaderboardPanel>, Changed<Visibility>)>,
    channel: Res<online::OnlineLeaderboardChannel>,
    mut refresh: ResMut<LeaderboardRefresh>,
    mut active_tab: ResMut<LeaderboardActiveTab>,
    mut cards: Query<
        (&mut LeaderboardCardMotion, &mut Node, &mut BackgroundColor),
        With<LeaderboardCard>,
    >,
) {
    for visibility in &panels {
        if *visibility != Visibility::Hidden {
            refresh.dirty = true;
            active_tab.0 = LeaderboardTab::Local;
            online::request_top(&channel);
            for (mut motion, mut node, mut background) in &mut cards {
                motion.elapsed = 0.0;
                node.margin = UiRect::top(Val::Px(12.0));
                *background = BackgroundColor(PANEL_COLOR.with_alpha(0.0));
            }
        }
    }
}

#[derive(Resource, Default)]
pub struct LeaderboardRefresh {
    dirty: bool,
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
                    spawn_online_status(list, &ui_font, &status);
                });
            }
        }
    }
}

pub(super) fn handle_buttons(
    mut buttons: Query<
        (
            &Interaction,
            Option<&LeaderboardOpenButton>,
            Option<&LeaderboardCloseButton>,
            Option<&LeaderboardTabButton>,
            Option<&LeaderboardRetryButton>,
        ),
        (Changed<Interaction>, With<Button>),
    >,
    mut panels: Query<&mut Visibility, With<LeaderboardPanel>>,
    mut cards: Query<
        (&mut LeaderboardCardMotion, &mut Node, &mut BackgroundColor),
        With<LeaderboardCard>,
    >,
    mut active_tab: ResMut<LeaderboardActiveTab>,
    channel: Res<online::OnlineLeaderboardChannel>,
) {
    for (interaction, open, close, tab, retry) in &mut buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if open.is_some() {
            active_tab.0 = LeaderboardTab::Local;
            for mut panel in &mut panels {
                *panel = Visibility::Inherited;
            }
            for (mut motion, mut node, mut background) in &mut cards {
                motion.elapsed = 0.0;
                node.margin = UiRect::top(Val::Px(12.0));
                *background = BackgroundColor(PANEL_COLOR.with_alpha(0.0));
            }
        } else if close.is_some() {
            for mut panel in &mut panels {
                *panel = Visibility::Hidden;
            }
        } else if let Some(tab) = tab {
            active_tab.0 = tab.0;
            if tab.0 == LeaderboardTab::Global {
                online::request_top(&channel);
            }
        } else if retry.is_some() {
            online::request_top(&channel);
        }
    }
}

pub(super) fn sync_tab_view(
    active_tab: Res<LeaderboardActiveTab>,
    time: Res<Time>,
    mut panes: Query<(&LeaderboardTabPane, &mut Visibility)>,
    mut buttons: Query<
        (
            &LeaderboardTabButton,
            &Interaction,
            &mut BackgroundColor,
            &Children,
        ),
        With<Button>,
    >,
    mut labels: Query<&mut TextColor>,
    mut indicators: Query<(&mut Node, &mut TabIndicator)>,
) {
    for (pane, mut visibility) in &mut panes {
        *visibility = if pane.0 == active_tab.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for (button, interaction, mut background, children) in &mut buttons {
        let selected = button.0 == active_tab.0;
        *background = BackgroundColor(match (*interaction, selected) {
            (Interaction::Hovered, _) => {
                Color::srgba(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0, 0.14)
            }
            (_, true) => Color::srgba(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0, 0.08),
            _ => Color::NONE,
        });
        for child in children {
            if let Ok(mut color) = labels.get_mut(*child) {
                *color = TextColor(if selected { ICE_CYAN } else { TEXT_SECONDARY });
            }
        }
    }
    for (mut node, mut indicator) in &mut indicators {
        let target = if active_tab.0 == LeaderboardTab::Local {
            0.0
        } else {
            0.5
        };
        if indicator.target != target {
            indicator.target = target;
            indicator.elapsed = 0.0;
        }
        indicator.elapsed = (indicator.elapsed + time.delta_secs()).min(TAB_ANIMATION_SECONDS);
        let progress = (indicator.elapsed / TAB_ANIMATION_SECONDS).clamp(0.0, 1.0);
        let eased = progress * progress * (3.0 - 2.0 * progress);
        indicator.position += (indicator.target - indicator.position) * eased;
        if progress >= 1.0 {
            indicator.position = indicator.target;
        }
        node.left = Val::Percent(indicator.position * 100.0);
    }
}

pub(super) fn animate_panel(
    time: Res<Time>,
    mut cards: Query<
        (&mut LeaderboardCardMotion, &mut Node, &mut BackgroundColor),
        With<LeaderboardCard>,
    >,
) {
    for (mut motion, mut node, mut background) in &mut cards {
        motion.elapsed = (motion.elapsed + time.delta_secs()).min(PANEL_ANIMATION_SECONDS);
        let progress = (motion.elapsed / PANEL_ANIMATION_SECONDS).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - progress).powi(3);
        node.margin = UiRect::top(Val::Px(12.0 * (1.0 - eased)));
        *background = BackgroundColor(PANEL_COLOR.with_alpha(0.94 * eased));
    }
}

pub(super) fn update_row_hover(
    mut rows: Query<(&Interaction, &LeaderboardRow, &mut BackgroundColor), Changed<Interaction>>,
) {
    for (interaction, row, mut background) in &mut rows {
        *background = BackgroundColor(match interaction {
            Interaction::Hovered => {
                if row.is_self {
                    Color::srgba(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0, 0.14)
                } else {
                    Color::srgba(241.0 / 255.0, 245.0 / 255.0, 249.0 / 255.0, 0.04)
                }
            }
            Interaction::Pressed if row.is_self => {
                Color::srgba(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0, 0.18)
            }
            _ if row.is_self => Color::srgba(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0, 0.08),
            _ => Color::NONE,
        });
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
        assert_eq!(
            &leaderboard.entries[..3],
            &[entry(105, 40.0), entry(105, 45.0), entry(105, 50.0)]
        );
        assert!(
            leaderboard
                .entries
                .windows(2)
                .all(|pair| pair[0].clear_time_secs <= pair[1].clear_time_secs)
        );
    }

    #[test]
    fn faster_time_outranks_higher_score() {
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

    #[test]
    fn clear_time_and_rank_columns_have_fixed_width_labels() {
        assert_eq!(format_clear_time(58.42), "00:58.42");
        assert_eq!(format_clear_time(125.5), "02:05.50");
        assert_eq!(rank_label(0), "01");
        assert_eq!(rank_label(9), "10");
    }

    #[test]
    fn opening_the_panel_resets_the_selected_tab_to_local() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<LeaderboardActiveTab>()
            .init_resource::<online::OnlineLeaderboardChannel>()
            .add_systems(Update, handle_buttons.before(LeaderboardTabSyncSet))
            .add_systems(Update, sync_tab_view.in_set(LeaderboardTabSyncSet));
        app.world_mut().spawn((
            Button,
            LeaderboardTabButton(LeaderboardTab::Global),
            Interaction::Pressed,
        ));
        app.update();
        assert_eq!(
            app.world().resource::<LeaderboardActiveTab>().0,
            LeaderboardTab::Global
        );

        app.world_mut()
            .spawn((LeaderboardPanel, Visibility::Hidden));
        app.world_mut()
            .spawn((Button, LeaderboardOpenButton, Interaction::Pressed));
        app.update();

        assert_eq!(
            app.world().resource::<LeaderboardActiveTab>().0,
            LeaderboardTab::Local
        );
    }
}
