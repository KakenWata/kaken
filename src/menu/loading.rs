use crate::gameplay::{
    DRAGON_GLTF, JP_FONT, MAP_COL_GLB, MAP_GLB, PLAYER_ANIMATION_GLBS, PLAYER_GLB, SKY_PMREM_EXR,
    SWORD_GLB, UI_FONT,
};
use crate::{AppState, UiFont};
use bevy::gltf::Gltf;
use bevy::prelude::*;
#[cfg(test)]
use bevy::state::app::StatesPlugin;

pub struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), setup_loading_screen)
            .add_systems(
                Update,
                update_loading_progress.run_if(in_state(AppState::Loading)),
            )
            .add_systems(
                Update,
                check_asset_loading.run_if(in_state(AppState::Loading)),
            )
            .add_systems(OnExit(AppState::Loading), cleanup_loading_screen);
    }
}

#[derive(Resource, Default)]
pub struct LoadingProgress {
    total_assets: usize,
    loaded_assets: usize,
}

#[derive(Resource, Default)]
pub struct LoadingAssetHandles {
    map_gltf: Option<Handle<Gltf>>,
    map_col_gltf: Option<Handle<Gltf>>,
    dragon_gltf: Option<Handle<Gltf>>,
    player_gltf: Option<Handle<Gltf>>,
    player_animation_gltfs: Vec<Handle<Gltf>>,
    sky_exr: Option<Handle<Image>>,
    sword_gltf: Option<Handle<Gltf>>,
    ui_font: Option<Handle<Font>>,
    jp_font: Option<Handle<Font>>,
}

#[derive(Component)]
struct LoadingScreenRoot;

#[derive(Component)]
struct ProgressBar;

#[derive(Component)]
struct ProgressFill;

#[derive(Component)]
struct ProgressText;

/// Creates the loading UI and requests all assets needed for gameplay.
fn setup_loading_screen(
    mut commands: Commands,
    ui_font: Res<UiFont>,
    asset_server: Res<AssetServer>,
) {
    commands.spawn((LoadingScreenRoot, Camera2d::default()));

    const ACCENT: Color = Color::srgb(0.35, 0.72, 0.95);
    const PANEL_BG: Color = Color::srgba(0.04, 0.05, 0.09, 0.82);

    commands
        .spawn((
            LoadingScreenRoot,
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
                        align_items: AlignItems::Stretch,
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
                            Text::new("LOADING"),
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
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(12.0),
                            ..default()
                        },
                        children![
                            (
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Px(6.0),
                                    border: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                BorderColor::all(Color::srgba(0.35, 0.72, 0.95, 0.25)),
                                BackgroundColor(Color::srgba(0.1, 0.12, 0.18, 0.8)),
                                ProgressBar,
                            ),
                            (
                                Node {
                                    width: Val::Percent(0.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                BackgroundColor(ACCENT),
                                ProgressFill,
                            ),
                        ],
                    ));

                    panel.spawn((
                        Node {
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        children![(
                            Text::new("0%"),
                            TextFont {
                                font: FontSource::Handle(ui_font.0.clone()),
                                font_size: FontSize::Px(18.0),
                                ..default()
                            },
                            TextColor(Color::WHITE),
                            ProgressText,
                        )],
                    ));
                });
        });

    const BASE_ASSET_COUNT: usize = 8;
    let player_animation_gltfs = PLAYER_ANIMATION_GLBS
        .iter()
        .map(|path| asset_server.load(*path))
        .collect::<Vec<_>>();
    commands.init_resource::<LoadingProgress>();
    commands.insert_resource(LoadingProgress {
        total_assets: BASE_ASSET_COUNT + player_animation_gltfs.len(),
        loaded_assets: 0,
    });

    commands.insert_resource(LoadingAssetHandles {
        map_gltf: Some(asset_server.load(MAP_GLB)),
        map_col_gltf: Some(asset_server.load(MAP_COL_GLB)),
        dragon_gltf: Some(asset_server.load(DRAGON_GLTF)),
        player_gltf: Some(asset_server.load(PLAYER_GLB)),
        player_animation_gltfs,
        sky_exr: Some(asset_server.load(SKY_PMREM_EXR)),
        sword_gltf: Some(asset_server.load(SWORD_GLB)),
        ui_font: Some(asset_server.load(UI_FONT)),
        jp_font: Some(asset_server.load(JP_FONT)),
    });
}

/// Displays the number of required assets that have finished loading.
fn update_loading_progress(
    loading_progress: Res<LoadingProgress>,
    mut progress_fill_query: Query<&mut Node, With<ProgressFill>>,
    mut progress_text_query: Query<&mut Text, With<ProgressText>>,
) {
    if loading_progress.total_assets == 0 {
        return;
    }

    let percentage =
        (loading_progress.loaded_assets as f32 / loading_progress.total_assets as f32) * 100.0;
    let percentage = percentage.min(100.0);

    if let Ok(mut node) = progress_fill_query.single_mut() {
        node.width = Val::Percent(percentage);
    }

    if let Ok(mut text) = progress_text_query.single_mut() {
        text.0 = format!("{:.0}%", percentage);
    }
}

/// Removes the loading UI when the app leaves the Loading state.
fn cleanup_loading_screen(mut commands: Commands, roots: Query<Entity, With<LoadingScreenRoot>>) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

/// Keeps the app in Loading until every requested scene asset is available.
fn check_asset_loading(
    asset_handles: Res<LoadingAssetHandles>,
    mut loading_progress: ResMut<LoadingProgress>,
    mut next_state: ResMut<NextState<AppState>>,
    gltfs: Res<Assets<Gltf>>,
    images: Res<Assets<Image>>,
    fonts: Res<Assets<Font>>,
) {
    let mut loaded_count = 0;

    if let Some(ref handle) = asset_handles.map_gltf {
        if gltfs.get(handle).is_some() {
            loaded_count += 1;
        }
    }
    if let Some(ref handle) = asset_handles.map_col_gltf {
        if gltfs.get(handle).is_some() {
            loaded_count += 1;
        }
    }
    if let Some(ref handle) = asset_handles.dragon_gltf {
        if gltfs.get(handle).is_some() {
            loaded_count += 1;
        }
    }
    if let Some(ref handle) = asset_handles.player_gltf {
        if gltfs.get(handle).is_some() {
            loaded_count += 1;
        }
    }
    loaded_count += asset_handles
        .player_animation_gltfs
        .iter()
        .filter(|handle| gltfs.get(*handle).is_some())
        .count();
    if let Some(ref handle) = asset_handles.sky_exr {
        if images.get(handle).is_some() {
            loaded_count += 1;
        }
    }
    if let Some(ref handle) = asset_handles.sword_gltf {
        if gltfs.get(handle).is_some() {
            loaded_count += 1;
        }
    }
    if let Some(ref handle) = asset_handles.ui_font {
        if fonts.get(handle).is_some() {
            loaded_count += 1;
        }
    }
    if let Some(ref handle) = asset_handles.jp_font {
        if fonts.get(handle).is_some() {
            loaded_count += 1;
        }
    }

    loading_progress.loaded_assets = loaded_count;

    if loaded_count >= loading_progress.total_assets {
        next_state.set(AppState::InGame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loading_test_app(total_assets: usize) -> App {
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .init_state::<AppState>()
            .insert_resource(LoadingProgress {
                total_assets,
                loaded_assets: 0,
            })
            .insert_resource(LoadingAssetHandles::default())
            .insert_resource(Assets::<Gltf>::default())
            .insert_resource(Assets::<Image>::default())
            .insert_resource(Assets::<Font>::default())
            .add_systems(Update, check_asset_loading);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Loading);
        app
    }

    #[test]
    fn loading_waits_while_required_assets_are_missing() {
        let mut app = loading_test_app(8);

        app.update();

        assert_eq!(
            app.world().resource::<State<AppState>>().get(),
            &AppState::Loading
        );
        assert_eq!(app.world().resource::<LoadingProgress>().loaded_assets, 0);
    }

    #[test]
    fn loading_enters_game_when_no_assets_are_required() {
        let mut app = loading_test_app(0);

        app.update();
        app.update();

        assert_eq!(
            app.world().resource::<State<AppState>>().get(),
            &AppState::InGame
        );
    }
}
