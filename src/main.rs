use crate::menu::start::StartMenuPlugin;
use avian3d::prelude::*;
use bevy::diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_embedded_assets::{EmbeddedAssetPlugin, PluginMode};
use bevy_inspector_egui::{bevy_egui::EguiPlugin, quick::WorldInspectorPlugin};
use std::time::Duration;
mod gameplay;
mod menu;

#[derive(States, Clone, Eq, PartialEq, Debug, Hash, Default)]
pub enum AppState {
    #[default]
    StartMenu,
    InGame,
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
            FrameTimeDiagnosticsPlugin::default(),
            LogDiagnosticsPlugin::default(),
        ))
        .insert_resource(CullingTimer(Timer::new(
            Duration::from_millis(200),
            TimerMode::Repeating,
        )))
        .add_plugins((EguiPlugin::default(), WorldInspectorPlugin::new()))
        .init_state::<AppState>()
        .add_plugins((StartMenuPlugin, gameplay::GameplayPlugin))
        .add_systems(Startup, maximize_window_on_startup)
        // Wireframe
        .add_plugins(PhysicsDebugPlugin::default())
        .run();
}

fn maximize_window_on_startup(mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    if let Ok(mut window) = windows.single_mut() {
        window.set_maximized(true);
    }
}
