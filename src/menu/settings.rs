// 設定モジュール - 後方互換のためサブディレクトリのすべてを再エクスポート
pub mod components;
pub mod handlers;
pub mod panel;
pub mod persistence;

// コアな型とリソースを再エクスポート（crate::menu::settings::* との後方互換のため）
#[allow(unused_imports)]
pub use persistence::{
    GameSettings, adjust_mouse_sensitivity, is_rebindable_key, key_code_display_name,
    load_settings, sanitize_color_strength, sanitize_fov_degrees, sanitize_volume, save_settings,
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

/// Dev タブからのアンビエント光デバッグ上書き。
/// `Some` のとき画質プリセットの ambient_brightness の代わりに
/// この値が GlobalAmbientLight.brightness に使われる。
/// `None` なら画質プリセットの値(自動)。永続化はしない。
#[derive(Resource, Default)]
pub struct DebugAmbientBrightness(pub Option<f32>);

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
            .init_resource::<DebugAmbientBrightness>()
            .add_systems(Startup, apply_initial_window_mode)
            .add_systems(
                Update,
                (
                    apply_window_mode,
                    apply_camera_fov,
                    apply_graphics_quality,
                    apply_post_process_settings,
                    ensure_hdr_on_all_cameras,
                )
                    .chain(),
            );
    }
}
