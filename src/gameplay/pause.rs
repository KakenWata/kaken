use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use super::*;
use crate::UiFont;

// パーズUI（表示切り替え/入力処理）と、ゲーム終了時の後始末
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
    entities: Query<Entity, With<GameplayEntity>>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut windows: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    pause_menu.open = false;
    if let Ok(mut cursor) = windows.single_mut() {
        cursor.visible = true;
        cursor.grab_mode = CursorGrabMode::None;
    }
    for entity in &entities {
        commands.entity(entity).despawn();
    }
}

pub(super) fn grab_cursor_on_start(
    mut windows: Query<&mut CursorOptions, With<PrimaryWindow>>,
    pause_menu: Res<PauseMenuState>,
    mut done: Local<bool>,
) {
    if *done || pause_menu.open {
        return;
    }
    if let Ok(mut cursor_options) = windows.single_mut() {
        cursor_options.visible = false;
        cursor_options.grab_mode = CursorGrabMode::Locked;
        *done = true;
    }
}

pub(super) fn toggle_pause_menu(
    keys: Res<ButtonInput<KeyCode>>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut menu_query: Query<&mut Visibility, With<PauseMenuRoot>>,
    mut cursor_query: Query<&mut CursorOptions, With<PrimaryWindow>>,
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

    if let Ok(mut cursor_options) = cursor_query.single_mut() {
        if pause_menu.open {
            cursor_options.visible = true;
            cursor_options.grab_mode = CursorGrabMode::None;
        } else {
            cursor_options.visible = false;
            cursor_options.grab_mode = CursorGrabMode::Locked;
        }
    }
}

pub(super) fn pause_menu_buttons(
    pause_menu: Res<PauseMenuState>,
    mut button_query: Query<
        (
            &Interaction,
            &mut BackgroundColor,
            Option<&PauseHomeButton>,
            Option<&PauseQuitButton>,
        ),
        (
            Changed<Interaction>,
            Or<(With<PauseHomeButton>, With<PauseQuitButton>)>,
            With<Button>,
        ),
    >,
    mut app_exit: MessageWriter<AppExit>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    // パーズ中のみ操作を受け付ける
    if !pause_menu.open {
        return;
    }

    for (interaction, mut color, home, quit) in &mut button_query {
        match *interaction {
            Interaction::Pressed => {
                if home.is_some() {
                    *color = BackgroundColor(Color::srgb(0.15, 0.3, 0.55));
                    next_state.set(AppState::StartMenu);
                } else if quit.is_some() {
                    *color = BackgroundColor(Color::srgb(0.55, 0.15, 0.15));
                    app_exit.write(AppExit::Success);
                }
            }
            Interaction::Hovered => {
                if home.is_some() {
                    *color = BackgroundColor(Color::srgb(0.3, 0.5, 0.85));
                } else if quit.is_some() {
                    *color = BackgroundColor(Color::srgb(0.85, 0.25, 0.25));
                }
            }
            Interaction::None => {
                if home.is_some() {
                    *color = BackgroundColor(Color::srgb(0.2, 0.4, 0.75));
                } else if quit.is_some() {
                    *color = BackgroundColor(Color::srgb(0.75, 0.2, 0.2));
                }
            }
        }
    }
}
