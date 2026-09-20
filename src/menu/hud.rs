use bevy::prelude::*;

use super::settings::GameSettings;
use crate::AppState;
use crate::gameplay::Character;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_fps_overlay)
            .add_systems(Update, (update_fps_overlay, sync_fps_overlay_visibility))
            .add_systems(OnEnter(AppState::InGame), setup_skill_hud)
            .add_systems(OnEnter(AppState::InGame), setup_hp_bars)
            .add_systems(
                Update,
                (
                    skill_button_interaction.run_if(in_state(AppState::InGame)),
                    update_skill_cooldown_display.run_if(in_state(AppState::InGame)),
                    update_hp_bars.run_if(in_state(AppState::InGame)),
                ),
            )
            .add_systems(OnExit(AppState::InGame), cleanup_skill_hud)
            .add_systems(OnExit(AppState::InGame), cleanup_hp_bars);
    }
}

// ============================================================================
// FPS Overlay
// ============================================================================

#[derive(Component)]
struct FpsUiCamera;

#[derive(Component)]
struct FpsOverlayRoot;

#[derive(Component)]
struct FpsOverlayText;

fn setup_fps_overlay(mut commands: Commands, settings: Res<GameSettings>) {
    let visibility = if settings.show_fps {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    commands.spawn((
        FpsUiCamera,
        Camera2d,
        Camera {
            order: 100,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));

    commands
        .spawn((
            FpsOverlayRoot,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                right: Val::Px(16.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            visibility,
            BorderColor::all(Color::srgba(0.35, 0.72, 0.95, 0.35)),
            BackgroundColor(Color::srgba(0.04, 0.05, 0.09, 0.75)),
            ZIndex(100),
        ))
        .with_children(|root| {
            root.spawn((
                FpsOverlayText,
                Text::new("FPS: --"),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgba(0.85, 0.9, 0.95, 0.95)),
            ));
        });
}

fn sync_fps_overlay_visibility(
    settings: Res<GameSettings>,
    mut query: Query<&mut Visibility, With<FpsOverlayRoot>>,
) {
    if !settings.is_changed() {
        return;
    }
    for mut visibility in &mut query {
        *visibility = if settings.show_fps {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

fn update_fps_overlay(
    settings: Res<GameSettings>,
    time: Res<Time>,
    mut query: Query<&mut Text, With<FpsOverlayText>>,
) {
    if !settings.show_fps {
        return;
    }

    let fps = 1.0 / time.delta_secs().max(f32::EPSILON);
    for mut text in &mut query {
        **text = format!("FPS: {fps:.0}");
    }
}

// ============================================================================
// Skill HUD
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Component)]
pub enum SkillType {
    Attack,
    MagicA,
    MagicB,
    Guard,
    Sprint,
}

impl SkillType {
    fn key_label(&self) -> &'static str {
        match self {
            SkillType::Attack => "L-Click",
            SkillType::MagicA => "Q",
            SkillType::MagicB => "E",
            SkillType::Guard => "R-Click",
            SkillType::Sprint => "Shift",
        }
    }

    fn icon_path(&self) -> &'static str {
        match self {
            SkillType::Attack => "hud/buttons/CLICK_LEFT.png",
            SkillType::MagicA => "hud/buttons/Q.png",
            SkillType::MagicB => "hud/buttons/E.png",
            SkillType::Guard => "hud/buttons/CLICK_RIGHT.png",
            SkillType::Sprint => "hud/buttons/SHIFT.png",
        }
    }

    fn icon_path_on(&self) -> &'static str {
        match self {
            SkillType::Attack => "hud/buttons/CLICK_LEFT_ON.png",
            SkillType::MagicA => "hud/buttons/Q_ON.png",
            SkillType::MagicB => "hud/buttons/E_ON.png",
            SkillType::Guard => "hud/buttons/CLICK_RIGHT_ON.png",
            SkillType::Sprint => "hud/buttons/SHIFT_ON.png",
        }
    }
}

#[derive(Component)]
pub struct SkillButton {
    pub skill_type: SkillType,
}

#[derive(Component)]
struct SkillHudRoot;

#[derive(Component)]
struct SkillHudCamera;

#[derive(Component, Clone)]
struct SkillButtonIcons {
    normal: Handle<Image>,
    active: Handle<Image>,
}

#[derive(Component)]
struct SkillButtonIcon;

#[derive(Component)]
struct SkillCooldownText;

fn setup_skill_hud(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn((
        SkillHudCamera,
        Camera2d,
        Camera {
            order: 50,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));

    commands
        .spawn((
            SkillHudRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::FlexEnd,
                padding: UiRect::new(Val::Px(0.0), Val::Px(20.0), Val::Px(0.0), Val::Px(24.0)),
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((Node {
                display: Display::Flex,
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                ..default()
            },))
                .with_children(|container| {
                    for skill_type in &[
                        SkillType::Attack,
                        SkillType::MagicA,
                        SkillType::MagicB,
                        SkillType::Guard,
                        SkillType::Sprint,
                    ] {
                        spawn_skill_button(container, &asset_server, *skill_type);
                    }
                });
        });
}

fn spawn_skill_button(
    parent: &mut ChildSpawnerCommands,
    asset_server: &AssetServer,
    skill_type: SkillType,
) {
    let normal_handle: Handle<Image> = asset_server.load(skill_type.icon_path());
    let active_handle: Handle<Image> = asset_server.load(skill_type.icon_path_on());

    parent
        .spawn((
            SkillButton { skill_type },
            Button,
            Node {
                position_type: PositionType::Relative,
                width: Val::Px(128.0),
                height: Val::Px(128.0),
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::Center,
                ..default()
            },
            SkillButtonIcons {
                normal: normal_handle.clone(),
                active: active_handle,
            },
        ))
        .with_children(|btn| {
            btn.spawn((
                SkillButtonIcon,
                ImageNode::new(normal_handle),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
            ));
            btn.spawn((
                SkillCooldownText,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(Color::srgba(1.0, 0.3, 0.3, 1.0)),
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(4.0),
                    left: Val::Px(4.0),
                    ..default()
                },
                Visibility::Hidden,
            ));
            btn.spawn((
                Text::new(skill_type.key_label()),
                TextFont {
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(Color::srgba(0.95, 0.95, 1.0, 0.9)),
                Node {
                    margin: UiRect::bottom(Val::Px(2.0)),
                    ..default()
                },
            ));
        });
}

// fn skill_button_interaction(
//     keys: Res<ButtonInput<KeyCode>>,
//     mouse: Res<ButtonInput<MouseButton>>,
//     buttons: Query<(&SkillButton, &SkillButtonIcons, &Children)>,
//     mut icons: Query<(&mut ImageNode, &mut Color), With<SkillButtonIcon>>,
//     player_query: Query<&crate::gameplay::Character, With<crate::gameplay::Player>>,
// ) {
//     let Ok(character) = player_query.single() else {
//         return;
//     };

//     for (skill_button, button_icons, children) in &buttons {
//         let is_pressed = match skill_button.skill_type {
//             SkillType::Attack => mouse.pressed(MouseButton::Left),
//             SkillType::MagicA => keys.pressed(KeyCode::KeyQ),
//             SkillType::MagicB => keys.pressed(KeyCode::KeyE),
//             SkillType::Guard => mouse.pressed(MouseButton::Right),
//             SkillType::Sprint => {
//                 keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight)
//             }
//         };

//         let is_just_pressed = match skill_button.skill_type {
//             SkillType::Attack => mouse.just_pressed(MouseButton::Left),
//             SkillType::MagicA => keys.just_pressed(KeyCode::KeyQ),
//             SkillType::MagicB => keys.just_pressed(KeyCode::KeyE),
//             SkillType::Guard => mouse.just_pressed(MouseButton::Right),
//             SkillType::Sprint => {
//                 keys.just_pressed(KeyCode::ShiftLeft) || keys.just_pressed(KeyCode::ShiftRight)
//             }
//         };

//         if is_just_pressed {
//             if matches!(
//                 skill_button.skill_type,
//                 SkillType::MagicA | SkillType::MagicB
//             ) {
//                 // TODO: Spawn homing sword action here if needed
//             }
//         }

//         // Check if skill is on cooldown
//         let is_on_cooldown = match skill_button.skill_type {
//             SkillType::Attack => character.attack_cooldown > 0.0,
//             SkillType::MagicA => character.magic_a_cooldown > 0.0,
//             SkillType::MagicB => character.magic_b_cooldown > 0.0,
//             SkillType::Guard => character.guard_cooldown > 0.0,
//             SkillType::Sprint => character.sprint_cooldown > 0.0,
//         };

// let show_active = is_pressed && !is_on_cooldown;

// let target = if show_active {
//     &button_icons.active
// } else {
//     &button_icons.normal
// };

// let target_color = if is_on_cooldown {
//     Color::srgba(0.3, 0.3, 0.3, 0.5)
// } else {
//     Color::WHITE
// };

//         for child in children.iter() {
//             if let Ok((mut image_node, mut color)) = icons.get_mut(child) {
//                 if image_node.image != *target {
//                     image_node.image = target.clone();
//                 }
//                 *color = target_color;
//             }
//         }
//     }
// }

fn skill_button_interaction(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    buttons: Query<(&SkillButton, &SkillButtonIcons, &Children)>,
    mut icons: Query<&mut ImageNode, With<SkillButtonIcon>>,
    player_query: Query<&crate::gameplay::Character, With<crate::gameplay::Player>>,
) {
    let Ok(character) = player_query.single() else {
        return;
    };

    for (skill_button, button_icons, children) in &buttons {
        let is_pressed = match skill_button.skill_type {
            SkillType::Attack => mouse.pressed(MouseButton::Left),
            SkillType::MagicA => keys.pressed(KeyCode::KeyQ),
            SkillType::MagicB => keys.pressed(KeyCode::KeyE),
            SkillType::Guard => mouse.pressed(MouseButton::Right),
            SkillType::Sprint => {
                keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight)
            }
        };

        let is_just_pressed = match skill_button.skill_type {
            SkillType::Attack => mouse.just_pressed(MouseButton::Left),
            SkillType::MagicA => keys.just_pressed(KeyCode::KeyQ),
            SkillType::MagicB => keys.just_pressed(KeyCode::KeyE),
            SkillType::Guard => mouse.just_pressed(MouseButton::Right),
            SkillType::Sprint => {
                keys.just_pressed(KeyCode::ShiftLeft) || keys.just_pressed(KeyCode::ShiftRight)
            }
        };

        if is_just_pressed {
            if matches!(
                skill_button.skill_type,
                SkillType::MagicA | SkillType::MagicB
            ) {
                // TODO: Spawn homing sword action here if needed
            }
        }

        // Check if skill is on cooldown
        let is_on_cooldown = match skill_button.skill_type {
            SkillType::Attack => character.attack_cooldown > 0.0,
            SkillType::MagicA => character.magic_a_cooldown > 0.0,
            SkillType::MagicB => character.magic_b_cooldown > 0.0,
            SkillType::Guard => character.guard_cooldown > 0.0,
            SkillType::Sprint => character.sprint_cooldown > 0.0,
        };

        let show_active = is_pressed && !is_on_cooldown;

        let target = if show_active {
            &button_icons.active
        } else {
            &button_icons.normal
        };

        for child in children.iter() {
            if let Ok(mut image_node) = icons.get_mut(child) {
                if image_node.image != *target {
                    image_node.image = target.clone();
                }

                image_node.color = if is_on_cooldown {
                    Color::srgba(0.3, 0.3, 0.3, 0.5)
                } else {
                    Color::WHITE
                };
            }
        }
    }
}

fn cleanup_skill_hud(
    mut commands: Commands,
    roots: Query<Entity, Or<(With<SkillHudRoot>, With<SkillHudCamera>)>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

fn update_skill_cooldown_display(
    settings: Res<GameSettings>,
    player_query: Query<&crate::gameplay::Character, With<crate::gameplay::Player>>,
    buttons: Query<(&SkillButton, &Children)>,
    mut cooldown_texts: Query<(&mut Text, &mut Visibility), With<SkillCooldownText>>,
) {
    let Ok(character) = player_query.single() else {
        return;
    };

    for (skill_button, children) in &buttons {
        let cooldown_value = match skill_button.skill_type {
            SkillType::Attack => character.attack_cooldown,
            SkillType::MagicA => character.magic_a_cooldown,
            SkillType::MagicB => character.magic_b_cooldown,
            SkillType::Guard => character.guard_cooldown,
            SkillType::Sprint => character.sprint_cooldown,
        };
    }
}

#[derive(Component)]
struct HpBarsCamera;

#[derive(Component)]
struct HpBarsRoot;

#[derive(Component)]
struct PlayerHpBar;

#[derive(Component)]
struct DragonHpBar;

#[derive(Component)]
struct HpBarImage;

fn setup_hp_bars(mut commands: Commands, asset_server: Res<AssetServer>) {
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
                    width: Val::Px(200.0),
                    height: Val::Px(30.0),
                    margin: UiRect::horizontal(Val::Auto),
                    ..default()
                },
                DragonHpBar,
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
                        DragonHpBar,
                    ));
                });
            });

            // Player HP Bar (bottom center)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(20.0),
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
        });
}

fn update_hp_bars(
    player_query: Query<&Character, With<crate::gameplay::Player>>,
    dragon_query: Query<&Character, (With<crate::gameplay::Dragon>, Without<crate::gameplay::Player>)>,
    mut hp_bars: ParamSet<(
        Query<&mut Node, (With<HpBarImage>, With<PlayerHpBar>)>,
        Query<&mut Node, (With<HpBarImage>, With<DragonHpBar>)>,
    )>,
) {
    // Update Player HP bar fill width
    if let Ok(player_character) = player_query.single() {
        if let Ok(mut player_node) = hp_bars.p0().single_mut() {
            let hp_ratio = player_character.hp as f32 / player_character.max_hp as f32;
            // Change width based on HP ratio (progress bar style)
            player_node.width = Val::Percent(hp_ratio * 100.0);
            println!("Player HP: {}/{}, ratio: {}", player_character.hp, player_character.max_hp, hp_ratio);
        }
    } else {
        println!("Player character not found!");
    }

    // Update Dragon HP bar fill width
    if let Ok(dragon_character) = dragon_query.single() {
        if let Ok(mut dragon_node) = hp_bars.p1().single_mut() {
            let hp_ratio = dragon_character.hp as f32 / dragon_character.max_hp as f32;
            // Change width based on HP ratio (progress bar style)
            dragon_node.width = Val::Percent(hp_ratio * 100.0);
            println!("Dragon HP: {}/{}, ratio: {}", dragon_character.hp, dragon_character.max_hp, hp_ratio);
        }
    } else {
        println!("Dragon character not found!");
    }
}

fn hp_to_color(hp_ratio: f32) -> Color {
    // Color gradient from green (full HP) to red (low HP)
    let ratio = hp_ratio.clamp(0.0, 1.0);
    
    if ratio > 0.5 {
        // Green to yellow
        let t = (ratio - 0.5) * 2.0; // 0.0 to 1.0
        Color::srgb(1.0 - t, 1.0, 0.0)
    } else {
        // Yellow to red
        let t = ratio * 2.0; // 0.0 to 1.0
        Color::srgb(1.0, t, 0.0)
    }
}

fn cleanup_hp_bars(
    mut commands: Commands,
    roots: Query<Entity, Or<(With<HpBarsRoot>, With<HpBarsCamera>)>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
