use crate::gameplay::run_stats::{self, RunStats};
use crate::gameplay::time_attack::{self, RunTimer};
use crate::menu::leaderboard::{self, LeaderboardPanel};
use crate::menu::result;
use crate::menu::video;
use crate::{AppState, UiFont};
use bevy::prelude::*;

pub struct GameClearPlugin;

impl Plugin for GameClearPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::GameClear), setup_game_clear_screen)
            .add_systems(
                Update,
                (
                    handle_game_clear_input,
                    handle_game_clear_buttons,
                    video::update_result_video,
                    result::update_result_reveal,
                    leaderboard::handle_buttons,
                    crate::menu::name_entry::update_name_entry,
                    leaderboard::request_online_on_open,
                    leaderboard::online::poll_online_leaderboard,
                    leaderboard::refresh_leaderboard_lists,
                )
                    .chain()
                    .run_if(in_state(AppState::GameClear)),
            )
            .add_systems(OnExit(AppState::GameClear), cleanup_game_clear_screen);
    }
}

#[derive(Component)]
struct GameClearScreenRoot;

#[derive(Component)]
struct GameClearText;

/// リトライ：Loadingステート経由でアリーナを再構築する（GameOverと同じ流れ）。
#[derive(Component)]
struct GameClearRetryButton;

/// タイトル画面へ戻る。
#[derive(Component)]
struct GameClearTitleButton;

/// クリア時に全画面で1回再生するムービー（30fps, 約2秒）。
const END_VIDEO_BYTES: &[u8] =
    include_bytes!("../../assets/movie/END_clear_motion.mp4");
const END_VIDEO_TEMP_NAME: &str = "kaken_end_clear.mp4";

const ACCENT: Color = Color::srgb(0.35, 0.72, 0.95);
const PANEL_BG: Color = Color::srgba(0.04, 0.05, 0.09, 0.82);
const RETRY_BG: Color = Color::srgb(0.2, 0.75, 0.4);
const RETRY_BG_HOVER: Color = Color::srgb(0.3, 0.85, 0.5);
const RETRY_BG_PRESSED: Color = Color::srgb(0.15, 0.55, 0.3);
const TITLE_BG: Color = Color::srgb(0.2, 0.4, 0.75);
const TITLE_BG_HOVER: Color = Color::srgb(0.3, 0.5, 0.85);
const TITLE_BG_PRESSED: Color = Color::srgb(0.15, 0.3, 0.55);

fn setup_game_clear_screen(
    mut commands: Commands,
    ui_font: Res<UiFont>,
    run_timer: Res<RunTimer>,
    stats: Res<RunStats>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.spawn((GameClearScreenRoot, Camera2d::default()));

    // クリアムービーを全画面で再生する。
    // ffmpeg が無い環境では None になり、従来の暗転UIのみになる。
    let end_video = video::spawn_result_video(
        &mut commands,
        &mut images,
        END_VIDEO_BYTES,
        END_VIDEO_TEMP_NAME,
    );

    // クリアタイムを確定し、ベストタイムを更新する。
    // InGameを抜けると tick が止まるため elapsed_secs が確定値。
    let clear_time = run_timer.elapsed_secs;
    let previous_best = time_attack::load_best_clear_time();
    let is_new_best = previous_best.is_none_or(|best| clear_time < best);
    if is_new_best {
        time_attack::save_best_clear_time(clear_time);
    }
    let best_time = Some(clear_time.min(previous_best.unwrap_or(clear_time)));
    let score = run_stats::calculate_run_score(&stats, clear_time);
    let rank = run_stats::rank_for_score(score);
    // 称号評価：新規獲得分をリザルトに表示する。
    let new_titles =
        crate::menu::achievements::unlock_for_run(&stats, score, rank, clear_time);
    let player_name = crate::menu::name_entry::load_player_name();
    let leaderboard_entries =
        leaderboard::record_clear(score, &player_name, clear_time);

    commands
        .spawn((
            GameClearScreenRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                display: Display::Flex,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|parent| {
            parent.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    position_type: PositionType::Absolute,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.55)),
            ));

            // クリアムービー：暗転オーバーレイの上・パネルの下に全画面表示。
            if let Some(image) = end_video {
                parent.spawn((
                    ImageNode::new(image).with_mode(NodeImageMode::Stretch),
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        position_type: PositionType::Absolute,
                        ..default()
                    },
                ));
            }

            parent
                .spawn((
                    Node {
                        width: Val::Px(420.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(20.0),
                        padding: UiRect::all(Val::Px(36.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(Color::srgba(0.35, 0.72, 0.95, 0.35)),
                    BackgroundColor(PANEL_BG),
                    // 動画終了まで隠し、`update_result_reveal` が公開する。
                    result::ResultPanel,
                    Visibility::Hidden,
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(8.0),
                            ..default()
                        },
                        children![(
                            Text::new("GAME CLEAR"),
                            TextFont {
                                font: FontSource::Handle(ui_font.0.clone()),
                                font_size: FontSize::Px(32.0),
                                ..default()
                            },
                            TextColor(ACCENT),
                        )],
                    ));

                    // クリアタイム / ベストタイム表示。
                    panel.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(4.0),
                            ..default()
                        },
                        children![
                            (
                                Text::new(format!(
                                    "TIME {}",
                                    time_attack::format_time(clear_time)
                                )),
                                TextFont {
                                    font: FontSource::Handle(ui_font.0.clone()),
                                    font_size: FontSize::Px(28.0),
                                    ..default()
                                },
                                TextColor(Color::WHITE),
                                GameClearText,
                            ),
                            (
                                Text::new({
                                    // NEW BEST 時は NEW!、それ以外は前回ベストとの差分
                                    // （+は遅れ、-は速い＝新記録なので実際は出ない）。
                                    let suffix = if is_new_best {
                                        "  NEW!".to_string()
                                    } else {
                                        match previous_best {
                                            Some(best) => format!(
                                                "  ({:+.1}s)",
                                                clear_time - best
                                            ),
                                            None => String::new(),
                                        }
                                    };
                                    format!(
                                        "BEST {}{}",
                                        best_time
                                            .map(|t| time_attack::format_time(t))
                                            .unwrap_or_else(|| "--:--.--".to_string()),
                                        suffix
                                    )
                                }),
                                TextFont {
                                    font: FontSource::Handle(ui_font.0.clone()),
                                    font_size: FontSize::Px(16.0),
                                    ..default()
                                },
                                TextColor(if is_new_best {
                                    Color::srgb(1.0, 0.85, 0.3)
                                } else {
                                    Color::srgb(0.75, 0.75, 0.8)
                                }),
                            ),
                        ],
                    ));

                    result::spawn_run_stats(panel, &ui_font, &stats);
                    result::spawn_run_score(panel, &ui_font, score, rank);
                    // 新規獲得した称号を強調表示。
                    for title in &new_titles {
                        panel.spawn((
                            Text::new(format!("TITLE UNLOCKED: {title}")),
                            TextFont {
                                font: FontSource::Handle(ui_font.0.clone()),
                                font_size: FontSize::Px(15.0),
                                ..default()
                            },
                            TextColor(Color::srgb(1.0, 0.85, 0.3)),
                        ));
                    }
                    // 名前入力：変更すると記録済みエントリの名前も更新される。
                    crate::menu::name_entry::spawn_name_entry(
                        panel,
                        &ui_font,
                        &player_name,
                        Some((score, clear_time)),
                    );
                    leaderboard::spawn_open_button(panel, &ui_font);

                    // リトライ / タイトルボタン（GameOverと同じ構成）。
                    panel.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(12.0),
                            ..default()
                        },
                        children![
                            (
                                GameClearRetryButton,
                                Button,
                                Node {
                                    width: Val::Px(200.0),
                                    height: Val::Px(50.0),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(RETRY_BG),
                                children![(
                                    Text::new("Retry"),
                                    TextFont {
                                        font: FontSource::Handle(ui_font.0.clone()),
                                        font_size: FontSize::Px(24.0),
                                        ..default()
                                    },
                                    TextColor(Color::WHITE),
                                )]
                            ),
                            (
                                GameClearTitleButton,
                                Button,
                                Node {
                                    width: Val::Px(200.0),
                                    height: Val::Px(50.0),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(TITLE_BG),
                                children![(
                                    Text::new("Title"),
                                    TextFont {
                                        font: FontSource::Handle(ui_font.0.clone()),
                                        font_size: FontSize::Px(24.0),
                                        ..default()
                                    },
                                    TextColor(Color::WHITE),
                                )]
                            ),
                        ],
                    ));

                    panel.spawn((
                        Node {
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        children![(
                            Text::new("Press ESC to return to title"),
                            TextFont {
                                font: FontSource::Handle(ui_font.0.clone()),
                                font_size: FontSize::Px(14.0),
                                ..default()
                            },
                            TextColor(Color::srgb(0.8, 0.8, 0.8)),
                        )],
                    ));
                });

            // 動画終了後にゆっくりフェードインする黒帯（パネルより前面）。
            parent.spawn((
                result::ResultFadeOverlay,
                result::ResultFadePhase::default(),
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    position_type: PositionType::Absolute,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.0)),
                Visibility::Hidden,
            ));
            leaderboard::spawn_panel(parent, &ui_font, &leaderboard_entries, false);
        });
}

fn handle_game_clear_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut leaderboard_panels: Query<&mut Visibility, With<LeaderboardPanel>>,
) {
    if keyboard.just_pressed(KeyCode::Escape) {
        if leaderboard_panels
            .iter_mut()
            .any(|visibility| *visibility != Visibility::Hidden)
        {
            leaderboard::close(&mut leaderboard_panels);
            return;
        }
        next_state.set(AppState::StartMenu);
    }
}

/// リトライ / タイトルボタン（GameOverと同じ遷移）。
fn handle_game_clear_buttons(
    mut next_state: ResMut<NextState<AppState>>,
    mut buttons: Query<
        (
            &Interaction,
            &mut BackgroundColor,
            Option<&GameClearRetryButton>,
            Option<&GameClearTitleButton>,
        ),
        (
            Changed<Interaction>,
            Or<(With<GameClearRetryButton>, With<GameClearTitleButton>)>,
            With<Button>,
        ),
    >,
) {
    for (interaction, mut color, retry, title) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                if retry.is_some() {
                    *color = BackgroundColor(RETRY_BG_PRESSED);
                    next_state.set(AppState::Loading);
                } else if title.is_some() {
                    *color = BackgroundColor(TITLE_BG_PRESSED);
                    next_state.set(AppState::StartMenu);
                }
            }
            Interaction::Hovered => {
                if retry.is_some() {
                    *color = BackgroundColor(RETRY_BG_HOVER);
                } else if title.is_some() {
                    *color = BackgroundColor(TITLE_BG_HOVER);
                }
            }
            Interaction::None => {
                if retry.is_some() {
                    *color = BackgroundColor(RETRY_BG);
                } else if title.is_some() {
                    *color = BackgroundColor(TITLE_BG);
                }
            }
        }
    }
}

fn cleanup_game_clear_screen(
    mut commands: Commands,
    roots: Query<Entity, With<GameClearScreenRoot>>,
) {
    // 動画ストリーム（ffmpeg子プロセス）を確実に止める。
    commands.remove_resource::<video::ResultVideo>();
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
