use crate::menu::game_clear::GameClearPlugin;
use crate::menu::game_over::GameOverPlugin;
use crate::menu::loading::LoadingPlugin;
use crate::menu::start::StartMenuPlugin;
use crate::menu::{hud::HudPlugin, settings::GameSettingsPlugin};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_embedded_assets::{EmbeddedAssetPlugin, PluginMode};
use std::time::Duration;

mod gameplay;
mod menu;

#[derive(States, Clone, Eq, PartialEq, Debug, Hash, Default)]
pub enum AppState {
    #[default]
    StartMenu,
    Loading,
    InGame,
    GameClear,
    GameOver,
}

#[derive(Resource)]
pub struct UiFont(pub Handle<Font>);

impl FromWorld for UiFont {
    fn from_world(world: &mut World) -> Self {
        let asset_server = world.resource::<AssetServer>();
        UiFont(asset_server.load("fonts/Orbitron-VariableFont_wght.ttf"))
    }
}

#[derive(Resource)]
pub struct CullingTimer(pub Timer);

fn main() {
    App::new()
        .add_plugins((
            EmbeddedAssetPlugin {
                mode: PluginMode::ReplaceDefault,
            },
            DefaultPlugins,
        ))
        .init_resource::<UiFont>()
        .insert_resource(CullingTimer(Timer::new(
            Duration::from_millis(200),
            TimerMode::Repeating,
        )))
        .init_state::<AppState>()
        .add_plugins((
            GameSettingsPlugin,
            HudPlugin,
            LoadingPlugin,
            StartMenuPlugin,
            GameClearPlugin,
            GameOverPlugin,
            gameplay::GameplayPlugin,
            gameplay::cursor::CursorPlugin,
        ))
        .add_systems(
            Startup,
            (
                maximize_window_on_startup,
                |mut commands: Commands, asset_server: Res<AssetServer>| {
                    let font = asset_server.load("fonts/NotoSansJP-VariableFont_wght.ttf");
                    commands.insert_resource(UiFont(font));
                },
            ),
        )
        .run();
}

fn maximize_window_on_startup(mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    if let Ok(mut window) = windows.single_mut() {
        window.set_maximized(true);
    }
}
