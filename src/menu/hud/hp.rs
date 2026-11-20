use bevy::prelude::*;

use crate::UiFont;
use crate::gameplay::Character;

const HP_BAR_SCALE: f32 = 0.6;
const DRAGON_HP_BAR_WIDTH: f32 = 552.0 * HP_BAR_SCALE;
const DRAGON_HP_BAR_HEIGHT: f32 = 82.0 * HP_BAR_SCALE;
const PLAYER_HP_BAR_WIDTH: f32 = 600.0 * HP_BAR_SCALE;
const PLAYER_HP_BAR_HEIGHT: f32 = 40.0 * HP_BAR_SCALE;

#[derive(Component)]
pub(crate) struct HpBarsCamera;

#[derive(Component)]
pub(crate) struct HpBarsRoot;

#[derive(Component)]
pub(crate) struct PlayerHpBar;

#[derive(Component)]
pub(crate) struct DragonHpBar;

#[derive(Component)]
pub(crate) struct DragonBossName;

#[derive(Component)]
pub(crate) struct HpBarImage;

#[derive(Component)]
pub(crate) struct HpBarFillClip;

pub(crate) fn setup_hp_bars(
    mut commands: Commands,
    _ui_font: Res<UiFont>,
    asset_server: Res<AssetServer>,
) {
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
            // Dragon HP bar (top center).
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(20.0 * HP_BAR_SCALE),
                    left: Val::Auto,
                    right: Val::Auto,
                    width: Val::Px(DRAGON_HP_BAR_WIDTH),
                    height: Val::Px(150.0 * HP_BAR_SCALE),
                    margin: UiRect::horizontal(Val::Auto),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(15.0 * HP_BAR_SCALE),
                    ..default()
                },
                DragonHpBar,
            ))
            .with_children(|bar| {
                // Same mechanism as the player bar:
                // darkened copy of the same PNG -> clipped original-color fill -> frame.
                bar.spawn((Node {
                    width: Val::Px(DRAGON_HP_BAR_WIDTH),
                    height: Val::Px(DRAGON_HP_BAR_HEIGHT),
                    position_type: PositionType::Relative,
                    overflow: Overflow::clip(),
                    ..default()
                },))
                    .with_children(|container| {
                        // Darkened image for the part where HP has been lost.
                        // Keep the image dimensions identical to the fill image.
                        container.spawn((
                            ImageNode::new(asset_server.load("hud/DRAGON_HP_BAR.png"))
                                .with_color(Color::srgb(0.18, 0.0, 0.0)),
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                position_type: PositionType::Absolute,
                                left: Val::Px(0.0),
                                top: Val::Px(0.0),
                                ..default()
                            },
                            DragonHpBar,
                        ));

                        // Stretch the image to the HP-sized node, anchored at the
                        // frame's left edge so the bar shortens toward the right.
                        container.spawn((
                            ImageNode::new(asset_server.load("hud/DRAGON_HP_BAR.png"))
                                .with_mode(NodeImageMode::Stretch),
                            Node {
                                width: Val::Px(DRAGON_HP_BAR_WIDTH),
                                height: Val::Px(DRAGON_HP_BAR_HEIGHT),
                                position_type: PositionType::Absolute,
                                left: Val::Px(0.0),
                                top: Val::Px(0.0),
                                ..default()
                            },
                            HpBarImage,
                            DragonHpBar,
                        ));

                        // The frame uses exactly the same bounds as the fill.
                        container.spawn((
                            ImageNode::new(asset_server.load("hud/DRAGON_HP_BAR_BOADER.png")),
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                position_type: PositionType::Absolute,
                                left: Val::Px(0.0),
                                top: Val::Px(0.0),
                                ..default()
                            },
                        ));
                    });
            });

            // Player HP bar (bottom center).
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(150.0 * HP_BAR_SCALE),
                    left: Val::Auto,
                    right: Val::Auto,
                    width: Val::Px(PLAYER_HP_BAR_WIDTH),
                    height: Val::Px(PLAYER_HP_BAR_HEIGHT),
                    margin: UiRect::horizontal(Val::Auto),
                    ..default()
                },
                PlayerHpBar,
            ))
            .with_children(|bar| {
                bar.spawn((Node {
                    width: Val::Px(PLAYER_HP_BAR_WIDTH),
                    height: Val::Px(PLAYER_HP_BAR_HEIGHT),
                    position_type: PositionType::Relative,
                    overflow: Overflow::clip(),
                    ..default()
                },))
                    .with_children(|container| {
                        // Darkened copy behind the fill. Because it uses the same PNG,
                        // transparent pixels stay transparent. The original-color fill
                        // is drawn above it, so the remaining HP keeps its original color.
                        container.spawn((
                            ImageNode::new(asset_server.load("hud/HP_BAR.png"))
                                .with_color(Color::srgb(0.18, 0.0, 0.0)),
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                position_type: PositionType::Absolute,
                                left: Val::Px(0.0),
                                top: Val::Px(0.0),
                                ..default()
                            },
                            PlayerHpBar,
                        ));

                        // Fill clip and source image use the full container size.
                        container
                            .spawn((
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Percent(100.0),
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(0.0),
                                    top: Val::Px(0.0),
                                    overflow: Overflow::clip(),
                                    ..default()
                                },
                                HpBarFillClip,
                                PlayerHpBar,
                            ))
                            .with_children(|clip| {
                                clip.spawn((
                                    ImageNode::new(asset_server.load("hud/HP_BAR.png")),
                                    Node {
                                        // Keep the texture at the full bar size; only the
                                        // parent clip window changes with current HP.
                                        width: Val::Px(PLAYER_HP_BAR_WIDTH),
                                        height: Val::Px(PLAYER_HP_BAR_HEIGHT),
                                        position_type: PositionType::Absolute,
                                        left: Val::Px(0.0),
                                        top: Val::Px(0.0),
                                        ..default()
                                    },
                                    HpBarImage,
                                    PlayerHpBar,
                                ));
                            });

                        // The frame uses exactly the same bounds as the fill.
                        container.spawn((
                            ImageNode::new(asset_server.load("hud/HP_BAR_BOADER.png")),
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                position_type: PositionType::Absolute,
                                left: Val::Px(0.0),
                                top: Val::Px(0.0),
                                ..default()
                            },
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
    mut bar_nodes: ParamSet<(
        Query<&mut Node, (With<HpBarFillClip>, With<PlayerHpBar>)>,
        Query<&mut Node, (With<HpBarImage>, With<DragonHpBar>)>,
    )>,
) {
    if let Ok(character) = player_query.single() {
        let hp_ratio = health_ratio(character);
        let width = Val::Percent(hp_ratio * 100.0);
        if let Ok(mut clip_node) = bar_nodes.p0().single_mut() {
            // Avoid marking the node dirty when the value is unchanged.
            if clip_node.width != width {
                clip_node.width = width;
            }
        }
    }

    if let Some(character) = dragon_query.iter().next() {
        let hp_ratio = health_ratio(character);
        let width = dragon_fill_width(hp_ratio);
        if let Ok(mut clip_node) = bar_nodes.p1().single_mut() {
            if clip_node.width != width {
                clip_node.width = width;
            }
        }

        if let Ok(mut boss_name) = boss_name_query.single_mut() {
            let phase = if hp_ratio > 0.5 {
                1
            } else if hp_ratio > 0.25 {
                2
            } else {
                3
            };
            let label = format!("DRAGON - Phase {phase}");
            if boss_name.0 != label {
                boss_name.0 = label;
            }
        }
    }
}

fn health_ratio(character: &Character) -> f32 {
    if character.max_hp > 0 {
        (character.hp as f32 / character.max_hp as f32).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn dragon_fill_width(hp_ratio: f32) -> Val {
    Val::Px(DRAGON_HP_BAR_WIDTH * hp_ratio.clamp(0.0, 1.0))
}

pub(crate) fn cleanup_hp_bars(
    mut commands: Commands,
    roots: Query<Entity, Or<(With<HpBarsRoot>, With<HpBarsCamera>)>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gameplay::character::damage::Team;

    fn character_with_hp(hp: i32, max_hp: i32) -> Character {
        Character::new(hp, max_hp, 0, 0, 0, Vec3::ONE, Team::Enemy)
    }

    #[test]
    fn health_ratio_tracks_current_hp_and_clamps_invalid_values() {
        assert_eq!(health_ratio(&character_with_hp(1000, 1000)), 1.0);
        assert_eq!(health_ratio(&character_with_hp(500, 1000)), 0.5);
        assert_eq!(health_ratio(&character_with_hp(0, 1000)), 0.0);
        assert_eq!(health_ratio(&character_with_hp(1200, 1000)), 1.0);
        assert_eq!(health_ratio(&character_with_hp(100, 0)), 0.0);
        let Val::Px(width) = dragon_fill_width(health_ratio(&character_with_hp(850, 1000))) else {
            panic!("dragon fill width should be pixel-based");
        };
        assert!((width - DRAGON_HP_BAR_WIDTH * 0.85).abs() < 0.001);
    }
}
