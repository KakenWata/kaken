use super::camera::TpsCamera;
use avian3d::prelude::*;
use bevy::app::AppExit;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::window::screenshot::{Screenshot, ScreenshotCaptured};

use super::*;
use crate::UiFont;
use crate::menu::settings::{
    KeyRebindState, SettingsBackButton, SettingsPanel, SettingsReturnMenu, create_settings_panel,
};

// ---------------------------------------------------------------------------
// ポーズメニューのセットアップ
// ---------------------------------------------------------------------------

/// ポーズメニューの画像ボタンを1つ生成する。
fn pause_item<M: Component>(
    parent: &mut ChildSpawnerCommands,
    marker: M,
    image_path: &'static str,
    width: f32,
    height: f32,
    asset_server: &AssetServer,
) {
    parent.spawn((
        marker,
        Button,
        ImageNode {
            image: asset_server.load(image_path),
            ..default()
        },
        Node {
            width: Val::Px(width),
            height: Val::Px(height),
            ..default()
        },
        BackgroundColor(Color::NONE),
    ));
}

pub(super) fn setup_pause_menu(
    mut commands: Commands,
    ui_font: Res<UiFont>,
    asset_server: Res<AssetServer>,
) {
    // 設定パネル
    commands
        .spawn((
            GameplayEntity,
            // ポーズメニュー(PauseMenuRoot)とは別のUIルート。既定のZIndexだと
            // スタック順がスポーン順依存になり、他のUIに覆われて見えない
            // ことがあるため明示的に最前面へ。
            GlobalZIndex(2),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                ..default()
            },
        ))
        .with_children(|parent| {
            create_settings_panel(parent, &ui_font);
        });

    // ポーズメニュー
    commands
        .spawn((
            GameplayEntity,
            PauseMenuRoot,
            SettingsReturnMenu,
            // 設定パネルとは別のUIルートなので、GlobalZIndexが同じだと
            // アーキタイプ順次第で重なり順が不定になる。ポーズメニューを
            // 常に最前面に固定し、透明な設定パネルの全画面Nodeが
            // ボタンのクリックを奪うのを防ぐ。
            GlobalZIndex(1),
            Visibility::Hidden,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                ..default()
            },
            // ブラー画像が表示されるまでの間、前の画面がはっきり見えない程度に暗くする。
            // ブラーは全画面を覆うため、表示後はこの色は見えない。
            BackgroundColor(Color::srgba(0.02, 0.02, 0.04, 0.9)),
        ))
        .with_children(|root| {
            // ポーズ時のゲーム画面をぼかした背景(キャプチャ完了まで非表示)。
            root.spawn((
                PauseBlurImage,
                Visibility::Hidden,
                ImageNode {
                    image_mode: NodeImageMode::Stretch,
                    ..default()
                },
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
            ));

            // 左側に隙間なく貼るメニュー背景(全高・アスペクト維持)。
            root.spawn((
                ImageNode {
                    image: asset_server.load("pause/menu.png"),
                    image_mode: NodeImageMode::Stretch,
                    ..default()
                },
                Node {
                    height: Val::Percent(100.0),
                    aspect_ratio: Some(561.0 / 1080.0),
                    flex_shrink: 0.0,
                    ..default()
                },
            ));

            // メニュー項目(上から game / config / quit)。
            // 左側のメニュー背景パネル上に左寄せで縦並び。
            root.spawn(Node {
                position_type: PositionType::Absolute,
                left: Val::Px(56.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::FlexStart,
                align_items: AlignItems::FlexStart,
                padding: UiRect::top(Val::Percent(10.0)),
                row_gap: Val::Px(30.0),
                ..default()
            })
            .with_children(|items| {
                // 「ESCでゲームに戻れる」ヒント(ボタンではない)。
                // ボタン列の上・左揃え。
                items.spawn((
                    ImageNode {
                        image: asset_server.load("pause/esc_back.png"),
                        ..default()
                    },
                    Node {
                        width: Val::Px(88.0),
                        height: Val::Px(17.0),
                        margin: UiRect::bottom(Val::Px(30.0)),
                        ..default()
                    },
                ));

                // ボタン3つは残りの縦幅いっぱいに等間隔で配置する。
                items
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::FlexStart,
                        align_items: AlignItems::FlexStart,
                        width: Val::Percent(100.0),
                        row_gap: Val::Px(110.0),
                        ..default()
                    })
                    .with_children(|buttons| {
                        // select_game は「ゲームに戻る」= Resume（ESCと同じ動作）。
                        pause_item(
                            buttons,
                            PauseResumeButton,
                            "pause/select_game.png",
                            209.0,
                            36.0,
                            &asset_server,
                        );
                        pause_item(
                            buttons,
                            PauseSettingsButton,
                            "pause/select_setting.png",
                            287.0,
                            36.0,
                            &asset_server,
                        );
                        // Home はタイトル画面へ戻る（アプリは終了しない）。
                        pause_item(
                            buttons,
                            PauseHomeButton,
                            "pause/select_home.png",
                            209.0,
                            47.0,
                            &asset_server,
                        );
                        pause_item(
                            buttons,
                            PauseQuitButton,
                            "pause/select_quit.png",
                            188.0,
                            47.0,
                            &asset_server,
                        );
                    });
            });
        });
}

// ---------------------------------------------------------------------------
// ゲームプレイのクリーンアップ
// ---------------------------------------------------------------------------

pub(super) fn cleanup_gameplay(
    mut commands: Commands,
    entities: Query<(Entity, Option<&ChildOf>), With<GameplayEntity>>,
    gameplay_parents: Query<(), With<GameplayEntity>>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut physics_time: ResMut<Time<Physics>>,
    mut rebind_state: ResMut<KeyRebindState>,
) {
    pause_menu.open = false;
    physics_time.unpause();
    rebind_state.waiting = None;

    // setup_game が ClearColor を空色(0.5,0.7,1.0)に変えるが
    // このリソースはグローバルで状態をまたいで残る。
    // タイトル/リザルト画面で明るい背景に白系UIが乗るのを防ぐため、
    // Bevy既定のダークグレーへ戻す。
    commands.insert_resource(ClearColor(Color::srgb_u8(43, 44, 47)));

    for (entity, parent) in &entities {
        if let Some(parent) = parent {
            if gameplay_parents.contains(parent.parent()) {
                continue;
            }
        }

        commands.entity(entity).despawn();
    }
}

// ---------------------------------------------------------------------------
// ポーズ切り替え
// ---------------------------------------------------------------------------

pub(super) fn toggle_pause_menu(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut pause_menu: ResMut<PauseMenuState>,
    mut menu_query: Query<&mut Visibility, With<PauseMenuRoot>>,
    mut settings_query: Query<&mut Visibility, (With<SettingsPanel>, Without<PauseMenuRoot>)>,
    mut camera_query: Query<&mut TpsCamera>,
    blur_state: Res<PauseBlurState>,
    // サウンド系リソースはサウンドプラグインなしのテストでも
    // 動くよう Option で受け取る。
    sound_assets: Option<Res<crate::gameplay::sound::SoundAssets>>,
    sound_settings: Option<Res<crate::gameplay::sound::SoundSettings>>,
    audio: Option<Res<bevy_kira_audio::Audio>>,
) {
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }

    // 設定が開いている場合はポーズメニューに戻る。
    if let Some(mut settings_visibility) = settings_query
        .iter_mut()
        .find(|visibility| **visibility != Visibility::Hidden)
    {
        *settings_visibility = Visibility::Hidden;

        // 設定→ポーズメニューは「戻る」操作なので戻る音を鳴らす。
        if let (Some(assets), Some(settings), Some(audio)) = (
            sound_assets.as_ref(),
            sound_settings.as_ref(),
            audio.as_ref(),
        ) {
            crate::gameplay::sound::play_ui_menu_back(assets, settings, audio);
        }

        if let Ok(mut visibility) = menu_query.single_mut() {
            *visibility = Visibility::Visible;
        }

        // ポーズ継続中。
        pause_menu.open = true;

        if let Ok(mut camera) = camera_query.single_mut() {
            camera.cursor_lock_active = true;
        }

        return;
    }

    // ポーズを切り替える。
    let opening = !pause_menu.open;
    pause_menu.open = !pause_menu.open;
    info!("[PauseMenu] toggle open={}", pause_menu.open);

    // ポーズ開始時に画面をキャプチャし、ぼかし背景を生成する。
    // ブラー画像は1度生成したら使い回す（画面が大きく変わっても
    // ぼかし済みなので違和感は少なく、スクリーンショット+CPUブラーの
    // コストを毎回払わなくて済む）。
    if opening && blur_state.handle.is_none() {
        commands
            .spawn(Screenshot::primary_window())
            .observe(on_pause_screenshot);
    }

    if let Ok(mut visibility) = menu_query.single_mut() {
        *visibility = if pause_menu.open {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    // true = ポーズ中、false = ゲームプレイ中。
    if let Ok(mut camera) = camera_query.single_mut() {
        camera.cursor_lock_active = pause_menu.open;
    }
}

pub(super) fn sync_physics_with_pause_menu(
    pause_menu: Res<PauseMenuState>,
    mut physics_time: ResMut<Time<Physics>>,
) {
    if pause_menu.open {
        physics_time.pause();
    } else if physics_time.is_paused() {
        physics_time.unpause();
    }
}

// ---------------------------------------------------------------------------
// ポーズメニューのボタン
// ---------------------------------------------------------------------------

pub(super) fn pause_menu_buttons(
    mut pause_menu: ResMut<PauseMenuState>,
    mut button_query: Query<
        (
            &Interaction,
            Option<&PauseResumeButton>,
            Option<&PauseSettingsButton>,
            Option<&PauseHomeButton>,
            Option<&PauseQuitButton>,
        ),
        (
            Changed<Interaction>,
            Or<(
                With<PauseResumeButton>,
                With<PauseSettingsButton>,
                With<PauseHomeButton>,
                With<PauseQuitButton>,
            )>,
            With<Button>,
        ),
    >,
    mut menu_query: Query<&mut Visibility, With<PauseMenuRoot>>,
    mut settings_query: Query<&mut Visibility, (With<SettingsPanel>, Without<PauseMenuRoot>)>,
    mut camera_query: Query<&mut TpsCamera>,
    mut app_exit: MessageWriter<AppExit>,
    mut next_state: ResMut<NextState<crate::AppState>>,
) {
    if !pause_menu.open {
        return;
    }

    for (interaction, resume, settings, home, quit) in &mut button_query {
        if *interaction != Interaction::Pressed {
            continue;
        }

        info!(
            "[PauseMenu] button pressed: resume={} settings={} home={} quit={}",
            resume.is_some(),
            settings.is_some(),
            home.is_some(),
            quit.is_some()
        );

        // Resume は「ゲームに戻る」(ESCと同じ)。
        if resume.is_some() {
            // ポーズメニューを閉じる。
            pause_menu.open = false;

            if let Ok(mut visibility) = menu_query.single_mut() {
                *visibility = Visibility::Hidden;
            }

            // カメラ操作を再開する。
            if let Ok(mut camera) = camera_query.single_mut() {
                camera.cursor_lock_active = false;
            }
        } else if home.is_some() {
            // Home はアプリを終了せずタイトル画面へ戻る。
            // ゲームプレイ用Entity・クエスト・物理時間・カーソルは
            // OnExit(InGame) の cleanup_gameplay / reset_elevator /
            // cursor_show が一括で復元する。
            pause_menu.open = false;
            if let Ok(mut visibility) = menu_query.single_mut() {
                *visibility = Visibility::Hidden;
            }
            if let Ok(mut camera) = camera_query.single_mut() {
                camera.cursor_lock_active = false;
            }
            next_state.set(crate::AppState::StartMenu);
        } else if settings.is_some() {
            info!("[PauseMenu] opening settings panel");
            for mut visibility in &mut menu_query {
                *visibility = Visibility::Hidden;
            }

            for mut visibility in &mut settings_query {
                *visibility = Visibility::Visible;
            }

            // 設定を開いている間もゲームプレイはポーズしたままにする。
            if let Ok(mut camera) = camera_query.single_mut() {
                camera.cursor_lock_active = true;
            }
        } else if quit.is_some() {
            app_exit.write(AppExit::Success);
        }
    }
}

// ---------------------------------------------------------------------------
// 設定の戻るボタン
// ---------------------------------------------------------------------------

pub(super) fn pause_settings_back_button(
    interactions: Query<&Interaction, (Changed<Interaction>, With<SettingsBackButton>)>,
    mut settings_query: Query<&mut Visibility, (With<SettingsPanel>, Without<PauseMenuRoot>)>,
    mut pause_query: Query<&mut Visibility, (With<PauseMenuRoot>, Without<SettingsPanel>)>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut camera_query: Query<&mut TpsCamera>,
    // サウンド系リソースはサウンドプラグインなしのテストでも
    // 動くよう Option で受け取る。
    sound_assets: Option<Res<crate::gameplay::sound::SoundAssets>>,
    sound_settings: Option<Res<crate::gameplay::sound::SoundSettings>>,
    audio: Option<Res<bevy_kira_audio::Audio>>,
) {
    for interaction in &interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }

        if let (Some(assets), Some(settings), Some(audio)) = (
            sound_assets.as_ref(),
            sound_settings.as_ref(),
            audio.as_ref(),
        ) {
            crate::gameplay::sound::play_ui_menu_back(assets, settings, audio);
        }

        for mut visibility in &mut settings_query {
            *visibility = Visibility::Hidden;
        }

        for mut visibility in &mut pause_query {
            *visibility = Visibility::Visible;
        }

        // 設定から戻ってもゲームプレイは再開しない。
        pause_menu.open = true;

        if let Ok(mut camera) = camera_query.single_mut() {
            camera.cursor_lock_active = true;
        }
    }
}

// ---------------------------------------------------------------------------
// ポーズ背景ブラー
// ---------------------------------------------------------------------------

/// スクリーンショットを縮小→ブラー→拡大してぼかし画像を作る。
/// フル解像度でのガウシアンブラーは重いため、1/8 サイズでブラーしてから
/// 戻すことで十分な見た目を高速に得る。
fn blurred_pause_image(source: &Image) -> Option<Image> {
    let dynamic = source.clone().try_into_dynamic().ok()?;
    let rgba = dynamic.to_rgba8();
    let (width, height) = rgba.dimensions();
    if width == 0 || height == 0 {
        return None;
    }

    let small = image::imageops::resize(
        &rgba,
        (width / 8).max(1),
        (height / 8).max(1),
        image::imageops::FilterType::Triangle,
    );
    let blurred = image::imageops::blur(&small, 1.5);
    let full = image::imageops::resize(
        &blurred,
        width,
        height,
        image::imageops::FilterType::Triangle,
    );

    Some(Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        full.into_raw(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    ))
}

/// スクリーンショット完了時にブラー画像を生成してリソースへ格納する。
pub(super) fn on_pause_screenshot(
    captured: On<ScreenshotCaptured>,
    mut images: ResMut<Assets<Image>>,
    mut blur_state: ResMut<PauseBlurState>,
) {
    if let Some(image) = blurred_pause_image(&captured.image) {
        blur_state.handle = Some(images.add(image));
    }
}

/// ブラー画像ができ次第、背景レイヤーへ適用して表示する。
/// ポーズ中のみ表示し、閉じたら必ず隠す。
pub(super) fn sync_pause_blur_image(
    pause_menu: Res<PauseMenuState>,
    blur_state: Res<PauseBlurState>,
    mut blur_nodes: Query<(&mut ImageNode, &mut Visibility), With<PauseBlurImage>>,
) {
    let Ok((mut node, mut visibility)) = blur_nodes.single_mut() else {
        return;
    };

    if pause_menu.open {
        if let Some(handle) = &blur_state.handle {
            if node.image != *handle {
                node.image = handle.clone();
            }
            *visibility = Visibility::Visible;
            return;
        }
    }
    *visibility = Visibility::Hidden;
}

// ---------------------------------------------------------------------------
// ポーズメニュー項目のホバーグロー
// ---------------------------------------------------------------------------

/// ホバー中のメニュー画像をほんの少し明るくする。
pub(super) fn pause_menu_item_glow(
    items: Query<
        (Entity, &Interaction),
        (
            Changed<Interaction>,
            Or<(
                With<PauseResumeButton>,
                With<PauseSettingsButton>,
                With<PauseHomeButton>,
                With<PauseQuitButton>,
            )>,
        ),
    >,
    mut image_nodes: Query<&mut ImageNode>,
) {
    for (entity, interaction) in &items {
        if let Ok(mut node) = image_nodes.get_mut(entity) {
            node.color = match interaction {
                Interaction::Hovered => Color::srgb(1.3, 1.3, 1.3),
                _ => Color::WHITE,
            };
        }
    }
}

// ---------------------------------------------------------------------------
// テスト
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_settings_button_shows_settings_without_resuming_gameplay() {
        let mut app = App::new();

        app.init_resource::<PauseMenuState>()
            .init_resource::<NextState<crate::AppState>>()
            .add_message::<AppExit>()
            .add_systems(Update, pause_menu_buttons);

        let pause_root = app
            .world_mut()
            .spawn((PauseMenuRoot, Visibility::Visible))
            .id();

        let settings_panel = app
            .world_mut()
            .spawn((SettingsPanel, Visibility::Hidden))
            .id();

        app.world_mut().spawn((
            PauseSettingsButton,
            Button,
            Interaction::Pressed,
            BackgroundColor::default(),
        ));

        app.world_mut().resource_mut::<PauseMenuState>().open = true;

        app.update();

        let world = app.world();

        assert_eq!(
            *world.get::<Visibility>(pause_root).unwrap(),
            Visibility::Hidden
        );

        assert_eq!(
            *world.get::<Visibility>(settings_panel).unwrap(),
            Visibility::Visible
        );

        assert!(world.resource::<PauseMenuState>().open);
    }

    #[test]
    fn settings_back_button_returns_to_pause_menu() {
        let mut app = App::new();

        app.init_resource::<PauseMenuState>()
            .add_systems(Update, pause_settings_back_button);

        let pause_root = app
            .world_mut()
            .spawn((PauseMenuRoot, Visibility::Hidden))
            .id();

        let settings_panel = app
            .world_mut()
            .spawn((SettingsPanel, Visibility::Visible))
            .id();

        app.world_mut()
            .spawn((SettingsBackButton, Button, Interaction::Pressed));

        app.update();

        let world = app.world();

        assert_eq!(
            *world.get::<Visibility>(pause_root).unwrap(),
            Visibility::Visible
        );

        assert_eq!(
            *world.get::<Visibility>(settings_panel).unwrap(),
            Visibility::Hidden
        );

        assert!(world.resource::<PauseMenuState>().open);
    }

    #[test]
    fn pause_home_button_returns_to_title_without_exiting() {
        let mut app = App::new();

        app.init_resource::<PauseMenuState>()
            .init_resource::<NextState<crate::AppState>>()
            .add_message::<AppExit>()
            .add_systems(Update, pause_menu_buttons);

        app.world_mut().spawn((PauseMenuRoot, Visibility::Visible));
        app.world_mut().spawn((
            PauseHomeButton,
            Button,
            Interaction::Pressed,
            BackgroundColor::default(),
        ));
        app.world_mut().resource_mut::<PauseMenuState>().open = true;

        app.update();

        assert!(matches!(
            app.world().resource::<NextState<crate::AppState>>(),
            NextState::Pending(crate::AppState::StartMenu)
        ));
        assert!(!app.world().resource::<PauseMenuState>().open);
        assert!(app.world().resource::<Messages<AppExit>>().is_empty());
    }
}
