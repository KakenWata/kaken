use bevy::prelude::*;

#[derive(Resource, Default, PartialEq, Eq, Clone, Copy)]
pub enum SettingsTab {
    #[default]
    VideoSettings,
    Keybind,
    Developer,
    Credit,
}

// ========================
// Components
// ========================

#[derive(Component)]
pub struct SettingsPanel;

#[derive(Component)]
pub struct SettingsContentText;

#[derive(Component)]
pub struct VideoTab;

#[derive(Component)]
pub struct KeybindTab;

#[derive(Component)]
pub struct DeveloperTab;

#[derive(Component)]
pub struct CreditTab;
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
// ========================
// UI_Create
// ========================

pub fn create_settings_panel(parent: &mut ChildSpawnerCommands) {
    parent
        .spawn((
            SettingsPanel,
            Visibility::Hidden,
            Node {
                width: Val::Px(600.0),
                height: Val::Px(400.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::FlexStart,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(16.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.05, 0.08, 0.95)),
        ))
        .with_children(|panel| {
            // ===== Tabs =====
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(60.0),
                    justify_content: JustifyContent::SpaceEvenly,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(tab_button::<VideoTab>("Video"));
                    row.spawn(tab_button::<KeybindTab>("Keybind"));
                    row.spawn(tab_button::<DeveloperTab>("Dev"));
                    row.spawn(tab_button::<CreditTab>("Credit"));
                });

            // ===== Content =====
            panel.spawn((
                SettingsContentText,
                Text::new("Video Settings\nTest Content"),
                TextFont {
                    font_size: 28.0,
                    ..default()
                },
                TextColor(Color::WHITE),
            ));
        });
}

// ========================
// Button builder
// ========================

fn tab_button<T: Component + DefaultMarker>(label: &str) -> impl Bundle {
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
            TextFont {
                font_size: 18.0,
                ..default()
            },
            TextColor(Color::WHITE),
        )],
    )
}

// ========================
// Tab switching
// ========================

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

// ========================
// Content update
// ========================

pub fn update_settings_content(
    tab: Res<SettingsTab>,
    mut text_q: Query<&mut Text, With<SettingsContentText>>,
) {
    if !tab.is_changed() {
        return;
    }

    let Ok(mut text) = text_q.single_mut() else {
        return;
    };

    *text = Text::new(match *tab {
        SettingsTab::VideoSettings => "Video Settings\nResolution\nFullscreen\nVSync",
        SettingsTab::Keybind => "Keybind Settings\nWASD / Jump",
        SettingsTab::Developer => "Developer Settings\nFPS / Debug",
        SettingsTab::Credit => "Credits\nCold Colosseum",
    });
}
