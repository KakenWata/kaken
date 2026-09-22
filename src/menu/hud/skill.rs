use bevy::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Component)]
pub enum SkillType {
    Attack,
    MagicA,
    MagicB,
    Guard,
    Sprint,
}

impl SkillType {
    fn key_label_for_settings(&self, settings: &crate::menu::settings::GameSettings) -> String {
        match self {
            SkillType::Attack => "L-Click".to_string(),
            SkillType::MagicA => {
                crate::menu::settings::key_code_display_name(settings.key_bindings.skill_primary)
            }
            SkillType::MagicB => {
                crate::menu::settings::key_code_display_name(settings.key_bindings.skill_secondary)
            }
            SkillType::Guard => "R-Click".to_string(),
            SkillType::Sprint => "Shift".to_string(),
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
pub(crate) struct SkillHudRoot;

#[derive(Component)]
pub(crate) struct SkillHudCamera;

#[derive(Component, Clone)]
pub(crate) struct SkillButtonIcons {
    normal: Handle<Image>,
    active: Handle<Image>,
}

#[derive(Component)]
pub(crate) struct SkillButtonIcon;

#[derive(Component)]
pub struct SkillCooldownText;

pub(crate) fn setup_skill_hud(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    settings: Res<crate::menu::settings::GameSettings>,
) {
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
                        spawn_skill_button(container, &asset_server, &settings, *skill_type);
                    }
                });
        });
}

fn spawn_skill_button(
    parent: &mut ChildSpawnerCommands,
    asset_server: &AssetServer,
    settings: &crate::menu::settings::GameSettings,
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
                Text::new(skill_type.key_label_for_settings(settings)),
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

pub(crate) fn skill_button_interaction(
    settings: Res<crate::menu::settings::GameSettings>,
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
            SkillType::MagicA => keys.pressed(settings.key_bindings.skill_primary),
            SkillType::MagicB => keys.pressed(settings.key_bindings.skill_secondary),
            SkillType::Guard => mouse.pressed(MouseButton::Right),
            SkillType::Sprint => {
                keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight)
            }
        };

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

pub(crate) fn cleanup_skill_hud(
    mut commands: Commands,
    roots: Query<Entity, Or<(With<SkillHudRoot>, With<SkillHudCamera>)>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

pub(crate) fn update_skill_cooldown_display(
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

        for child in children.iter() {
            let Ok((mut text, mut visibility)) = cooldown_texts.get_mut(child) else {
                continue;
            };

            if cooldown_value > 0.0 {
                *text = Text::new(format!("{:.1}s", cooldown_value.max(0.0)));
                *visibility = Visibility::Visible;
            } else {
                *text = Text::new("");
                *visibility = Visibility::Hidden;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::settings::GameSettings;

    #[test]
    fn skill_key_labels_follow_settings() {
        let settings = GameSettings::default();

        assert_eq!(SkillType::MagicA.key_label_for_settings(&settings), "Q");
        assert_eq!(SkillType::MagicB.key_label_for_settings(&settings), "E");
    }
}
