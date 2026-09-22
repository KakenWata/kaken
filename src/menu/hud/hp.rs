use bevy::prelude::*;

use crate::UiFont;
use crate::gameplay::Character;

#[derive(Component)]
pub(crate) struct HpBarsCamera;

#[derive(Component)]
pub(crate) struct HpBarsRoot;

#[derive(Component)]
pub(crate) struct PlayerHpBar;

#[derive(Component)]
pub(crate) struct PlayerMpBar;

#[derive(Component)]
pub(crate) struct DragonHpBar;

#[derive(Component)]
pub(crate) struct DragonBossName;

#[derive(Component)]
pub(crate) struct HpBarImage;

fn hp_to_color(hp_ratio: f32) -> Color {
    let ratio = hp_ratio.clamp(0.0, 1.0);
    if ratio > 0.5 {
        let t = (ratio - 0.5) * 2.0;
        Color::srgb(1.0 - t, 1.0, 0.0)
    } else {
        let t = ratio * 2.0;
        Color::srgb(1.0, t, 0.0)
    }
}

pub(crate) fn setup_hp_bars(mut commands: Commands, ui_font: Res<UiFont>) {
    commands.spawn((
        HpBarsCamera,
        Camera2d,
        Camera {
            order: 60,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));

    commands
        .spawn((
            HpBarsRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                padding: UiRect::new(Val::Px(20.0), Val::Px(20.0), Val::Px(20.0), Val::Px(20.0)),
                ..default()
            },
        ))
        .with_children(|root| {
            // Dragon HP Bar (top center)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(20.0),
                    left: Val::Auto,
                    right: Val::Auto,
                    width: Val::Px(300.0),
                    height: Val::Px(50.0),
                    margin: UiRect::horizontal(Val::Auto),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(5.0),
                    ..default()
                },
                DragonHpBar,
            ))
            .with_children(|bar| {
                // Boss name and phase
                bar.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    children![(
                        Text::new("DRAGON - Phase 1"),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(14.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                        DragonBossName,
                    )],
                ));

                // HP bar container
                bar.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(20.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(Color::WHITE),
                    BackgroundColor(Color::srgb(0.3, 0.0, 0.0)),
                ))
                .with_children(|bg| {
                    // HP fill (width changes based on HP - represents remaining HP)
                    bg.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.0, 1.0, 0.0)),
                        HpBarImage,
                        DragonHpBar,
                    ));
                });
            });

            // Player HP Bar (bottom center)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(50.0),
                    left: Val::Auto,
                    right: Val::Auto,
                    width: Val::Px(200.0),
                    height: Val::Px(30.0),
                    margin: UiRect::horizontal(Val::Auto),
                    ..default()
                },
                PlayerHpBar,
            ))
            .with_children(|bar| {
                // Red background (full width - represents damage)
                bar.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(Color::WHITE),
                    BackgroundColor(Color::srgb(1.0, 0.0, 0.0)),
                ))
                .with_children(|bg| {
                    // Green fill (width changes based on HP - represents remaining HP)
                    bg.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.0, 1.0, 0.0)),
                        HpBarImage,
                        PlayerHpBar,
                    ));
                });
            });

            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(20.0),
                    left: Val::Auto,
                    right: Val::Auto,
                    width: Val::Px(200.0),
                    height: Val::Px(12.0),
                    margin: UiRect::horizontal(Val::Auto),
                    ..default()
                },
                PlayerMpBar,
            ))
            .with_children(|bar| {
                bar.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(Color::WHITE),
                    BackgroundColor(Color::srgb(0.02, 0.05, 0.16)),
                ))
                .with_children(|bg| {
                    bg.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.15, 0.45, 1.0)),
                        HpBarImage,
                        PlayerMpBar,
                    ));
                });
            });
        });
}

pub(crate) fn update_hp_bars(
    player_query: Query<&Character, With<crate::gameplay::Player>>,
    dragon_query: Query<
        &Character,
        (
            With<crate::gameplay::Dragon>,
            Without<crate::gameplay::Player>,
        ),
    >,
    mut boss_name_query: Query<&mut Text, With<DragonBossName>>,
    mut dragon_bar_colors: Query<&mut BackgroundColor, (With<HpBarImage>, With<DragonHpBar>)>,
    mut hp_bars: ParamSet<(
        Query<&mut Node, (With<HpBarImage>, With<PlayerHpBar>)>,
        Query<&mut Node, (With<HpBarImage>, With<DragonHpBar>)>,
        Query<&mut Node, (With<HpBarImage>, With<PlayerMpBar>)>,
    )>,
) {
    // Update Player HP bar fill width
    if let Ok(player_character) = player_query.single() {
        if let Ok(mut player_node) = hp_bars.p0().single_mut() {
            let hp_ratio = player_character.hp as f32 / player_character.max_hp as f32;
            // Change width based on HP ratio (progress bar style)
            player_node.width = Val::Percent(hp_ratio * 100.0);
        }
        if let Ok(mut mp_node) = hp_bars.p2().single_mut() {
            let mp_ratio = if player_character.max_mp > 0 {
                player_character.mp as f32 / player_character.max_mp as f32
            } else {
                0.0
            };
            mp_node.width = Val::Percent(mp_ratio.clamp(0.0, 1.0) * 100.0);
        }
    }

    // Update Dragon HP bar fill width
    if let Ok(dragon_character) = dragon_query.single() {
        if let Ok(mut dragon_node) = hp_bars.p1().single_mut() {
            let hp_ratio = dragon_character.hp as f32 / dragon_character.max_hp as f32;
            // Change width based on HP ratio (progress bar style)
            dragon_node.width = Val::Percent(hp_ratio * 100.0);
            if let Ok(mut color) = dragon_bar_colors.single_mut() {
                color.0 = hp_to_color(hp_ratio);
            }
        }

        // Update boss name with phase information (simplified for now)
        if let Ok(mut boss_name) = boss_name_query.single_mut() {
            let hp_ratio = dragon_character.hp as f32 / dragon_character.max_hp as f32;
            let phase = if hp_ratio > 0.5 {
                1
            } else if hp_ratio > 0.25 {
                2
            } else {
                3
            };
            boss_name.0 = format!("DRAGON - Phase {}", phase);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::hp_to_color;
    use bevy::prelude::Color;

    #[test]
    fn dragon_hp_color_transitions_green_yellow_red() {
        assert_eq!(hp_to_color(1.0), Color::srgb(0.0, 1.0, 0.0));
        assert_eq!(hp_to_color(0.5), Color::srgb(1.0, 1.0, 0.0));
        assert_eq!(hp_to_color(0.0), Color::srgb(1.0, 0.0, 0.0));
    }
}

pub(crate) fn cleanup_hp_bars(
    mut commands: Commands,
    roots: Query<Entity, Or<(With<HpBarsRoot>, With<HpBarsCamera>)>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
