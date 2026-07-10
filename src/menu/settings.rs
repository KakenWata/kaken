use crate::UiFont;
use bevy::prelude::*;

#[derive(Resource, Clone)]
pub struct GameSettings {
    pub show_fps: bool,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self { show_fps: false }
    }
}

#[derive(Resource, Default, PartialEq, Eq, Clone, Copy)]
pub enum SettingsTab {
    #[default]
    VideoSettings,
    Keybind,
    Developer,
    Credit,
}

pub struct GameSettingsPlugin;

impl Plugin for GameSettingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameSettings>()
            .init_resource::<SettingsTab>();
    }
}

#[derive(Component)]
pub struct SettingsPanel;

#[derive(Component)]
pub struct SettingsBackButton;

#[derive(Component)]
pub struct SettingsTabContent(pub SettingsTab);

#[derive(Component)]
pub struct VideoTab;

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

pub trait DefaultMarker: Component {
    fn default_marker() -> Self;
}

impl DefaultMarker for VideoTab {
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

/// UiFontã‚’ä½¿ã£ã¦ãƒ?ã‚­ã‚¹ãƒˆã‚’ä½œæ?ã™ã‚‹ã?˜ãƒ«ãƒ‘ã?¼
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
                        width: Val::Px(600.0),
                        height: Val::Px(440.0),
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
                            spawn_tab_content(
                                content_area,
                                SettingsTab::VideoSettings,
                                &[
                                    ("Screen Resolution", "1920 x 1080"),
                                    ("Fullscreen", "Off"),
                                    ("V-Sync", "On"),
                                    ("Quality", "High"),
                                ],
                                ui_font,
                            );
                            spawn_tab_content(
                                content_area,
                                SettingsTab::Keybind,
                                &[
                                    ("Forward", "W"),
                                    ("Backward", "S"),
                                    ("Move Left", "A"),
                                    ("Move Right", "D"),
                                    ("Jump", "Space"),
                                ],
                                ui_font,
                            );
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

                    panel.spawn(menu_button::<SettingsBackButton>("Back", ui_font));
                });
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
    let visible = if tab == SettingsTab::default() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    parent
        .spawn((
            SettingsTabContent(tab),
            visible,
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

fn menu_button<T: DefaultMarker>(label: &str, ui_font: &UiFont) -> impl Bundle {
    (
        T::default_marker(),
        Button,
        Node {
            width: Val::Px(160.0),
            height: Val::Px(44.0),
            align_self: AlignSelf::Center,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            margin: UiRect::top(Val::Px(4.0)),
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
            width: Val::Px(120.0),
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

pub fn settings_tab_buttons(
    mut tab: ResMut<SettingsTab>,
    mut query: Query<
        (
            &Interaction,
            Option<&VideoTab>,
            Option<&KeybindTab>,
            Option<&DeveloperTab>,
            Option<&CreditTab>,
        ),
        (With<Button>, Changed<Interaction>),
    >,
) {
    for (interaction, video, keybind, dev, credit) in &mut query {
        if *interaction != Interaction::Pressed {
            continue;
        }

        if video.is_some() {
            *tab = SettingsTab::VideoSettings;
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

pub fn sync_fps_toggle_label(
    settings: Res<GameSettings>,
    mut value_text: Query<&mut Text, With<FpsToggleValueText>>,
) {
    if !settings.is_changed() {
        return;
    }
    let label = if settings.show_fps { "On" } else { "Off" };
    for mut text in &mut value_text {
        **text = label.to_string();
    }
}
