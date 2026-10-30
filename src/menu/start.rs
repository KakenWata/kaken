use super::settings::{
    SettingsBackButton, SettingsPanel, SettingsReturnMenu, cooldown_debug_toggle_button,
    create_settings_panel, fov_stepper_buttons, fps_toggle_button, fullscreen_toggle_button,
    ik_debug_toggle_button, keybind_buttons, keybind_capture, mouse_sensitivity_stepper_buttons,
    player_position_toggle_button, settings_reset_button, settings_save_button,
    settings_tab_buttons, sync_settings_ui_labels, terrain_colors_toggle_button,
    update_settings_content, volume_stepper_buttons,
};
use bevy::app::AppExit;
use bevy::prelude::*;

use crate::gameplay::sound::play_ui_menu_decide;
use crate::{AppState, UiFont};
pub struct StartMenuPlugin;

impl Plugin for StartMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::StartMenu), setup_start_menu)
            .add_systems(
                Update,
                (
                    menu_buttons,
                    settings_back_button,
                    settings_tab_buttons,
                    update_settings_content,
                    fps_toggle_button,
                    cooldown_debug_toggle_button,
                    player_position_toggle_button,
                    ik_debug_toggle_button,
                    terrain_colors_toggle_button,
                    fullscreen_toggle_button,
                    fov_stepper_buttons,
                    mouse_sensitivity_stepper_buttons,
                    volume_stepper_buttons,
                    keybind_buttons,
                    keybind_capture,
                    settings_reset_button,
                    settings_save_button,
                    sync_settings_ui_labels,
                    animate_bg_video,
                )
                    .run_if(in_state(AppState::StartMenu)),
            )
            .add_systems(OnExit(AppState::StartMenu), cleanup_start_menu);
    }
}

const TOTAL_VIDEO_FRAMES: usize = 60;

const ACCENT: Color = Color::srgb(0.35, 0.72, 0.95);
const PANEL_BG: Color = Color::srgba(0.04, 0.05, 0.09, 0.82);
const BTN_IDLE: Color = Color::srgba(0.12, 0.14, 0.2, 0.92);
const BTN_HOVER: Color = Color::srgba(0.18, 0.22, 0.32, 0.95);
const BTN_PRESS: Color = Color::srgba(0.1, 0.45, 0.65, 0.98);
const BTN_PRIMARY_IDLE: Color = Color::srgba(0.15, 0.35, 0.55, 0.95);
const BTN_PRIMARY_HOVER: Color = Color::srgba(0.2, 0.48, 0.72, 0.98);

#[derive(Component)]
struct BgVideoPlayer {
    timer: Timer,
    frames: Vec<Handle<Image>>,
    current_frame: usize,
}

#[derive(Component)]
struct StartMenuRoot;

#[derive(Component)]
struct MainMenuPanel;

#[derive(Component)]
struct SoloButton;

#[derive(Component)]
struct SettingsButton;

#[derive(Component)]
struct CloseButton;

fn setup_start_menu(mut commands: Commands, asset_server: Res<AssetServer>, ui_font: Res<UiFont>) {
    commands.spawn((StartMenuRoot, Camera2d::default()));

    let mut video_frames = Vec::new();
    for i in 1..=TOTAL_VIDEO_FRAMES {
        let path = format!("videos/frames/frame_{:04}.png", i);
        video_frames.push(asset_server.load::<Image>(path));
    }

    commands
        .spawn((
            StartMenuRoot,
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
            if !video_frames.is_empty() {
                parent.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        position_type: PositionType::Absolute,
                        ..default()
                    },
                    ImageNode::new(video_frames[0].clone()),
                    BgVideoPlayer {
                        timer: Timer::from_seconds(1.0 / 30.0, TimerMode::Repeating),
                        frames: video_frames,
                        current_frame: 0,
                    },
                ));
            }

            parent.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    position_type: PositionType::Absolute,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.55)),
            ));

            parent
                .spawn((
                    MainMenuPanel,
                    SettingsReturnMenu,
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        padding: UiRect::all(Val::Px(32.0)),
                        ..default()
                    },
                ))
                .with_children(|root| {
                    root.spawn((
                        Node {
                            width: Val::Px(480.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Stretch,
                            row_gap: Val::Px(28.0),
                            padding: UiRect::all(Val::Px(36.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BorderColor::all(Color::srgba(0.35, 0.72, 0.95, 0.35)),
                        BackgroundColor(PANEL_BG),
                    ))
                    .with_children(|panel| {
                        panel.spawn((
                            Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::FlexStart,
                                row_gap: Val::Px(6.0),
                                margin: UiRect::bottom(Val::Px(8.0)),
                                ..default()
                            },
                            children![(
                                Text::new("COLD COLOSSEUM"),
                                TextFont {
                                    font_size: FontSize::Px(38.0),
                                    ..default()
                                },
                                TextColor(ACCENT),
                            ),],
                        ));

                        panel.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(1.0),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.35, 0.72, 0.95, 0.25)),
                        ));

                        panel.spawn((
                            Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(10.0),
                                ..default()
                            },
                            children![menu_button::<SoloButton>("Play Solo", true, &ui_font),],
                        ));

                        panel.spawn((
                            Node {
                                flex_direction: FlexDirection::Row,
                                justify_content: JustifyContent::SpaceBetween,
                                column_gap: Val::Px(10.0),
                                margin: UiRect::top(Val::Px(4.0)),
                                ..default()
                            },
                            children![
                                menu_button_row::<SettingsButton>("Settings", &ui_font),
                                menu_button_row::<CloseButton>("Quit", &ui_font),
                            ],
                        ));
                    });
                });

            create_settings_panel(parent, &ui_font);
        });
}

fn animate_bg_video(time: Res<Time>, mut query: Query<(&mut BgVideoPlayer, &mut ImageNode)>) {
    for (mut player, mut image_node) in &mut query {
        player.timer.tick(time.delta());
        if player.timer.just_finished() && !player.frames.is_empty() {
            player.current_frame = (player.current_frame + 1) % player.frames.len();
            image_node.image = player.frames[player.current_frame].clone();
        }
    }
}

fn menu_button<T: DefaultMarker>(label: &str, primary: bool, ui_font: &UiFont) -> impl Bundle {
    let (idle, hover, press) = if primary {
        (BTN_PRIMARY_IDLE, BTN_PRIMARY_HOVER, BTN_PRESS)
    } else {
        (BTN_IDLE, BTN_HOVER, BTN_PRESS)
    };

    (
        T::default_marker(),
        Button,
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(48.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BorderColor::all(Color::srgba(
            0.35,
            0.72,
            0.95,
            if primary { 0.45 } else { 0.25 },
        )),
        BackgroundColor(idle),
        MenuButtonColors { idle, hover, press },
        children![(
            Text::new(label),
            TextFont {
                font: FontSource::Handle(ui_font.0.clone()),
                font_size: if primary {
                    FontSize::Px(20.0)
                } else {
                    FontSize::Px(17.0)
                },
                ..default()
            },
            TextColor(Color::WHITE),
        )],
    )
}

fn menu_button_row<T: DefaultMarker>(label: &str, ui_font: &UiFont) -> impl Bundle {
    menu_button::<T>(label, false, ui_font)
}

#[derive(Component, Clone, Copy)]
struct MenuButtonColors {
    idle: Color,
    hover: Color,
    press: Color,
}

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
            &MenuButtonColors,
            Option<&SoloButton>,
            Option<&SettingsButton>,
            Option<&CloseButton>,
        ),
        (With<Button>, Changed<Interaction>),
    >,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
) {
    for (interaction, mut color, colors, solo, settings, close) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(colors.press);
                play_ui_menu_decide(&sound_assets, &sound_settings, &audio);

                if solo.is_some() {
                    next_state.set(AppState::Loading);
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
            Interaction::Hovered => *color = BackgroundColor(colors.hover),
            Interaction::None => *color = BackgroundColor(colors.idle),
        }
    }
}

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
                *color = BackgroundColor(BTN_PRESS);
                if let Ok(mut visibility) = visibility_queries.p0().single_mut() {
                    *visibility = Visibility::Hidden;
                }
                if let Ok(mut visibility) = visibility_queries.p1().single_mut() {
                    *visibility = Visibility::Inherited;
                }
            }
            Interaction::Hovered => *color = BackgroundColor(BTN_HOVER),
            Interaction::None => *color = BackgroundColor(BTN_IDLE),
        }
    }
}

fn cleanup_start_menu(mut commands: Commands, roots: Query<Entity, With<StartMenuRoot>>) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

trait DefaultMarker: Component {
    fn default_marker() -> Self;
}

impl DefaultMarker for SoloButton {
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
