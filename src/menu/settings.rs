// 設定モジュール - 後方互換のためサブディレクトリのすべてを再エクスポート
pub mod components;
pub mod handlers;
pub mod panel;
pub mod persistence;

// コアな型とリソースを再エクスポート（crate::menu::settings::* との後方互換のため）
#[allow(unused_imports)]
pub use persistence::{
    DragonFlameMethod, GameSettings, adjust_mouse_sensitivity, is_rebindable_key,
    key_code_display_name, load_settings, sanitize_color_strength, sanitize_fov_degrees,
    sanitize_volume, save_settings, settings_from_ron, settings_ron_file_path, settings_to_ron,
};

pub use components::*;
pub use handlers::*;
pub use panel::create_settings_panel;

use bevy::prelude::*;

/// DEV（開発者向け）カテゴリを設定画面に表示するか。
/// `false` にするとナビ項目とコンテンツの両方が spawn されない。
/// DEV 専用の設定項目自体は削除しない。
pub const ENABLE_DEV_SETTINGS: bool = true;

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

/// settings.ron の外部編集を検知するためのポーリング状態。
/// ファイル監視クレートを入れずに mtime を定期確認する方式。
#[derive(Resource, Default)]
struct SettingsFileWatcher {
    last_modified: Option<std::time::SystemTime>,
    elapsed: f32,
}

const SETTINGS_RELOAD_INTERVAL_SECS: f32 = 0.5;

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
        // bevy_ui_widgets::Slider のポインタ/ドラッグ用オブザーバーを保証する。
        // DefaultPlugins に UiWidgetsPlugins が含まれるはずだが、
        // 未登録環境でも動くよう未追加時のみ明示的に追加する。
        if !app.is_plugin_added::<bevy::ui_widgets::SliderPlugin>() {
            app.add_plugins(bevy::ui_widgets::SliderPlugin);
        }
        let mut loaded_settings = load_settings();
        // KAKEN_FLAME_METHOD でドラゴン炎方式を上書き（比較キャプチャ用）。
        persistence::apply_flame_method_env_override(&mut loaded_settings);
        // KAKEN_FX_PARTICLES でパーティクル演出を上書き（同上）。
        persistence::apply_fx_particles_env_override(&mut loaded_settings);
        // KAKEN_FX_PARRY でパリィ演出を上書き（同上）。
        persistence::apply_fx_parry_env_override(&mut loaded_settings);
        app.insert_resource(loaded_settings)
            .init_resource::<SettingsTab>()
            .init_resource::<KeyRebindState>()
            .init_resource::<DebugAmbientBrightness>()
            .init_resource::<SettingsFileWatcher>()
            // bevy_ui_widgets::Slider がドラッグ結果を SliderValue に
            // 反映するためのオブザーバー。
            .add_observer(bevy::ui_widgets::slider_self_update)
            // Inspector から GameSettings を直接編集できるようにする
            .register_type::<GameSettings>()
            .register_type::<persistence::KeyBindings>()
            .register_type::<persistence::GraphicsQuality>()
            .register_type::<persistence::DragonFlameMethod>()
            .add_systems(Startup, apply_initial_window_mode)
            .add_systems(Update, hot_reload_settings_file)
            // 左ナビの選択ハイライト。パネルが無い画面では
            // 対象エンティティが存在しないため実質ノーコスト。
            .add_systems(Update, update_settings_nav_style)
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

/// settings.ron の外部編集を検知して GameSettings リソースへ反映する。
/// mtime を 0.5 秒ごとにポーリングし、内容が前回と違えば読み込む。
/// GameSettings は PartialEq なので、ゲーム内の保存ボタンが
/// 書き出した直後の自分自身の書き込みでは再代入されない。
/// 反映は ResMut の変更検知を通じて既存の apply_* システム
/// (画質・FOV・ポストプロセス等)と音量同期にそのまま伝わる。
fn hot_reload_settings_file(
    time: Res<Time>,
    mut settings: ResMut<GameSettings>,
    mut watcher: ResMut<SettingsFileWatcher>,
) {
    watcher.elapsed += time.delta_secs();
    if watcher.elapsed < SETTINGS_RELOAD_INTERVAL_SECS {
        return;
    }
    watcher.elapsed = 0.0;

    let path = persistence::settings_ron_file_path();
    let modified = std::fs::metadata(&path)
        .and_then(|metadata| metadata.modified())
        .ok();
    // 初回ポーリングは基準値の記録だけ行う。ここで読み込むと
    // 起動時に適用した KAKEN_* 環境変数オーバーライド
    // （KAKEN_FX_PARTICLES / KAKEN_FX_PARRY / KAKEN_FLAME_METHOD）を
    // ディスク上の値で即座に上書きしてしまう。
    if watcher.last_modified.is_none() {
        watcher.last_modified = modified;
        return;
    }
    if modified == watcher.last_modified {
        return;
    }
    watcher.last_modified = modified;

    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let Some(loaded) = persistence::settings_from_ron(&text) else {
        warn!("settings.ron のパースに失敗しました。内容を確認してください。");
        return;
    };
    if loaded != *settings {
        info!("settings.ron の変更を検知して設定を再読み込みしました");
        *settings = loaded;
    }
}
