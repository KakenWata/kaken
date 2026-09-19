use crate::UiFont;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowMode};

mod settings_persistence;

pub use settings_persistence::{
    GameSettings, is_rebindable_key, key_code_display_name, load_settings, sanitize_fov_degrees,
    sanitize_volume, save_settings,
};

#[derive(Resource, Default, PartialEq, Eq, Clone, Copy)]
pub enum SettingsTab {
    #[default]
    VideoSettings,
    AudioSettings,
    Keybind,
    Developer,
    Credit,
}

#[derive(Resource, Default)]
pub struct KeyRebindState {
    pub waiting: Option<KeyBindingAction>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyBindingAction {
    Forward,
    Backward,
    Left,
    Right,
    Jump,
    Dash,
    SkillPrimary,
    SkillSecondary,
}

pub struct GameSettingsPlugin;

impl Plugin for GameSettingsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(load_settings())
            .init_resource::<SettingsTab>()
            .init_resource::<KeyRebindState>()
            .add_systems(Startup, apply_initial_window_mode)
            .add_systems(Update, (apply_window_mode, apply_camera_fov).chain());
    }
}

#[derive(Component)]
pub struct SettingsPanel;

#[derive(Component)]
pub struct SettingsBackButton;

#[derive(Component)]
pub struct SettingsResetButton;

#[derive(Component)]
pub struct SettingsSaveButton;

#[derive(Component)]
pub struct SettingsTabContent(pub SettingsTab);

#[derive(Component)]
pub struct VideoTab;

#[derive(Component)]
pub struct AudioTab;

#[derive(Component)]
pub struct KeybindTab;

#[derive(Component)]
pub struct DeveloperTab;

#[derive(Component)]
pub struct CreditTab;

#[derive(Component)]
pub struct FpsToggleButton;

#[derive(Component)]
pub struct FpsToggleValueText;

#[derive(Component)]
pub struct CooldownDebugToggleButton;

#[derive(Component)]
pub struct CooldownDebugToggleValueText;

#[derive(Component)]
pub struct FullscreenToggleButton;

#[derive(Component)]
pub struct FullscreenToggleValueText;

#[derive(Component)]
pub struct FovDecreaseButton;

#[derive(Component)]
pub struct FovIncreaseButton;

#[derive(Component)]
pub struct FovValueText;

#[derive(Component)]
pub struct MouseSensDecreaseButton;

#[derive(Component)]
pub struct MouseSensIncreaseButton;

#[derive(Component)]
pub struct MouseSensValueText;

#[derive(Component)]
pub struct MasterVolumeDecreaseButton;

#[derive(Component)]
pub struct MasterVolumeIncreaseButton;

#[derive(Component)]
pub struct MasterVolumeValueText;

#[derive(Component)]
pub struct BgmVolumeDecreaseButton;

#[derive(Component)]
pub struct BgmVolumeIncreaseButton;

#[derive(Component)]
pub struct BgmVolumeValueText;

#[derive(Component)]
pub struct SfxVolumeDecreaseButton;

#[derive(Component)]
pub struct SfxVolumeIncreaseButton;

#[derive(Component)]
pub struct SfxVolumeValueText;

#[derive(Component)]
pub struct KeybindButton(pub KeyBindingAction);

#[derive(Component)]
pub struct KeybindValueText(pub KeyBindingAction);

pub trait DefaultMarker: Component {
    fn default_marker() -> Self;
}

impl DefaultMarker for VideoTab {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for AudioTab {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for KeybindTab {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for DeveloperTab {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for CreditTab {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for SettingsBackButton {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for SettingsResetButton {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for SettingsSaveButton {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for CooldownDebugToggleButton {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for CooldownDebugToggleValueText {
    fn default_marker() -> Self {
        Self
    }
}

macro_rules! impl_default_marker {
    ($($t:ty),+ $(,)?) => {
        $(impl DefaultMarker for $t {
            fn default_marker() -> Self {
                Self
            }
        })+
    };
}

impl_default_marker!(
    FullscreenToggleButton,
    FullscreenToggleValueText,
    FovDecreaseButton,
    FovIncreaseButton,
    FovValueText,
    MouseSensDecreaseButton,
    MouseSensIncreaseButton,
    MouseSensValueText,
    MasterVolumeDecreaseButton,
    MasterVolumeIncreaseButton,
    MasterVolumeValueText,
    BgmVolumeDecreaseButton,
    BgmVolumeIncreaseButton,
    BgmVolumeValueText,
    SfxVolumeDecreaseButton,
    SfxVolumeIncreaseButton,
    SfxVolumeValueText,
);

fn text_font(font_size: f32, ui_font: &UiFont) -> TextFont {
    TextFont {
        font: FontSource::Handle(ui_font.0.clone()),
        font_size: FontSize::Px(font_size),
        ..default()
    }
}

pub fn create_settings_panel(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
    let f = |s| text_font(s, ui_font);
    parent
        .spawn((
            SettingsPanel,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    Node {
                        width: Val::Px(640.0),
                        height: Val::Px(520.0),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::FlexStart,
                        align_items: AlignItems::Stretch,
                        padding: UiRect::all(Val::Px(16.0)),
                        row_gap: Val::Px(12.0),
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    BorderColor::all(Color::srgb(0.45, 0.45, 0.6)),
                    BackgroundColor(Color::srgba(0.05, 0.05, 0.08, 0.95)),
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Text::new("Settings"),
                        f(32.0),
                        TextColor(Color::WHITE),
                        Node {
                            align_self: AlignSelf::Center,
                            margin: UiRect::bottom(Val::Px(4.0)),
                            ..default()
                        },
                    ));

                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(48.0),
                            justify_content: JustifyContent::SpaceEvenly,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn(tab_button::<VideoTab>("Video", ui_font));
                            row.spawn(tab_button::<AudioTab>("Audio", ui_font));
                            row.spawn(tab_button::<KeybindTab>("Keybind", ui_font));
                            row.spawn(tab_button::<DeveloperTab>("Dev", ui_font));
                            row.spawn(tab_button::<CreditTab>("Credit", ui_font));
                        });

                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_grow: 1.0,
                            position_type: PositionType::Relative,
                            ..default()
                        })
                        .with_children(|content_area| {
                            spawn_video_tab(content_area, ui_font);
                            spawn_audio_tab(content_area, ui_font);
                            spawn_keybind_tab(content_area, ui_font);
                            spawn_developer_tab(content_area, ui_font);
                            spawn_tab_content(
                                content_area,
                                SettingsTab::Credit,
                                &[
                                    ("Game", "Cold Colosseum"),
                                    ("Engine", "Bevy"),
                                    ("Author", "kaken_I3"),
                                ],
                                ui_font,
                            );
                        });

                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::SpaceEvenly,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn(menu_button::<SettingsResetButton>("Reset", ui_font));
                            row.spawn(menu_button::<SettingsSaveButton>("Save", ui_font));
                            row.spawn(menu_button::<SettingsBackButton>("Back", ui_font));
                        });
                });
        });
}

fn spawn_video_tab(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
    parent
        .spawn((
            SettingsTabContent(SettingsTab::VideoSettings),
            Visibility::Inherited,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            },
        ))
        .with_children(|content| {
            content.spawn(toggle_row::<
                FullscreenToggleButton,
                FullscreenToggleValueText,
            >("Fullscreen", "Off", ui_font));
            content.spawn(stepper_row::<
                FovDecreaseButton,
                FovIncreaseButton,
                FovValueText,
            >("FOV", "75", ui_font));
            content.spawn(stepper_row::<
                MouseSensDecreaseButton,
                MouseSensIncreaseButton,
                MouseSensValueText,
            >("Mouse Sensitivity", "0.0020", ui_font));
            content.spawn(setting_row("V-Sync", "On", ui_font));
            content.spawn(setting_row("Quality", "High", ui_font));
        });
}

fn spawn_audio_tab(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
    parent
        .spawn((
            SettingsTabContent(SettingsTab::AudioSettings),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            },
        ))
        .with_children(|content| {
            content.spawn(stepper_row::<
                MasterVolumeDecreaseButton,
                MasterVolumeIncreaseButton,
                MasterVolumeValueText,
            >("Master Volume", "100%", ui_font));
            content.spawn(stepper_row::<
                BgmVolumeDecreaseButton,
                BgmVolumeIncreaseButton,
                BgmVolumeValueText,
            >("BGM Volume", "100%", ui_font));
            content.spawn(stepper_row::<
                SfxVolumeDecreaseButton,
                SfxVolumeIncreaseButton,
                SfxVolumeValueText,
            >("SFX Volume", "100%", ui_font));
        });
}

fn spawn_keybind_tab(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
    let rows = [
        (KeyBindingAction::Forward, "Forward"),
        (KeyBindingAction::Backward, "Backward"),
        (KeyBindingAction::Left, "Move Left"),
        (KeyBindingAction::Right, "Move Right"),
        (KeyBindingAction::Jump, "Jump"),
        (KeyBindingAction::Dash, "Dash"),
        (KeyBindingAction::SkillPrimary, "Skill Q"),
        (KeyBindingAction::SkillSecondary, "Skill E"),
    ];

    parent
        .spawn((
            SettingsTabContent(SettingsTab::Keybind),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            },
        ))
        .with_children(|content| {
            for (action, label) in rows {
                content.spawn(keybind_row(action, label, ui_font));
            }
        });
}

fn spawn_developer_tab(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
    let f = |s| text_font(s, ui_font);
    parent
        .spawn((
            SettingsTabContent(SettingsTab::Developer),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            },
        ))
        .with_children(|content| {
            content.spawn((
                FpsToggleButton,
                Button,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(36.0),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    padding: UiRect::horizontal(Val::Px(12.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BorderColor::all(Color::srgb(0.3, 0.3, 0.38)),
                BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
                children![
                    (
                        Text::new("FPS Indicates"),
                        f(20.0),
                        TextColor(Color::srgb(0.85, 0.85, 0.9)),
                    ),
                    (
                        FpsToggleValueText,
                        Text::new("Off"),
                        f(20.0),
                        TextColor(Color::srgb(0.65, 0.75, 0.95)),
                    ),
                ],
            ));
            content.spawn((
                CooldownDebugToggleButton,
                Button,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(36.0),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    padding: UiRect::horizontal(Val::Px(12.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BorderColor::all(Color::srgb(0.3, 0.3, 0.38)),
                BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
                children![
                    (
                        Text::new("Cooldown Debug"),
                        f(20.0),
                        TextColor(Color::srgb(0.85, 0.85, 0.9)),
                    ),
                    (
                        CooldownDebugToggleValueText,
                        Text::new("Off"),
                        f(20.0),
                        TextColor(Color::srgb(0.65, 0.75, 0.95)),
                    ),
                ],
            ));
            content.spawn(setting_row("DebugLog", "Off", ui_font));
            content.spawn(setting_row("LogLevel", "Info", ui_font));
        });
}

fn spawn_tab_content(
    parent: &mut ChildSpawnerCommands,
    tab: SettingsTab,
    rows: &[(&str, &str)],
    ui_font: &UiFont,
) {
    parent
        .spawn((
            SettingsTabContent(tab),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            },
        ))
        .with_children(|content| {
            for (label, value) in rows {
                content.spawn(setting_row(label, value, ui_font));
            }
        });
}

fn setting_row(label: &str, value: &str, ui_font: &UiFont) -> impl Bundle {
    let f = |s| text_font(s, ui_font);
    (
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(36.0),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(Val::Px(12.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BorderColor::all(Color::srgb(0.3, 0.3, 0.38)),
        BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
        children![
            (
                Text::new(label),
                f(20.0),
                TextColor(Color::srgb(0.85, 0.85, 0.9)),
            ),
            (
                Text::new(value),
                f(20.0),
                TextColor(Color::srgb(0.65, 0.75, 0.95)),
            ),
        ],
    )
}

fn toggle_row<B: Component + DefaultMarker, V: Component + DefaultMarker>(
    label: &str,
    value: &str,
    ui_font: &UiFont,
) -> impl Bundle {
    let f = |s| text_font(s, ui_font);
    (
        B::default_marker(),
        Button,
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(36.0),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(Val::Px(12.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BorderColor::all(Color::srgb(0.3, 0.3, 0.38)),
        BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
        children![
            (
                Text::new(label),
                f(20.0),
                TextColor(Color::srgb(0.85, 0.85, 0.9)),
            ),
            (
                V::default_marker(),
                Text::new(value),
                f(20.0),
                TextColor(Color::srgb(0.65, 0.75, 0.95)),
            ),
        ],
    )
}

fn stepper_row<
    D: Component + DefaultMarker,
    I: Component + DefaultMarker,
    V: Component + DefaultMarker,
>(
    label: &str,
    value: &str,
    ui_font: &UiFont,
) -> impl Bundle {
    let f = |s| text_font(s, ui_font);
    (
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(36.0),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(Val::Px(12.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BorderColor::all(Color::srgb(0.3, 0.3, 0.38)),
        BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
        children![
            (
                Text::new(label),
                f(20.0),
                TextColor(Color::srgb(0.85, 0.85, 0.9)),
            ),
            (
                Node {
                    column_gap: Val::Px(8.0),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    (
                        D::default_marker(),
                        Button,
                        Node {
                            width: Val::Px(28.0),
                            height: Val::Px(28.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
                        children![(Text::new("-"), f(18.0), TextColor(Color::WHITE),)],
                    ),
                    (
                        V::default_marker(),
                        Text::new(value),
                        f(20.0),
                        TextColor(Color::srgb(0.65, 0.75, 0.95)),
                        Node {
                            min_width: Val::Px(72.0),
                            ..default()
                        },
                    ),
                    (
                        I::default_marker(),
                        Button,
                        Node {
                            width: Val::Px(28.0),
                            height: Val::Px(28.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
                        children![(Text::new("+"), f(18.0), TextColor(Color::WHITE),)],
                    ),
                ],
            ),
        ],
    )
}

fn keybind_row(action: KeyBindingAction, label: &str, ui_font: &UiFont) -> impl Bundle {
    let f = |s| text_font(s, ui_font);
    (
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(36.0),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(Val::Px(12.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BorderColor::all(Color::srgb(0.3, 0.3, 0.38)),
        BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
        children![
            (
                Text::new(label),
                f(20.0),
                TextColor(Color::srgb(0.85, 0.85, 0.9)),
            ),
            (
                KeybindButton(action),
                Button,
                Node {
                    min_width: Val::Px(96.0),
                    height: Val::Px(28.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    padding: UiRect::horizontal(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
                children![(
                    KeybindValueText(action),
                    Text::new("..."),
                    f(18.0),
                    TextColor(Color::srgb(0.65, 0.75, 0.95)),
                )],
            ),
        ],
    )
}

fn menu_button<T: DefaultMarker>(label: &str, ui_font: &UiFont) -> impl Bundle {
    (
        T::default_marker(),
        Button,
        Node {
            width: Val::Px(140.0),
            height: Val::Px(44.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
        children![(
            Text::new(label),
            text_font(22.0, ui_font),
            TextColor(Color::WHITE),
        )],
    )
}

fn tab_button<T: Component + DefaultMarker>(label: &str, ui_font: &UiFont) -> impl Bundle {
    (
        T::default_marker(),
        Button,
        Node {
            width: Val::Px(108.0),
            height: Val::Px(40.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
        children![(
            Text::new(label),
            text_font(18.0, ui_font),
            TextColor(Color::WHITE),
        )],
    )
}

fn key_for_action(settings: &GameSettings, action: KeyBindingAction) -> KeyCode {
    match action {
        KeyBindingAction::Forward => settings.key_bindings.forward,
        KeyBindingAction::Backward => settings.key_bindings.backward,
        KeyBindingAction::Left => settings.key_bindings.left,
        KeyBindingAction::Right => settings.key_bindings.right,
        KeyBindingAction::Jump => settings.key_bindings.jump,
        KeyBindingAction::Dash => settings.key_bindings.dash,
        KeyBindingAction::SkillPrimary => settings.key_bindings.skill_primary,
        KeyBindingAction::SkillSecondary => settings.key_bindings.skill_secondary,
    }
}

fn set_key_for_action(settings: &mut GameSettings, action: KeyBindingAction, key: KeyCode) {
    match action {
        KeyBindingAction::Forward => settings.key_bindings.forward = key,
        KeyBindingAction::Backward => settings.key_bindings.backward = key,
        KeyBindingAction::Left => settings.key_bindings.left = key,
        KeyBindingAction::Right => settings.key_bindings.right = key,
        KeyBindingAction::Jump => settings.key_bindings.jump = key,
        KeyBindingAction::Dash => settings.key_bindings.dash = key,
        KeyBindingAction::SkillPrimary => settings.key_bindings.skill_primary = key,
        KeyBindingAction::SkillSecondary => settings.key_bindings.skill_secondary = key,
    }
}

fn volume_percent(value: f32) -> String {
    format!("{}%", (sanitize_volume(value) * 100.0).round() as i32)
}

fn apply_initial_window_mode(
    settings: Res<GameSettings>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if let Ok(mut window) = windows.single_mut() {
        window.mode = if settings.fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
        } else {
            WindowMode::Windowed
        };
    }
}

fn apply_window_mode(
    settings: Res<GameSettings>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if !settings.is_changed() {
        return;
    }
    if let Ok(mut window) = windows.single_mut() {
        let desired = if settings.fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
        } else {
            WindowMode::Windowed
        };
        if window.mode != desired {
            window.mode = desired;
        }
    }
}

fn apply_camera_fov(
    settings: Res<GameSettings>,
    mut cameras: Query<&mut Projection, With<crate::gameplay::ThirdPersonCamera>>,
) {
    let fov = settings.sanitized_fov_radians();
    for mut projection in &mut cameras {
        if let Projection::Perspective(perspective) = &mut *projection {
            perspective.fov = fov;
        }
    }
}

pub fn settings_tab_buttons(
    mut tab: ResMut<SettingsTab>,
    mut query: Query<
        (
            &Interaction,
            Option<&VideoTab>,
            Option<&AudioTab>,
            Option<&KeybindTab>,
            Option<&DeveloperTab>,
            Option<&CreditTab>,
        ),
        (With<Button>, Changed<Interaction>),
    >,
) {
    for (interaction, video, audio, keybind, dev, credit) in &mut query {
        if *interaction != Interaction::Pressed {
            continue;
        }

        if video.is_some() {
            *tab = SettingsTab::VideoSettings;
        } else if audio.is_some() {
            *tab = SettingsTab::AudioSettings;
        } else if keybind.is_some() {
            *tab = SettingsTab::Keybind;
        } else if dev.is_some() {
            *tab = SettingsTab::Developer;
        } else if credit.is_some() {
            *tab = SettingsTab::Credit;
        }
    }
}

pub fn update_settings_content(
    tab: Res<SettingsTab>,
    mut content_query: Query<(&SettingsTabContent, &mut Visibility)>,
) {
    if !tab.is_changed() {
        return;
    }

    for (content_tab, mut visibility) in &mut content_query {
        *visibility = if content_tab.0 == *tab {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

pub fn fps_toggle_button(
    mut settings: ResMut<GameSettings>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<FpsToggleButton>),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                settings.show_fps = !settings.show_fps;
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
        }
    }
}

pub fn cooldown_debug_toggle_button(
    mut settings: ResMut<GameSettings>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<CooldownDebugToggleButton>),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                settings.show_cooldown_debug = !settings.show_cooldown_debug;
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
        }
    }
}

pub fn fullscreen_toggle_button(
    mut settings: ResMut<GameSettings>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<FullscreenToggleButton>),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                settings.fullscreen = !settings.fullscreen;
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
        }
    }
}

pub fn fov_stepper_buttons(
    mut settings: ResMut<GameSettings>,
    mut decrease: Query<
        &Interaction,
        (Changed<Interaction>, With<FovDecreaseButton>, With<Button>),
    >,
    mut increase: Query<
        &Interaction,
        (Changed<Interaction>, With<FovIncreaseButton>, With<Button>),
    >,
) {
    for interaction in &mut decrease {
        if *interaction == Interaction::Pressed {
            settings.fov_degrees = sanitize_fov_degrees(settings.fov_degrees - 5.0);
        }
    }
    for interaction in &mut increase {
        if *interaction == Interaction::Pressed {
            settings.fov_degrees = sanitize_fov_degrees(settings.fov_degrees + 5.0);
        }
    }
}

pub fn mouse_sensitivity_stepper_buttons(
    mut settings: ResMut<GameSettings>,
    mut decrease: Query<
        &Interaction,
        (
            Changed<Interaction>,
            With<MouseSensDecreaseButton>,
            With<Button>,
        ),
    >,
    mut increase: Query<
        &Interaction,
        (
            Changed<Interaction>,
            With<MouseSensIncreaseButton>,
            With<Button>,
        ),
    >,
) {
    for interaction in &mut decrease {
        if *interaction == Interaction::Pressed {
            let next = settings.mouse_sensitivity - 0.0005;
            settings.mouse_sensitivity = if next >= settings_persistence::MOUSE_SENSITIVITY_MIN {
                next
            } else {
                settings_persistence::MOUSE_SENSITIVITY_MIN
            };
        }
    }
    for interaction in &mut increase {
        if *interaction == Interaction::Pressed {
            settings.mouse_sensitivity += 0.0005;
        }
    }
}

pub fn volume_stepper_buttons(
    mut settings: ResMut<GameSettings>,
    mut master_dec: Query<
        &Interaction,
        (
            Changed<Interaction>,
            With<MasterVolumeDecreaseButton>,
            With<Button>,
        ),
    >,
    mut master_inc: Query<
        &Interaction,
        (
            Changed<Interaction>,
            With<MasterVolumeIncreaseButton>,
            With<Button>,
        ),
    >,
    mut bgm_dec: Query<
        &Interaction,
        (
            Changed<Interaction>,
            With<BgmVolumeDecreaseButton>,
            With<Button>,
        ),
    >,
    mut bgm_inc: Query<
        &Interaction,
        (
            Changed<Interaction>,
            With<BgmVolumeIncreaseButton>,
            With<Button>,
        ),
    >,
    mut sfx_dec: Query<
        &Interaction,
        (
            Changed<Interaction>,
            With<SfxVolumeDecreaseButton>,
            With<Button>,
        ),
    >,
    mut sfx_inc: Query<
        &Interaction,
        (
            Changed<Interaction>,
            With<SfxVolumeIncreaseButton>,
            With<Button>,
        ),
    >,
) {
    for interaction in &mut master_dec {
        if *interaction == Interaction::Pressed {
            settings.master_volume = sanitize_volume(settings.master_volume - 0.1);
        }
    }
    for interaction in &mut master_inc {
        if *interaction == Interaction::Pressed {
            settings.master_volume = sanitize_volume(settings.master_volume + 0.1);
        }
    }
    for interaction in &mut bgm_dec {
        if *interaction == Interaction::Pressed {
            settings.bgm_volume = sanitize_volume(settings.bgm_volume - 0.1);
        }
    }
    for interaction in &mut bgm_inc {
        if *interaction == Interaction::Pressed {
            settings.bgm_volume = sanitize_volume(settings.bgm_volume + 0.1);
        }
    }
    for interaction in &mut sfx_dec {
        if *interaction == Interaction::Pressed {
            settings.sfx_volume = sanitize_volume(settings.sfx_volume - 0.1);
        }
    }
    for interaction in &mut sfx_inc {
        if *interaction == Interaction::Pressed {
            settings.sfx_volume = sanitize_volume(settings.sfx_volume + 0.1);
        }
    }
}

pub fn keybind_buttons(
    mut rebind_state: ResMut<KeyRebindState>,
    mut buttons: Query<
        (&Interaction, &KeybindButton, &mut BackgroundColor),
        (Changed<Interaction>, With<Button>),
    >,
) {
    for (interaction, button, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                rebind_state.waiting = Some(button.0);
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
        }
    }
}

pub fn keybind_capture(
    mut settings: ResMut<GameSettings>,
    mut rebind_state: ResMut<KeyRebindState>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    let Some(action) = rebind_state.waiting else {
        return;
    };

    for key in keys.get_just_pressed() {
        if !is_rebindable_key(*key) {
            continue;
        }
        set_key_for_action(&mut settings, action, *key);
        rebind_state.waiting = None;
        return;
    }
}

pub fn settings_reset_button(
    mut settings: ResMut<GameSettings>,
    mut rebind_state: ResMut<KeyRebindState>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (
            Changed<Interaction>,
            With<SettingsResetButton>,
            With<Button>,
        ),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                settings.reset_to_defaults();
                rebind_state.waiting = None;
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
        }
    }
}

pub fn settings_save_button(
    settings: Res<GameSettings>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<SettingsSaveButton>, With<Button>),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                let _ = save_settings(&settings);
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
        }
    }
}

pub fn sync_settings_ui_labels(
    settings: Res<GameSettings>,
    rebind_state: Res<KeyRebindState>,
    mut query: Query<(
        &mut Text,
        Option<&FpsToggleValueText>,
        Option<&CooldownDebugToggleValueText>,
        Option<&FullscreenToggleValueText>,
        Option<&FovValueText>,
        Option<&MouseSensValueText>,
        Option<&MasterVolumeValueText>,
        Option<&BgmVolumeValueText>,
        Option<&SfxVolumeValueText>,
        Option<&KeybindValueText>,
    )>,
) {
    if !settings.is_changed() && !rebind_state.is_changed() {
        return;
    }

    let fps_label = if settings.show_fps { "On" } else { "Off" };
    let cooldown_debug_label = if settings.show_cooldown_debug { "On" } else { "Off" };
    let fullscreen_label = if settings.fullscreen { "On" } else { "Off" };
    let fov_label = format!("{:.0}", sanitize_fov_degrees(settings.fov_degrees));
    let mouse_label = format!("{:.4}", settings.sanitized_mouse_sensitivity());
    let master_label = volume_percent(settings.master_volume);
    let bgm_label = volume_percent(settings.bgm_volume);
    let sfx_label = volume_percent(settings.sfx_volume);

    for (mut text, fps, cooldown_debug, fullscreen, fov, mouse, master, bgm, sfx, keybind) in &mut query {
        if fps.is_some() {
            **text = fps_label.to_string();
        } else if cooldown_debug.is_some() {
            **text = cooldown_debug_label.to_string();
        } else if fullscreen.is_some() {
            **text = fullscreen_label.to_string();
        } else if fov.is_some() {
            **text = fov_label.clone();
        } else if mouse.is_some() {
            **text = mouse_label.clone();
        } else if master.is_some() {
            **text = master_label.clone();
        } else if bgm.is_some() {
            **text = bgm_label.clone();
        } else if sfx.is_some() {
            **text = sfx_label.clone();
        } else if let Some(action) = keybind {
            **text = if rebind_state.waiting == Some(action.0) {
                "Press key...".to_string()
            } else {
                key_code_display_name(key_for_action(&settings, action.0))
            };
        }
    }
}
