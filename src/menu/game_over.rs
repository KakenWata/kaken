use crate::gameplay::run_stats::RunStats;
use crate::gameplay::time_attack::{self, RunTimer};
use crate::menu::leaderboard::{self, LeaderboardPanel};
use crate::menu::result;
use crate::menu::video;
use crate::{AppState, UiFont};
use bevy::prelude::*;

pub struct GameOverPlugin;

impl Plugin for GameOverPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::GameOver), setup_game_over_screen)
            .add_systems(
                Update,
                (
                    handle_game_over_input,
                    handle_game_over_buttons,
                    video::update_result_video,
                    result::update_result_reveal,
                    leaderboard::handle_buttons,
                    leaderboard::sync_tab_view.in_set(leaderboard::LeaderboardTabSyncSet),
                    leaderboard::animate_panel,
                    leaderboard::update_row_hover,
                    crate::menu::name_entry::update_name_entry,
                    leaderboard::request_online_on_open,
                    leaderboard::online::poll_online_leaderboard,
                    leaderboard::refresh_leaderboard_lists,
                )
                    .chain()
                    .run_if(in_state(AppState::GameOver)),
            )
            .add_systems(OnExit(AppState::GameOver), cleanup_game_over_screen);
    }
}

#[derive(Component)]
struct GameOverScreenRoot;

#[derive(Component)]
struct GameOverText;

/// リトライ：Loadingステート経由でアリーナを再構築する（[B8]）。
#[derive(Component)]
struct GameOverRetryButton;

/// タイトル画面へ戻る。
#[derive(Component)]
struct GameOverTitleButton;

/// 死亡時に全画面で1回再生するムービー（30fps, 約2秒）。
const END_VIDEO_BYTES: &[u8] = include_bytes!("../../assets/movie/END_died_motion.mp4");
const END_VIDEO_TEMP_NAME: &str = "kaken_end_died.mp4";

const ACCENT: Color = Color::srgb(0.95, 0.35, 0.35);
const PANEL_BG: Color = Color::srgba(0.09, 0.04, 0.04, 0.82);
const RETRY_BG: Color = Color::srgb(0.2, 0.75, 0.4);
const RETRY_BG_HOVER: Color = Color::srgb(0.3, 0.85, 0.5);
const RETRY_BG_PRESSED: Color = Color::srgb(0.15, 0.55, 0.3);
const TITLE_BG: Color = Color::srgb(0.2, 0.4, 0.75);
const TITLE_BG_HOVER: Color = Color::srgb(0.3, 0.5, 0.85);
const TITLE_BG_PRESSED: Color = Color::srgb(0.15, 0.3, 0.55);

fn setup_game_over_screen(
    mut commands: Commands,
    ui_font: Res<UiFont>,
    run_timer: Res<RunTimer>,
    stats: Res<RunStats>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.spawn((GameOverScreenRoot, Camera2d::default()));

    // 死亡ムービーを全画面で再生する。
    // ffmpeg が無い環境では None になり、従来の暗転UIのみになる。
    let end_video = video::spawn_result_video(
        &mut commands,
        &mut images,
        END_VIDEO_BYTES,
        END_VIDEO_TEMP_NAME,
    );
    let leaderboard_entries = leaderboard::load();

    commands
        .spawn((
            GameOverScreenRoot,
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
                BackgroundColor(Color::srgba(0.08, 0.02, 0.02, 0.55)),
            ));

            // 死亡ムービー：暗転オーバーレイの上・パネルの下に全画面表示。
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
                        width: Val::Px(400.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(24.0),
                        padding: UiRect::all(Val::Px(36.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(Color::srgba(0.95, 0.35, 0.35, 0.35)),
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
                            Text::new("GAME OVER"),
                            TextFont {
                                font: FontSource::Handle(ui_font.0.clone()),
                                font_size: FontSize::Px(32.0),
                                ..default()
                            },
                            TextColor(ACCENT),
                        )],
                    ));

                    panel.spawn((
                        Node {
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        children![(
                            Text::new("You were defeated"),
                            TextFont {
                                font: FontSource::Handle(ui_font.0.clone()),
                                font_size: FontSize::Px(18.0),
                                ..default()
                            },
                            TextColor(Color::WHITE),
                            GameOverText,
                        )],
                    ));

                    panel.spawn((
                        Node {
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        children![(
                            Text::new(format!(
                                "TIME {}",
                                time_attack::format_time(run_timer.elapsed_secs)
                            )),
                            TextFont {
                                font: FontSource::Handle(ui_font.0.clone()),
                                font_size: FontSize::Px(18.0),
                                ..default()
                            },
                            TextColor(Color::WHITE),
                            GameOverText,
                        )],
                    ));

                    result::spawn_run_stats(panel, &ui_font, &stats);
                    // 名前入力（次回クリア時の記録名として保存される）。
                    crate::menu::name_entry::spawn_name_entry(
                        panel,
                        &ui_font,
                        &crate::menu::name_entry::load_player_name(),
                        None,
                    );
                    leaderboard::spawn_open_button(panel, &ui_font);

                    // リトライ / タイトルボタン（[B8]）。リトライは
                    // Loadingステートを経由し、`setup_game` がアリーナ
                    // （ドラゴン・コライダー・HUD）を最初から再構築する。
                    panel.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(12.0),
                            ..default()
                        },
                        children![
                            (
                                GameOverRetryButton,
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
                                GameOverTitleButton,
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

fn handle_game_over_input(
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

/// リトライ / タイトルボタン（[B8]）。
///
/// リトライは `AppState::Loading` を経由し、`setup_game` が再度実行されて
/// アリーナが新しく構築されてから `InGame` に入る。
fn handle_game_over_buttons(
    mut next_state: ResMut<NextState<AppState>>,
    mut buttons: Query<
        (
            &Interaction,
            &mut BackgroundColor,
            Option<&GameOverRetryButton>,
            Option<&GameOverTitleButton>,
        ),
        (
            Changed<Interaction>,
            Or<(With<GameOverRetryButton>, With<GameOverTitleButton>)>,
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

fn cleanup_game_over_screen(
    mut commands: Commands,
    roots: Query<Entity, With<GameOverScreenRoot>>,
) {
    // 動画ストリーム（ffmpeg子プロセス）を確実に止める。
    commands.remove_resource::<video::ResultVideo>();
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
