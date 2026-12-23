use bevy::prelude::*;
use std::collections::VecDeque;

use super::debug_column::DebugOverlayColumn;
use crate::menu::settings::GameSettings;

#[derive(Component)]
pub(crate) struct FpsUiCamera;

#[derive(Component)]
pub(crate) struct FpsOverlayRoot;

#[derive(Component)]
pub(crate) struct FpsOverlayText;

#[derive(Component)]
pub(crate) struct FpsGraphRoot;

#[derive(Component)]
pub(crate) struct FpsGraphBar;

/// FPS グラフのバーエンティティ。Startup で生成時に収集する。
#[derive(Resource)]
pub(crate) struct FpsGraphBars(Vec<Entity>);

const FPS_AVERAGE_INTERVAL_SECONDS: f32 = 1.0;
const FPS_GRAPH_BARS: usize = 64;
const FPS_GRAPH_HEIGHT_PX: f32 = 36.0;
const FPS_GRAPH_MAX_FPS: f32 = 144.0;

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

pub(crate) fn setup_fps_overlay(
    mut commands: Commands,
    settings: Res<GameSettings>,
    columns: Query<Entity, With<DebugOverlayColumn>>,
) {
    let root_visibility = if settings.show_fps || settings.show_fps_graph {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let text_visibility = if settings.show_fps {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let graph_visibility = if settings.show_fps_graph {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    #[allow(unused_mut, unused_variables)]
    let mut camera = commands.spawn((
        FpsUiCamera,
        Camera2d,
        Camera {
            order: 100,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));
    // bevy_egui のプライマリコンテキストはこの永続カメラに装着する。
    // ゲーム/メニューのカメラは状態遷移で破棄されるため、
    // そこに付けると egui が一度きりで死ぬ。
    #[cfg(feature = "inspector")]
    camera.insert((
        bevy_inspector_egui::bevy_egui::EguiContext::default(),
        bevy_inspector_egui::bevy_egui::PrimaryEguiContext,
    ));

    // 右上カラムがあれば子にして縦積みに参加させる。
    // カラムが無い場合（単体テスト等）は従来通り右上に絶対配置する。
    let in_column = columns.single().is_ok();
    let mut bar_entities = Vec::with_capacity(FPS_GRAPH_BARS);
    let root_id = {
        let mut root = commands.spawn((
            FpsOverlayRoot,
            Node {
                position_type: if in_column {
                    PositionType::Relative
                } else {
                    PositionType::Absolute
                },
                top: if in_column { Val::Auto } else { Val::Px(12.0) },
                right: if in_column { Val::Auto } else { Val::Px(16.0) },
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            root_visibility,
            BorderColor::all(Color::srgba(0.35, 0.72, 0.95, 0.35)),
            BackgroundColor(Color::srgba(0.04, 0.05, 0.09, 0.75)),
            ZIndex(100),
        ));
        root.with_children(|root| {
            root.spawn((
                FpsOverlayText,
                text_visibility,
                Text::new("FPS: --"),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgba(0.85, 0.9, 0.95, 0.95)),
            ));
            root.spawn((
                FpsGraphRoot,
                graph_visibility,
                Node {
                    margin: UiRect::top(Val::Px(4.0)),
                    width: Val::Px((FPS_GRAPH_BARS * 4) as f32),
                    height: Val::Px(FPS_GRAPH_HEIGHT_PX),
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(1.0),
                    align_items: AlignItems::FlexEnd,
                    ..default()
                },
            ))
            .with_children(|graph| {
                for _ in 0..FPS_GRAPH_BARS {
                    bar_entities.push(
                        graph
                            .spawn((
                                FpsGraphBar,
                                Node {
                                    width: Val::Px(3.0),
                                    height: Val::Px(0.0),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.2, 0.9, 0.4, 0.8)),
                            ))
                            .id(),
                    );
                }
            });
        });
        root.id()
    };
    if let Ok(column) = columns.single() {
        commands.entity(root_id).insert(ChildOf(column));
    }
    commands.insert_resource(FpsGraphBars(bar_entities));
}

pub(crate) fn sync_fps_overlay_visibility(
    settings: Res<GameSettings>,
    mut root_query: Query<
        &mut Visibility,
        (
            With<FpsOverlayRoot>,
            Without<FpsOverlayText>,
            Without<FpsGraphRoot>,
        ),
    >,
    mut text_query: Query<
        &mut Visibility,
        (
            With<FpsOverlayText>,
            Without<FpsOverlayRoot>,
            Without<FpsGraphRoot>,
        ),
    >,
    mut graph_query: Query<
        &mut Visibility,
        (
            With<FpsGraphRoot>,
            Without<FpsOverlayRoot>,
            Without<FpsOverlayText>,
        ),
    >,
) {
    if !settings.is_changed() {
        return;
    }
    for mut visibility in &mut root_query {
        *visibility = if settings.show_fps || settings.show_fps_graph {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for mut visibility in &mut text_query {
        *visibility = if settings.show_fps {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for mut visibility in &mut graph_query {
        *visibility = if settings.show_fps_graph {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// 直近フレームの瞬間FPSをバーグラフとして描画する。
/// 左が古く右が新しい。`show_fps_graph` が Off の間は履歴を捨てる。
pub(crate) fn update_fps_graph(
    settings: Res<GameSettings>,
    time: Res<Time>,
    bars: Res<FpsGraphBars>,
    mut history: Local<VecDeque<f32>>,
    mut bar_query: Query<(&mut Node, &mut BackgroundColor)>,
) {
    if !settings.show_fps_graph {
        history.clear();
        return;
    }

    let delta = time.delta_secs();
    if delta.is_finite() && delta > 0.0 {
        history.push_back((1.0 / delta).min(FPS_GRAPH_MAX_FPS));
        while history.len() > FPS_GRAPH_BARS {
            history.pop_front();
        }
    }

    let bar_count = bars.0.len();
    for (index, entity) in bars.0.iter().enumerate() {
        let Ok((mut node, mut color)) = bar_query.get_mut(*entity) else {
            continue;
        };
        // 左端が最古、右端が最新になるよう履歴を逆順に割り当てる。
        let sample_index = history.len().saturating_sub(bar_count - index);
        let fps = history.get(sample_index).copied().unwrap_or(0.0);
        let ratio = (fps / FPS_GRAPH_MAX_FPS).clamp(0.0, 1.0);
        node.height = Val::Px(ratio * FPS_GRAPH_HEIGHT_PX);
        // 0fps=赤 → 72fps=黄 → 144fps=緑 の3色補間。
        let (r, g, b) = if ratio < 0.5 {
            let t = ratio * 2.0;
            (0.9, 0.15 + 0.75 * t, 0.15)
        } else {
            let t = (ratio - 0.5) * 2.0;
            (0.9 - 0.7 * t, 0.9, 0.15 - 0.05 * t)
        };
        color.0 = Color::srgba(r, g, b, 0.85);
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
