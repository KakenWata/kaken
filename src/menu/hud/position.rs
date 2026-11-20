use bevy::prelude::*;

use crate::gameplay::LocalPlayer;
use crate::menu::settings::GameSettings;

#[derive(Component)]
pub(crate) struct PositionOverlayRoot;

#[derive(Component)]
pub(crate) struct PositionOverlayText;

pub(crate) fn setup_position_overlay(mut commands: Commands, settings: Res<GameSettings>) {
    let visibility = if settings.show_player_position {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    commands
        .spawn((
            PositionOverlayRoot,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(48.0),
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
                PositionOverlayText,
                Text::new("Position: --"),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgba(0.85, 0.9, 0.95, 0.95)),
            ));
        });
}

pub(crate) fn sync_position_overlay_visibility(
    settings: Res<GameSettings>,
    mut query: Query<&mut Visibility, With<PositionOverlayRoot>>,
) {
    if !settings.is_changed() {
        return;
    }

    for mut visibility in &mut query {
        *visibility = if settings.show_player_position {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

pub(crate) fn update_position_overlay(
    settings: Res<GameSettings>,
    player_query: Query<&Transform, With<LocalPlayer>>,
    mut text_query: Query<&mut Text, With<PositionOverlayText>>,
) {
    if !settings.show_player_position {
        return;
    }

    let position_text = player_query
        .iter()
        .next()
        .map(|transform| {
            let position = transform.translation.floor();
            format!(
                "Position: {:.0}, {:.0}, {:.0}",
                position.x, position.y, position.z
            )
        })
        .unwrap_or_else(|| "Position: --".to_string());

    for mut text in &mut text_query {
        // Skip unchanged writes so the text is not re-laid-out every frame.
        if text.0 != position_text {
            **text = position_text.clone();
        }
    }
}
