// Settings module - re-exports everything from subdirectory for backward compatibility
pub mod components;
pub mod handlers;
pub mod panel;
pub mod persistence;

// Re-export core types and resources (for backward compatibility with crate::menu::settings::*)
#[allow(unused_imports)]
pub use persistence::{
    GameSettings, adjust_mouse_sensitivity, is_rebindable_key, key_code_display_name,
    load_settings, sanitize_fov_degrees, sanitize_volume, save_settings,
};

pub use components::*;
pub use handlers::*;
pub use panel::create_settings_panel;

use bevy::prelude::*;

#[derive(Resource, Default, PartialEq, Eq, Clone, Copy)]
pub enum SettingsTab {
    #[default]
    VideoSettings,
    AudioSettings,
    Keybind,
    Developer,
    Credit,
}

#[derive(Resource, Default)]
pub struct KeyRebindState {
    pub waiting: Option<KeyBindingAction>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyBindingAction {
    Forward,
    Backward,
    Left,
    Right,
    Jump,
    Dash,
    SkillPrimary,
    SkillSecondary,
}

pub struct GameSettingsPlugin;

impl Plugin for GameSettingsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(load_settings())
            .init_resource::<SettingsTab>()
            .init_resource::<KeyRebindState>()
            .add_systems(Startup, apply_initial_window_mode)
            .add_systems(
                Update,
                (apply_window_mode, apply_camera_fov, apply_graphics_quality).chain(),
            );
    }
}
