use bevy::prelude::*;

use crate::menu::settings::GameSettings;

#[derive(Component)]
pub(crate) struct FpsUiCamera;

#[derive(Component)]
pub(crate) struct FpsOverlayRoot;

#[derive(Component)]
pub(crate) struct FpsOverlayText;

const FPS_AVERAGE_INTERVAL_SECONDS: f32 = 1.0;

#[derive(Default)]
pub(crate) struct FpsSampleAccumulator {
    elapsed_seconds: f32,
    frame_count: u32,
}

impl FpsSampleAccumulator {
    fn add_frame(&mut self, delta_seconds: f32) -> Option<f32> {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return None;
        }

        self.elapsed_seconds += delta_seconds;
        self.frame_count += 1;
        if self.elapsed_seconds + 1e-5 < FPS_AVERAGE_INTERVAL_SECONDS {
            return None;
        }

        let average_fps = self.frame_count as f32 / self.elapsed_seconds;
        self.elapsed_seconds = 0.0;
        self.frame_count = 0;
        Some(average_fps)
    }
}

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
    mut samples: Local<FpsSampleAccumulator>,
) {
    let Some(fps) = samples.add_frame(time.delta_secs()) else {
        return;
    };

    if !settings.show_fps {
        return;
    }

    for mut text in &mut query {
        **text = format!("FPS: {fps:.0} (1s avg)");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fps_is_averaged_for_one_second_before_reporting() {
        let mut samples = FpsSampleAccumulator::default();
        for _ in 0..59 {
            assert!(samples.add_frame(1.0 / 60.0).is_none());
        }

        let fps = samples.add_frame(1.0 / 60.0).unwrap();
        assert!((fps - 60.0).abs() < 0.01);
    }

    #[test]
    fn invalid_frame_durations_do_not_affect_average() {
        let mut samples = FpsSampleAccumulator::default();
        assert!(samples.add_frame(0.0).is_none());
        assert!(samples.add_frame(f32::NAN).is_none());
        assert!(samples.add_frame(-0.1).is_none());

        for _ in 0..60 {
            samples.add_frame(1.0 / 60.0);
        }
        assert_eq!(samples.frame_count, 0);
    }
}
