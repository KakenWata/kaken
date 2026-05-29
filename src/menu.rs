use bevy::app::AppExit;
use bevy::prelude::*;

use crate::AppState;

pub struct StartMenuPlugin;

impl Plugin for StartMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::StartMenu), setup_start_menu)
            .add_systems(
                Update,
                (menu_buttons, settings_back_button, animate_bg_video)
                    .run_if(in_state(AppState::StartMenu)),
            )
            .add_systems(OnExit(AppState::StartMenu), cleanup_start_menu);
    }
}

// 連番アニメーションを制御するためのコンポーネント
#[derive(Component)]
struct BgVideoPlayer {
    timer: Timer,
    frames: Vec<Handle<Image>>,
    current_frame: usize,
}

// StartMenu の UI を識別するための Marker コンポーネント群
#[derive(Component)]
struct StartMenuRoot;

#[derive(Component)]
struct MainMenuPanel;

#[derive(Component)]
struct StartButton;

#[derive(Component)]
struct SettingsButton;

#[derive(Component)]
struct CloseButton;

#[derive(Component)]
struct SettingsPanel;

#[derive(Component)]
struct SettingsBackButton;

// ⚠️ フォルダ内に出力された実際の最大フレーム数を指定してください（例: 60枚なら 60）
const TOTAL_VIDEO_FRAMES: usize = 60;

// StartMenu（連番画像背景 + UI生成）を行う
fn setup_start_menu(mut commands: Commands, asset_server: Res<AssetServer>) {
    // 3D関連（Camera3d, Light, GlobalAmbientLight）はすべて削除し、UI用の2Dカメラを配置
    commands.spawn((StartMenuRoot, Camera2d::default()));

    // 1. 連番画像を配列（Vec）にまとめてロード
    let mut video_frames = Vec::new();
    for i in 1..=TOTAL_VIDEO_FRAMES {
        let path = format!("videos/frames/frame_{:04}.png", i);
        video_frames.push(asset_server.load(path));
    }

    // 画面全体を覆うベースコンテナ
    commands
        .spawn((
            StartMenuRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                ..default()
            },
        ))
        .with_children(|parent| {
            // 2. 【最背面】連番画像を表示する背景ノード
            if !video_frames.is_empty() {
                parent.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        position_type: PositionType::Absolute,
                        ..default()
                    },
                    ImageNode::new(video_frames[0].clone()), // 最初のフレーム
                    BgVideoPlayer {
                        timer: Timer::from_seconds(1.0 / 30.0, TimerMode::Repeating), // 30 FPS でループ
                        frames: video_frames,
                        current_frame: 0,
                    },
                ));
            }

            // 3. 【前面】メインメニューパネル
            parent
                .spawn((
                    MainMenuPanel,
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        padding: UiRect::all(Val::Px(24.0)),
                        ..default()
                    },
                ))
                .with_children(|root| {
                    root.spawn((
                        Node {
                            width: Val::Px(420.0),
                            height: Val::Px(320.0),
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(16.0),
                            border: UiRect::all(Val::Px(2.0)),
                            ..default()
                        },
                        BorderColor::all(Color::srgb(0.4, 0.4, 0.5)),
                        BackgroundColor(Color::srgba(0.08, 0.08, 0.12, 0.88)),
                        children![
                            (
                                Text::new("Physics Test"),
                                TextFont {
                                    font_size: 42.0,
                                    ..default()
                                },
                                TextColor(Color::WHITE),
                            ),
                            menu_button::<StartButton>("Start"),
                            menu_button::<SettingsButton>("Settings"),
                            menu_button::<CloseButton>("Close"),
                        ],
                    ));
                });

            // 4. 【前面】設定パネル（初期状態は非表示）
            parent
                .spawn((
                    SettingsPanel,
                    Visibility::Hidden,
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Px(420.0),
                        height: Val::Px(240.0),
                        left: Val::Percent(50.0),
                        top: Val::Percent(50.0),
                        margin: UiRect::all(Val::Px(-210.0)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceEvenly,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    BorderColor::all(Color::srgb(0.45, 0.45, 0.6)),
                    BackgroundColor(Color::srgba(0.06, 0.06, 0.1, 0.95)),
                ))
                .with_child((
                    Text::new("Settings (WIP)"),
                    TextFont {
                        font_size: 32.0,
                        ..default()
                    },
                    TextColor(Color::WHITE),
                ))
                .with_child((
                    Text::new("Add settings items here"),
                    TextFont {
                        font_size: 20.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.8, 0.8, 0.9)),
                ))
                .with_child(menu_button::<SettingsBackButton>("Home"));
        });
}

// 毎フレーム、タイマーの進捗に応じて ImageNode のテクスチャを切り替える
fn animate_bg_video(time: Res<Time>, mut query: Query<(&mut BgVideoPlayer, &mut ImageNode)>) {
    for (mut player, mut image_node) in &mut query {
        player.timer.tick(time.delta());
        if player.timer.just_finished() && !player.frames.is_empty() {
            player.current_frame = (player.current_frame + 1) % player.frames.len();
            image_node.image = player.frames[player.current_frame].clone();
        }
    }
}

// 汎用メニュー用ボタン生成
fn menu_button<T: DefaultMarker>(label: &str) -> impl Bundle {
    (
        T::default_marker(),
        Button,
        Node {
            width: Val::Px(220.0),
            height: Val::Px(52.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
        children![(
            Text::new(label),
            TextFont {
                font_size: 26.0,
                ..default()
            },
            TextColor(Color::WHITE),
        )],
    )
}

// StartMenu の主要ボタン操作
fn menu_buttons(
    mut next_state: ResMut<NextState<AppState>>,
    mut app_exit: MessageWriter<AppExit>,
    mut visibility_queries: ParamSet<(
        Query<&mut Visibility, With<SettingsPanel>>,
        Query<&mut Visibility, With<MainMenuPanel>>,
    )>,
    mut buttons: Query<
        (
            &Interaction,
            &mut BackgroundColor,
            Option<&StartButton>,
            Option<&SettingsButton>,
            Option<&CloseButton>,
        ),
        (With<Button>, Changed<Interaction>),
    >,
) {
    for (interaction, mut color, start, settings, close) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
                if start.is_some() {
                    next_state.set(AppState::InGame);
                } else if settings.is_some() {
                    if let Ok(mut visibility) = visibility_queries.p0().single_mut() {
                        *visibility = Visibility::Inherited;
                    }
                    if let Ok(mut visibility) = visibility_queries.p1().single_mut() {
                        *visibility = Visibility::Hidden;
                    }
                } else if close.is_some() {
                    app_exit.write(AppExit::Success);
                }
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
        }
    }
}

// Settings パネルの戻るボタン
fn settings_back_button(
    mut visibility_queries: ParamSet<(
        Query<&mut Visibility, With<SettingsPanel>>,
        Query<&mut Visibility, With<MainMenuPanel>>,
    )>,
    mut back_button: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<SettingsBackButton>, With<Button>),
    >,
) {
    for (interaction, mut color) in &mut back_button {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
                if let Ok(mut visibility) = visibility_queries.p0().single_mut() {
                    *visibility = Visibility::Hidden;
                }
                if let Ok(mut visibility) = visibility_queries.p1().single_mut() {
                    *visibility = Visibility::Inherited;
                }
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
        }
    }
}

// 表示物のクリーンアップ（StartMenuRootマーカーがついたものを一括デスポーン）
fn cleanup_start_menu(mut commands: Commands, roots: Query<Entity, With<StartMenuRoot>>) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

trait DefaultMarker: Component {
    fn default_marker() -> Self;
}

impl DefaultMarker for StartButton {
    fn default_marker() -> Self {
        Self
    }
}
impl DefaultMarker for SettingsButton {
    fn default_marker() -> Self {
        Self
    }
}
impl DefaultMarker for CloseButton {
    fn default_marker() -> Self {
        Self
    }
}
impl DefaultMarker for SettingsBackButton {
    fn default_marker() -> Self {
        Self
    }
}
