use super::camera::TpsCamera;
use avian3d::prelude::*;
use bevy::app::AppExit;
use bevy::prelude::*;

use super::*;
use crate::UiFont;
use crate::menu::settings::{
    KeyRebindState, SettingsBackButton, SettingsPanel, SettingsReturnMenu, create_settings_panel,
};

// ---------------------------------------------------------------------------
// Pause Menu Setup
// ---------------------------------------------------------------------------

pub(super) fn setup_pause_menu(mut commands: Commands, ui_font: Res<UiFont>) {
    // Settings panel
    commands
        .spawn((
            GameplayEntity,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                ..default()
            },
        ))
        .with_children(|parent| {
            create_settings_panel(parent, &ui_font);
        });

    // Pause menu
    commands
        .spawn((
            GameplayEntity,
            PauseMenuRoot,
            SettingsReturnMenu,
            Visibility::Hidden,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    Node {
                        width: Val::Px(320.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(14.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        padding: UiRect::all(Val::Px(28.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.04, 0.05, 0.09, 0.95)),
                    BorderColor::all(Color::srgba(0.35, 0.72, 0.95, 0.6)),
                ))
                .with_children(|panel| {
                    // Title
                    panel.spawn((
                        Text::new("PAUSED"),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(34.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.35, 0.72, 0.95)),
                        Node {
                            margin: UiRect::bottom(Val::Px(12.0)),
                            ..default()
                        },
                    ));

                    // Resume
                    panel.spawn((
                        PauseResumeButton,
                        Button,
                        Node {
                            width: Val::Px(250.0),
                            height: Val::Px(48.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.2, 0.65, 0.35)),
                        children![(
                            Text::new("Resume"),
                            TextFont {
                                font: FontSource::Handle(ui_font.0.clone()),
                                font_size: FontSize::Px(22.0),
                                ..default()
                            },
                            TextColor(Color::WHITE),
                        )],
                    ));

                    // Settings
                    panel.spawn((
                        PauseSettingsButton,
                        Button,
                        Node {
                            width: Val::Px(250.0),
                            height: Val::Px(48.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.15, 0.35, 0.55)),
                        children![(
                            Text::new("Settings"),
                            TextFont {
                                font: FontSource::Handle(ui_font.0.clone()),
                                font_size: FontSize::Px(22.0),
                                ..default()
                            },
                            TextColor(Color::WHITE),
                        )],
                    ));

                    // Home
                    panel.spawn((
                        PauseHomeButton,
                        Button,
                        Node {
                            width: Val::Px(250.0),
                            height: Val::Px(48.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.2, 0.3, 0.65)),
                        children![(
                            Text::new("Home"),
                            TextFont {
                                font: FontSource::Handle(ui_font.0.clone()),
                                font_size: FontSize::Px(22.0),
                                ..default()
                            },
                            TextColor(Color::WHITE),
                        )],
                    ));

                    // Quit
                    panel.spawn((
                        PauseQuitButton,
                        Button,
                        Node {
                            width: Val::Px(250.0),
                            height: Val::Px(48.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.65, 0.18, 0.18)),
                        children![(
                            Text::new("Quit"),
                            TextFont {
                                font: FontSource::Handle(ui_font.0.clone()),
                                font_size: FontSize::Px(22.0),
                                ..default()
                            },
                            TextColor(Color::WHITE),
                        )],
                    ));
                });
        });
}

// ---------------------------------------------------------------------------
// Gameplay Cleanup
// ---------------------------------------------------------------------------

pub(super) fn cleanup_gameplay(
    mut commands: Commands,
    entities: Query<(Entity, Option<&ChildOf>), With<GameplayEntity>>,
    gameplay_parents: Query<(), With<GameplayEntity>>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut physics_time: ResMut<Time<Physics>>,
    mut rebind_state: ResMut<KeyRebindState>,
) {
    pause_menu.open = false;
    physics_time.unpause();
    rebind_state.waiting = None;

    for (entity, parent) in &entities {
        if let Some(parent) = parent {
            if gameplay_parents.contains(parent.parent()) {
                continue;
            }
        }

        commands.entity(entity).despawn();
    }
}

// ---------------------------------------------------------------------------
// Pause Toggle
// ---------------------------------------------------------------------------

pub(super) fn toggle_pause_menu(
    keys: Res<ButtonInput<KeyCode>>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut menu_query: Query<&mut Visibility, With<PauseMenuRoot>>,
    mut settings_query: Query<&mut Visibility, (With<SettingsPanel>, Without<PauseMenuRoot>)>,
    mut camera_query: Query<&mut TpsCamera>,
) {
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }

    // If settings are open, return to pause menu.
    if let Some(mut settings_visibility) = settings_query
        .iter_mut()
        .find(|visibility| **visibility != Visibility::Hidden)
    {
        *settings_visibility = Visibility::Hidden;

        if let Ok(mut visibility) = menu_query.single_mut() {
            *visibility = Visibility::Visible;
        }

        // Still paused.
        pause_menu.open = true;

        if let Ok(mut camera) = camera_query.single_mut() {
            camera.cursor_lock_active = true;
        }

        return;
    }

    // Toggle pause.
    pause_menu.open = !pause_menu.open;

    if let Ok(mut visibility) = menu_query.single_mut() {
        *visibility = if pause_menu.open {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    // true = paused, false = gameplay active.
    if let Ok(mut camera) = camera_query.single_mut() {
        camera.cursor_lock_active = pause_menu.open;
    }
}

pub(super) fn sync_physics_with_pause_menu(
    pause_menu: Res<PauseMenuState>,
    mut physics_time: ResMut<Time<Physics>>,
) {
    if pause_menu.open {
        physics_time.pause();
    } else if physics_time.is_paused() {
        physics_time.unpause();
    }
}

// ---------------------------------------------------------------------------
// Pause Menu Buttons
// ---------------------------------------------------------------------------

pub(super) fn pause_menu_buttons(
    mut pause_menu: ResMut<PauseMenuState>,
    mut button_query: Query<
        (
            &Interaction,
            &mut BackgroundColor,
            Option<&PauseResumeButton>,
            Option<&PauseSettingsButton>,
            Option<&PauseHomeButton>,
            Option<&PauseQuitButton>,
        ),
        (
            Changed<Interaction>,
            Or<(
                With<PauseResumeButton>,
                With<PauseSettingsButton>,
                With<PauseHomeButton>,
                With<PauseQuitButton>,
            )>,
            With<Button>,
        ),
    >,
    mut menu_query: Query<&mut Visibility, With<PauseMenuRoot>>,
    mut settings_query: Query<&mut Visibility, (With<SettingsPanel>, Without<PauseMenuRoot>)>,
    mut camera_query: Query<&mut TpsCamera>,
    mut app_exit: MessageWriter<AppExit>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if !pause_menu.open {
        return;
    }

    for (interaction, mut color, resume, settings, home, quit) in &mut button_query {
        match *interaction {
            Interaction::Pressed => {
                if resume.is_some() {
                    *color = BackgroundColor(Color::srgb(0.15, 0.55, 0.3));

                    // Close pause menu.
                    pause_menu.open = false;

                    if let Ok(mut visibility) = menu_query.single_mut() {
                        *visibility = Visibility::Hidden;
                    }

                    // Resume camera control.
                    if let Ok(mut camera) = camera_query.single_mut() {
                        camera.cursor_lock_active = false;
                    }
                } else if settings.is_some() {
                    *color = BackgroundColor(Color::srgb(0.1, 0.25, 0.45));

                    for mut visibility in &mut menu_query {
                        *visibility = Visibility::Hidden;
                    }

                    for mut visibility in &mut settings_query {
                        *visibility = Visibility::Visible;
                    }

                    // Keep gameplay paused while settings are open.
                    if let Ok(mut camera) = camera_query.single_mut() {
                        camera.cursor_lock_active = true;
                    }
                } else if home.is_some() {
                    *color = BackgroundColor(Color::srgb(0.15, 0.3, 0.55));
                    next_state.set(AppState::StartMenu);
                } else if quit.is_some() {
                    *color = BackgroundColor(Color::srgb(0.55, 0.15, 0.15));
                    app_exit.write(AppExit::Success);
                }
            }

            Interaction::Hovered => {
                if resume.is_some() {
                    *color = BackgroundColor(Color::srgb(0.3, 0.85, 0.5));
                } else if home.is_some() {
                    *color = BackgroundColor(Color::srgb(0.3, 0.5, 0.85));
                } else if quit.is_some() {
                    *color = BackgroundColor(Color::srgb(0.85, 0.25, 0.25));
                }
            }

            Interaction::None => {
                if resume.is_some() {
                    *color = BackgroundColor(Color::srgb(0.2, 0.75, 0.4));
                } else if home.is_some() {
                    *color = BackgroundColor(Color::srgb(0.2, 0.4, 0.75));
                } else if quit.is_some() {
                    *color = BackgroundColor(Color::srgb(0.75, 0.2, 0.2));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Settings Back Button
// ---------------------------------------------------------------------------

pub(super) fn pause_settings_back_button(
    interactions: Query<&Interaction, (Changed<Interaction>, With<SettingsBackButton>)>,
    mut settings_query: Query<&mut Visibility, (With<SettingsPanel>, Without<PauseMenuRoot>)>,
    mut pause_query: Query<&mut Visibility, (With<PauseMenuRoot>, Without<SettingsPanel>)>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut camera_query: Query<&mut TpsCamera>,
) {
    for interaction in &interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }

        for mut visibility in &mut settings_query {
            *visibility = Visibility::Hidden;
        }

        for mut visibility in &mut pause_query {
            *visibility = Visibility::Visible;
        }

        // Returning from settings does not resume gameplay.
        pause_menu.open = true;

        if let Ok(mut camera) = camera_query.single_mut() {
            camera.cursor_lock_active = true;
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_settings_button_shows_settings_without_resuming_gameplay() {
        let mut app = App::new();

        app.init_resource::<PauseMenuState>()
            .init_resource::<NextState<crate::AppState>>()
            .add_message::<AppExit>()
            .add_systems(Update, pause_menu_buttons);

        let pause_root = app
            .world_mut()
            .spawn((PauseMenuRoot, Visibility::Visible))
            .id();

        let settings_panel = app
            .world_mut()
            .spawn((SettingsPanel, Visibility::Hidden))
            .id();

        app.world_mut().spawn((
            PauseSettingsButton,
            Button,
            Interaction::Pressed,
            BackgroundColor::default(),
        ));

        app.world_mut().resource_mut::<PauseMenuState>().open = true;

        app.update();

        let world = app.world();

        assert_eq!(
            *world.get::<Visibility>(pause_root).unwrap(),
            Visibility::Hidden
        );

        assert_eq!(
            *world.get::<Visibility>(settings_panel).unwrap(),
            Visibility::Visible
        );

        assert!(world.resource::<PauseMenuState>().open);
    }

    #[test]
    fn settings_back_button_returns_to_pause_menu() {
        let mut app = App::new();

        app.init_resource::<PauseMenuState>()
            .add_systems(Update, pause_settings_back_button);

        let pause_root = app
            .world_mut()
            .spawn((PauseMenuRoot, Visibility::Hidden))
            .id();

        let settings_panel = app
            .world_mut()
            .spawn((SettingsPanel, Visibility::Visible))
            .id();

        app.world_mut()
            .spawn((SettingsBackButton, Button, Interaction::Pressed));

        app.update();

        let world = app.world();

        assert_eq!(
            *world.get::<Visibility>(pause_root).unwrap(),
            Visibility::Visible
        );

        assert_eq!(
            *world.get::<Visibility>(settings_panel).unwrap(),
            Visibility::Hidden
        );

        assert!(world.resource::<PauseMenuState>().open);
    }
}
