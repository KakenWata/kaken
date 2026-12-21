use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::UiFont;
use crate::gameplay::{run_stats, time_attack};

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

/// オンライン（Firebase）TOP10の行を並べるコンテナ。
#[derive(Component)]
pub struct OnlineLeaderboardList;

const PANEL_BG: Color = Color::srgba(0.025, 0.035, 0.06, 0.97);
const ENTRY_COLOR: Color = Color::srgb(0.82, 0.85, 0.91);
const ONLINE_COLOR: Color = Color::srgb(0.55, 0.75, 0.95);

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
                .spawn(Node {
                    width: Val::Px(560.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(12.0),
                    padding: UiRect::all(Val::Px(28.0)),
                    ..default()
                })
                .with_children(|content| {
                    content.spawn((
                        Text::new("LOCAL TOP 10"),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(22.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.85, 0.76, 0.46)),
                    ));

                    // ローカル行のコンテナ（refresh で中身を作り直す）。
                    content
                        .spawn((
                            LeaderboardEntryList,
                            Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(2.0),
                                ..default()
                            },
                        ))
                        .with_children(|list| {
                            spawn_local_entry_rows(list, ui_font, leaderboard);
                        });

                    content.spawn((
                        Text::new("GLOBAL TOP 10"),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(22.0),
                            ..default()
                        },
                        TextColor(ONLINE_COLOR),
                        Node {
                            margin: UiRect::top(Val::Px(10.0)),
                            ..default()
                        },
                    ));
                    content
                        .spawn((
                            OnlineLeaderboardList,
                            Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(2.0),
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
                                height: Val::Px(46.0),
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
                                    font_size: FontSize::Px(20.0),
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
    if leaderboard.entries.is_empty() {
        let (font, color) = entry_text_style(ui_font, 16.0, ENTRY_COLOR);
        list.spawn((Text::new("No clear records yet"), font, color));
        return;
    }
    for (index, entry) in leaderboard.entries.iter().enumerate() {
        let rank = run_stats::rank_for_score(entry.score);
        let (font, color) = entry_text_style(ui_font, 17.0, ENTRY_COLOR);
        list.spawn((
            Text::new(format!(
                "{:02} {} {:<12} {:>5}  {}",
                index + 1,
                rank.as_str(),
                display_name(&entry.name),
                entry.score,
                time_attack::format_time(entry.clear_time_secs)
            )),
            font,
            color,
        ));
    }
}

fn spawn_online_status_row(
    list: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    text: &str,
) {
    let (font, color) = entry_text_style(ui_font, 16.0, ONLINE_COLOR);
    list.spawn((Text::new(text.to_string()), font, color));
}

fn spawn_online_entry_rows(
    list: &mut ChildSpawnerCommands<'_>,
    ui_font: &UiFont,
    entries: &[online::OnlineEntry],
) {
    for (index, entry) in entries.iter().enumerate() {
        let rank = run_stats::rank_for_score(entry.score);
        let (font, color) = entry_text_style(ui_font, 17.0, ONLINE_COLOR);
        list.spawn((
            Text::new(format!(
                "{:02} {} {:<12} {:>5}  {}",
                index + 1,
                rank.as_str(),
                display_name(&entry.name),
                entry.score,
                time_attack::format_time(entry.clear_time_secs)
            )),
            font,
            color,
        ));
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
