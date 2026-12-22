use crate::menu::game_clear::GameClearPlugin;
use crate::menu::game_over::GameOverPlugin;
use crate::menu::loading::LoadingPlugin;
use crate::menu::start::StartMenuPlugin;
use crate::menu::{hud::HudPlugin, settings::GameSettingsPlugin};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
#[cfg(feature = "embed-assets")]
use bevy_embedded_assets::{EmbeddedAssetPlugin, PluginMode};
#[cfg(feature = "inspector")]
use bevy_inspector_egui::{
    bevy_egui::{EguiGlobalSettings, EguiPlugin},
    quick::WorldInspectorPlugin,
};
use std::time::Duration;

mod attack_capture;
mod auto_capture;
// VAT helpers, socket lookups and parity helpers are a public
// foundation API; some entry points are only exercised by tooling.
#[allow(dead_code, unused_imports)]
mod blender_pipeline;
mod gameplay;
mod menu;
#[allow(dead_code)]
mod vfx;

#[derive(States, Clone, Eq, PartialEq, Debug, Hash, Default)]
pub enum AppState {
    /// ウィンドウを出さずにゲーム用アセットを読み込む起動フェーズ。
    #[default]
    Boot,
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
    let mut app = App::new();
    // embed-assets feature 有効時のみ assets/ を exe に埋め込む。
    // 無効時は実行時に assets/ フォルダを読む（配布時は assets 同梱が必要）。
    #[cfg(feature = "embed-assets")]
    app.add_plugins(EmbeddedAssetPlugin {
        mode: PluginMode::ReplaceDefault,
    });
    app.add_plugins(DefaultPlugins)
        .init_resource::<UiFont>()
        .init_resource::<menu::leaderboard::online::OnlineLeaderboard>()
        .init_resource::<menu::leaderboard::online::OnlineLeaderboardChannel>()
        .init_resource::<menu::leaderboard::LeaderboardRefresh>()
        .insert_resource(CullingTimer(Timer::new(
            Duration::from_millis(200),
            TimerMode::Repeating,
        )))
        .init_state::<AppState>();

    // Dev タブの World Inspector トグルで表示を切り替える。
    // EguiPlugin は常時必要（run_if で UI の実行だけを制御する）。
    // マルチパスモードはカメラの出し入れ(状態遷移)で
    // EguiPrimaryContextPass スケジュールが重複割当てられて
    // パニックするため、シングルパスモードを使う。
    // シングルパスでも EguiPrimaryContextPass はフォールバックで
    // 1回実行されるので WorldInspectorPlugin はそのまま動く。
    // auto_create_primary_context は無効化し、永続する HUD カメラに
    // 手動でコンテキストを装着する（状態遷移でカメラが破棄されても
    // egui コンテキストが失われないようにするため）。
    // ※ init_resource は既存リソースを上書きしないので、
    //   EguiPlugin 追加前に insert しておく。
    #[cfg(feature = "inspector")]
    app.insert_resource(EguiGlobalSettings {
        auto_create_primary_context: false,
        ..default()
    })
    .add_plugins(EguiPlugin {
        #[allow(deprecated)]
        enable_multipass_for_primary_context: false,
        ..default()
    })
    .add_plugins(
        WorldInspectorPlugin::new()
            .run_if(|settings: Res<crate::menu::settings::GameSettings>| {
                settings.show_inspector
            }),
    );

    app.add_plugins((
            attack_capture::AttackCapturePlugin,
            auto_capture::AutoCapturePlugin,
            gameplay::dragon_capture::DragonCapturePlugin,
            gameplay::parry_capture::ParryCapturePlugin,
            GameSettingsPlugin,
            HudPlugin,
            LoadingPlugin,
            StartMenuPlugin,
            GameClearPlugin,
            GameOverPlugin,
            gameplay::GameplayPlugin,
            gameplay::cursor::CursorPlugin,
            vfx::VfxPlugin,
            blender_pipeline::BlenderPipelinePlugin,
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
        );

    // Bootステートでアセット読み込みが終わるまでOSウィンドウを
    // 出さない。WindowPlugin がワールドへ直接スポーンした
    // プライマリウィンドウを run() 前に不可視化する
    // （winit は AccessKit 初期化の都合で一旦不可視で作られ、
    //   その直後に Window.visible を適用するため、ここで false に
    //   しておけば一度も表示されない）。
    let mut window_query = app
        .world_mut()
        .query_filtered::<&mut Window, With<bevy::window::PrimaryWindow>>();
    if let Ok(mut window) = window_query.single_mut(app.world_mut()) {
        window.visible = false;
        // 名前入力で日本語 IME を使えるようにする。
        // Ime::Commit メッセージが name_entry に届くようになる。
        window.ime_enabled = true;
        // KAKEN_NO_VSYNC=1 で垂直同期を切り、実際のGPU性能限界を計測できる
        // （パフォーマンス計測用。通常プレイでは未設定のままにする）。
        if std::env::var_os("KAKEN_NO_VSYNC").is_some() {
            window.present_mode = bevy::window::PresentMode::Immediate;
        }
    }

    app.run();
}

fn maximize_window_on_startup(mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    if let Ok(mut window) = windows.single_mut() {
        window.set_maximized(true);
    }
}
