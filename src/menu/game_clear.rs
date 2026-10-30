use crate::{AppState, UiFont};
use bevy::prelude::*;

pub struct GameClearPlugin;

impl Plugin for GameClearPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::GameClear), setup_game_clear_screen)
            .add_systems(
                Update,
                handle_game_clear_input.run_if(in_state(AppState::GameClear)),
            )
            .add_systems(OnExit(AppState::GameClear), cleanup_game_clear_screen);
    }
}

#[derive(Component)]
struct GameClearScreenRoot;

#[derive(Component)]
struct GameClearText;

fn setup_game_clear_screen(mut commands: Commands, ui_font: Res<UiFont>) {
    commands.spawn((GameClearScreenRoot, Camera2d::default()));

    const ACCENT: Color = Color::srgb(0.35, 0.72, 0.95);
    const PANEL_BG: Color = Color::srgba(0.04, 0.05, 0.09, 0.82);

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
                    BorderColor::all(Color::srgba(0.35, 0.72, 0.95, 0.35)),
                    BackgroundColor(PANEL_BG),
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

                    panel.spawn((
                        Node {
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        children![(
                            Text::new("Press ESC to return to title"),
                            TextFont {
                                font: FontSource::Handle(ui_font.0.clone()),
                                font_size: FontSize::Px(18.0),
                                ..default()
                            },
                            TextColor(Color::WHITE),
                            GameClearText,
                        )],
                    ));
                });
        });
}

fn handle_game_clear_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if keyboard.just_pressed(KeyCode::Escape) {
        next_state.set(AppState::StartMenu);
    }
}

fn cleanup_game_clear_screen(
    mut commands: Commands,
    roots: Query<Entity, With<GameClearScreenRoot>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
