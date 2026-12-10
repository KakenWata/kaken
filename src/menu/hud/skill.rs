use bevy::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Component)]
pub enum SkillType {
    Attack,
    Guard,
    MagicA,
    MagicB,
}

impl SkillType {
    fn button_image_path(&self) -> &'static str {
        match self {
            SkillType::Attack => "hud/buttons/L_CLICK_BUTTON.png",
            SkillType::Guard => "hud/buttons/R_CLICK_BUTTON.png",
            SkillType::MagicA => "hud/buttons/Q_KEY_BUTTON.png",
            SkillType::MagicB => "hud/buttons/E_KEY_BUTTON.png",
        }
    }

    fn label_image_path(&self) -> &'static str {
        match self {
            SkillType::Attack => "hud/buttons/L_CLICK.png",
            SkillType::Guard => "hud/buttons/R_CLICK.png",
            SkillType::MagicA => "hud/buttons/Q_KEY.png",
            SkillType::MagicB => "hud/buttons/E_KEY.png",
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

#[derive(Component)]
pub(crate) struct SkillButtonIcon;

#[derive(Component)]
struct SkillButtonLabel;

#[derive(Component)]
pub struct SkillCooldownText;

/// コンボ数表示のラッパー（画面上部中央）。
#[derive(Component)]
pub(crate) struct ComboDisplayRoot;

/// 画面上部中央に出すコンボ数表示。
#[derive(Component)]
pub(crate) struct ComboDisplayText;

pub(crate) fn setup_skill_hud(mut commands: Commands, asset_server: Res<AssetServer>) {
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
                align_items: AlignItems::FlexEnd,
                column_gap: Val::Px(12.0),
                ..default()
            },))
                .with_children(|container| {
                    for skill_type in &[
                        SkillType::Attack,
                        SkillType::Guard,
                        SkillType::MagicA,
                        SkillType::MagicB,
                    ] {
                        spawn_skill_button(container, &asset_server, *skill_type);
                    }
                });
        });

    // コンボ数表示（上部中央）。ドラゴンHPバーの下に配置。
    commands
        .spawn((
            ComboDisplayRoot,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(180.0),
                width: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((
                ComboDisplayText,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(32.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                Node {
                    ..default()
                },
                Visibility::Hidden,
            ));
        });
}

fn spawn_skill_button(
    parent: &mut ChildSpawnerCommands,
    asset_server: &AssetServer,
    skill_type: SkillType,
) {
    let button_handle: Handle<Image> = asset_server.load(skill_type.button_image_path());
    let label_handle: Handle<Image> = asset_server.load(skill_type.label_image_path());

    parent
        .spawn((
            SkillButton { skill_type },
            Node {
                position_type: PositionType::Relative,
                width: Val::Px(72.0),
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                ..default()
            },
        ))
        .with_children(|btn| {
            btn.spawn((
                SkillButtonIcon,
                ImageNode::new(button_handle),
                Node {
                    width: Val::Px(64.0),
                    height: Val::Px(64.0),
                    ..default()
                },
            ));
            btn.spawn((
                SkillButtonLabel,
                ImageNode::new(label_handle),
                Node {
                    width: Val::Px(32.0),
                    height: Val::Px(32.0),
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
        });
}

pub(crate) fn skill_button_interaction(
    settings: Res<crate::menu::settings::GameSettings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    buttons: Query<(&SkillButton, &Children)>,
    mut icons: Query<&mut ImageNode, With<SkillButtonIcon>>,
    player_query: Query<&crate::gameplay::Character, With<crate::gameplay::Player>>,
) {
    let Ok(character) = player_query.single() else {
        return;
    };

    for (skill_button, children) in &buttons {
        let is_pressed = match skill_button.skill_type {
            SkillType::Attack => mouse.pressed(MouseButton::Left),
            SkillType::Guard => mouse.pressed(MouseButton::Right),
            SkillType::MagicA => keys.pressed(settings.key_bindings.skill_primary),
            SkillType::MagicB => keys.pressed(settings.key_bindings.skill_secondary),
        };

        // スキルがクールダウン中か確認
        let is_on_cooldown = match skill_button.skill_type {
            SkillType::Attack => character.attack_cooldown > 0.0,
            SkillType::Guard => character.guard_cooldown > 0.0,
            SkillType::MagicA => character.magic_a_cooldown > 0.0,
            SkillType::MagicB => character.magic_b_cooldown > 0.0,
        };

        for child in children.iter() {
            if let Ok(mut image_node) = icons.get_mut(child) {
                image_node.color = if is_on_cooldown {
                    Color::srgba(0.3, 0.3, 0.3, 0.5)
                } else if is_pressed {
                    Color::srgba(0.7, 0.85, 1.0, 1.0)
                } else {
                    Color::WHITE
                };
            }
        }
    }
}

pub(crate) fn cleanup_skill_hud(
    mut commands: Commands,
    roots: Query<
        Entity,
        Or<(
            With<SkillHudRoot>,
            With<SkillHudCamera>,
            With<ComboDisplayRoot>,
        )>,
    >,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

/// コンボ数とその段階の攻撃ダメージを HUD に表示する。
/// `combo_step` が有効な間だけ表示し、最大コンボ(3)では金色にして段階を区別する。
pub(crate) fn update_combo_display(
    player_query: Query<&crate::gameplay::Character, With<crate::gameplay::Player>>,
    mut display_query: Query<
        (&mut Text, &mut Visibility, &mut TextColor),
        With<ComboDisplayText>,
    >,
) {
    let Ok(character) = player_query.single() else {
        return;
    };

    let combo_active = character.combo_step > 0 && character.combo_timer > 0.0;
    for (mut text, mut visibility, mut color) in &mut display_query {
        if combo_active {
            let label = format!(
                "COMBO x{}  {}",
                character.combo_step,
                crate::gameplay::player::attack::combo_attack_damage(character.combo_step)
            );
            if text.0 != label {
                *text = Text::new(label);
            }
            let target_color = if character.combo_step >= 3 {
                Color::srgb(1.0, 0.8, 0.25)
            } else {
                Color::srgb(1.0, 1.0, 1.0)
            };
            if color.0 != target_color {
                color.0 = target_color;
            }
            if *visibility != Visibility::Visible {
                *visibility = Visibility::Visible;
            }
        } else {
            if !text.0.is_empty() {
                *text = Text::new("");
            }
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
        }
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
            SkillType::Guard => character.guard_cooldown,
            SkillType::MagicA => character.magic_a_cooldown,
            SkillType::MagicB => character.magic_b_cooldown,
        };

        for child in children.iter() {
            let Ok((mut text, mut visibility)) = cooldown_texts.get_mut(child) else {
                continue;
            };

            let (cooldown_text, cooldown_visibility) = if cooldown_value > 0.0 {
                (
                    format!("{:.1}s", cooldown_value.max(0.0)),
                    Visibility::Visible,
                )
            } else {
                (String::new(), Visibility::Hidden)
            };

            // 変更のない書き込みをスキップ：Text/Visibilityを毎フレーム
            // 変更するとUIテキストのレイアウトと描画抽出が毎フレーム再実行される。
            if text.0 != cooldown_text {
                *text = Text::new(cooldown_text);
            }
            if *visibility != cooldown_visibility {
                *visibility = cooldown_visibility;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_assets_follow_requested_hud_order() {
        let skills = [
            SkillType::Attack,
            SkillType::Guard,
            SkillType::MagicA,
            SkillType::MagicB,
        ];
        let button_images = skills.map(|skill| skill.button_image_path());
        let label_images = skills.map(|skill| skill.label_image_path());

        assert_eq!(
            button_images,
            [
                "hud/buttons/L_CLICK_BUTTON.png",
                "hud/buttons/R_CLICK_BUTTON.png",
                "hud/buttons/Q_KEY_BUTTON.png",
                "hud/buttons/E_KEY_BUTTON.png",
            ]
        );
        assert_eq!(
            label_images,
            [
                "hud/buttons/L_CLICK.png",
                "hud/buttons/R_CLICK.png",
                "hud/buttons/Q_KEY.png",
                "hud/buttons/E_KEY.png",
            ]
        );
    }
}
