use bevy::prelude::*;

use crate::menu::settings::GameSettings;

#[derive(Component)]
pub(crate) struct FpsUiCamera;

#[derive(Component)]
pub(crate) struct FpsOverlayRoot;

#[derive(Component)]
pub(crate) struct FpsOverlayText;

pub(crate) fn setup_fps_overlay(mut commands: Commands, settings: Res<GameSettings>) {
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

pub(crate) fn sync_fps_overlay_visibility(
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

pub(crate) fn update_fps_overlay(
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
