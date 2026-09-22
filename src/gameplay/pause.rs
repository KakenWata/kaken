use bevy::app::AppExit;
use bevy::prelude::*;
use bevy_third_person_camera::ThirdPersonCamera;

use super::*;
use crate::UiFont;

pub(super) fn setup_pause_menu(mut commands: Commands, ui_font: Res<UiFont>) {
    commands
        .spawn((
            GameplayEntity,
            PauseMenuRoot,
            Visibility::Hidden,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        ))
        .with_child((
            Node {
                width: Val::Px(220.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(12.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            children![
                (
                    PauseResumeButton,
                    Button,
                    Node {
                        width: Val::Px(200.0),
                        height: Val::Px(50.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.2, 0.75, 0.4)),
                    children![(
                        Text::new("Resume"),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(26.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    )]
                ),
                (
                    PauseHomeButton,
                    Button,
                    Node {
                        width: Val::Px(200.0),
                        height: Val::Px(50.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.2, 0.4, 0.75)),
                    children![(
                        Text::new("Home"),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(26.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    )]
                ),
                (
                    PauseQuitButton,
                    Button,
                    Node {
                        width: Val::Px(200.0),
                        height: Val::Px(50.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.75, 0.2, 0.2)),
                    children![(
                        Text::new("Quit"),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(26.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    )]
                )
            ],
        ));
}

pub(super) fn cleanup_gameplay(
    mut commands: Commands,
    entities: Query<(Entity, Option<&ChildOf>), With<GameplayEntity>>,
    gameplay_parents: Query<(), With<GameplayEntity>>,
    mut pause_menu: ResMut<PauseMenuState>,
) {
    pause_menu.open = false;
    for (entity, parent) in &entities {
        // `despawn` already removes the descendants of an entity, so a gameplay
        // entity whose parent is also a gameplay entity must not be despawned a
        // second time (that logged "Entity despawned: ... is invalid").
        if let Some(parent) = parent {
            if gameplay_parents.contains(parent.parent()) {
                continue;
            }
        }
        commands.entity(entity).despawn();
    }
}

pub(super) fn toggle_pause_menu(
    keys: Res<ButtonInput<KeyCode>>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut menu_query: Query<&mut Visibility, With<PauseMenuRoot>>,
    mut camera_query: Query<&mut ThirdPersonCamera>,
) {
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }

    pause_menu.open = !pause_menu.open;

    if let Ok(mut visibility) = menu_query.single_mut() {
        *visibility = if pause_menu.open {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }

    // Update ThirdPersonCamera cursor lock state - this will handle cursor visibility and locking
    if let Ok(mut camera) = camera_query.single_mut() {
        camera.cursor_lock_active = !pause_menu.open;
    }
}

pub(super) fn pause_menu_buttons(
    mut pause_menu: ResMut<PauseMenuState>,
    mut button_query: Query<
        (
            &Interaction,
            &mut BackgroundColor,
            Option<&PauseResumeButton>,
            Option<&PauseHomeButton>,
            Option<&PauseQuitButton>,
        ),
        (
            Changed<Interaction>,
            Or<(With<PauseResumeButton>, With<PauseHomeButton>, With<PauseQuitButton>)>,
            With<Button>,
        ),
    >,
    mut menu_query: Query<&mut Visibility, With<PauseMenuRoot>>,
    mut camera_query: Query<&mut ThirdPersonCamera>,
    mut app_exit: MessageWriter<AppExit>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if !pause_menu.open {
        return;
    }

    for (interaction, mut color, resume, home, quit) in &mut button_query {
        match *interaction {
            Interaction::Pressed => {
                if resume.is_some() {
                    *color = BackgroundColor(Color::srgb(0.15, 0.55, 0.3));
                    // Close pause menu
                    pause_menu.open = false;
                    if let Ok(mut visibility) = menu_query.single_mut() {
                        *visibility = Visibility::Hidden;
                    }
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
