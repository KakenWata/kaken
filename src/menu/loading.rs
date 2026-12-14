use crate::gameplay::{
    DRAGON_GLTF, JP_FONT, MAP_COL_GLB, MAP_GLB, PLAYER_ANIMATION_GLBS, PLAYER_GLB, SKY_GLB,
    SKY_PANORAMA_TEXTURE, SWORD_GLB, UI_FONT, skybox_uses_glb,
};
use crate::menu::video::{self, LoadingVideoStream};
use crate::AppState;
use bevy::asset::RenderAssetUsages;
use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
#[cfg(test)]
use bevy::state::app::StatesPlugin;

pub struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Boot), setup_boot_asset_load)
            .add_systems(
                Update,
                check_boot_asset_load.run_if(in_state(AppState::Boot)),
            )
            .add_systems(OnEnter(AppState::Loading), setup_loading_screen)
            .add_systems(
                Update,
                (update_loading_video, check_asset_loading)
                    .chain()
                    .run_if(in_state(AppState::Loading)),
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
    sky_texture: Option<Handle<Image>>,
    sky_gltf: Option<Handle<Gltf>>,
    sword_gltf: Option<Handle<Gltf>>,
    ui_font: Option<Handle<Font>>,
    jp_font: Option<Handle<Font>>,
}

#[derive(Component)]
struct LoadingScreenRoot;

#[derive(Resource)]
struct LoadingVideo {
    image: Handle<Image>,
    stream: Option<LoadingVideoStream>,
    finished: bool,
    scratch: Vec<u8>,
}

/// ゲームプレイに必要な全アセットを要求し、読み込みUIを生成する。
fn setup_loading_screen(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.spawn((LoadingScreenRoot, Camera2d::default()));

    let stream = video::start_loading_video();
    let (width, height) = stream
        .as_ref()
        .map(|stream| (stream.width, stream.height))
        .unwrap_or((16, 16));
    let mut image = Image::new_fill(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    let image_handle = images.add(image);
    let scratch = vec![0; width as usize * height as usize * 4];
    commands.insert_resource(LoadingVideo {
        image: image_handle.clone(),
        finished: stream.is_none(),
        stream,
        scratch,
    });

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
            BackgroundColor(Color::BLACK),
        ))
        .with_children(|parent| {
            parent.spawn((
                ImageNode::new(image_handle).with_mode(NodeImageMode::Stretch),
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    position_type: PositionType::Absolute,
                    ..default()
                },
            ));
        });

    let (handles, total_assets) = request_game_assets(&asset_server);
    commands.init_resource::<LoadingProgress>();
    commands.insert_resource(LoadingProgress {
        total_assets,
        loaded_assets: 0,
    });
    commands.insert_resource(handles);
}

/// ゲームプレイに必要なアセットのロードを開始し、
/// ハンドル群と総数を返す。Boot/Loading の両方から使う
/// （AssetServer は同一パスをキャッシュするので再要求は安い）。
fn request_game_assets(asset_server: &AssetServer) -> (LoadingAssetHandles, usize) {
    const BASE_ASSET_COUNT: usize = 8;
    let player_animation_gltfs = PLAYER_ANIMATION_GLBS
        .iter()
        .map(|path| asset_server.load(*path))
        .collect::<Vec<_>>();

    let handles = LoadingAssetHandles {
        map_gltf: Some(asset_server.load(MAP_GLB)),
        map_col_gltf: Some(asset_server.load(MAP_COL_GLB)),
        dragon_gltf: Some(asset_server.load(DRAGON_GLTF)),
        player_gltf: Some(asset_server.load(PLAYER_GLB)),
        player_animation_gltfs,
        // 空は skybox.glb があればGLB、なければパノラマテクスチャを読み込む。
        sky_texture: (!skybox_uses_glb()).then(|| asset_server.load(SKY_PANORAMA_TEXTURE)),
        sky_gltf: skybox_uses_glb().then(|| asset_server.load(SKY_GLB)),
        sword_gltf: Some(asset_server.load(SWORD_GLB)),
        ui_font: Some(asset_server.load(UI_FONT)),
        jp_font: Some(asset_server.load(JP_FONT)),
    };
    (
        handles,
        BASE_ASSET_COUNT + PLAYER_ANIMATION_GLBS.len(),
    )
}

/// 必須アセットのうちロード済みの数を数える。
fn count_loaded_assets(
    handles: &LoadingAssetHandles,
    gltfs: &Assets<Gltf>,
    images: &Assets<Image>,
    fonts: &Assets<Font>,
) -> usize {
    let mut loaded_count = 0;

    for gltf in [
        &handles.map_gltf,
        &handles.map_col_gltf,
        &handles.dragon_gltf,
        &handles.player_gltf,
        &handles.sky_gltf,
        &handles.sword_gltf,
    ]
    .into_iter()
    .flatten()
    {
        if gltfs.get(gltf).is_some() {
            loaded_count += 1;
        }
    }
    loaded_count += handles
        .player_animation_gltfs
        .iter()
        .filter(|handle| gltfs.get(*handle).is_some())
        .count();
    if let Some(ref handle) = handles.sky_texture
        && images.get(handle).is_some()
    {
        loaded_count += 1;
    }
    for font in [&handles.ui_font, &handles.jp_font].into_iter().flatten() {
        if fonts.get(font).is_some() {
            loaded_count += 1;
        }
    }
    loaded_count
}

/// Bootステート：ウィンドウを出さずにゲーム用アセットを読み込む。
/// 完了したらウィンドウを表示して StartMenu へ進む。
fn setup_boot_asset_load(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
) {
    let (handles, total_assets) = request_game_assets(&asset_server);
    commands.init_resource::<LoadingProgress>();
    commands.insert_resource(LoadingProgress {
        total_assets,
        loaded_assets: 0,
    });
    commands.insert_resource(handles);
}

fn check_boot_asset_load(
    asset_handles: Res<LoadingAssetHandles>,
    mut loading_progress: ResMut<LoadingProgress>,
    mut next_state: ResMut<NextState<AppState>>,
    mut windows: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
    gltfs: Res<Assets<Gltf>>,
    images: Res<Assets<Image>>,
    fonts: Res<Assets<Font>>,
) {
    let loaded_count =
        count_loaded_assets(&asset_handles, &gltfs, &images, &fonts);
    loading_progress.loaded_assets = loaded_count;

    if loaded_count < loading_progress.total_assets {
        return;
    }

    // 読み込み完了：非表示にしていたウィンドウを表示して
    // 最大化し、スタートメニューへ進む。
    if let Ok(mut window) = windows.single_mut() {
        window.visible = true;
        window.set_maximized(true);
    }
    next_state.set(AppState::StartMenu);
}

fn update_loading_video(
    time: Res<Time>,
    mut images: ResMut<Assets<Image>>,
    mut video: Option<ResMut<LoadingVideo>>,
) {
    let Some(video) = video.as_mut() else {
        return;
    };
    if video.finished {
        return;
    }

    // stream が None なら終了フラグだけ立てる
    if video.stream.is_none() {
        video.finished = true;
        return;
    }

    // アセットは Boot で読み込み済みなので、動画は等倍速で
    // 最後まで再生するだけの「形だけ」の演出。
    let mut scratch = std::mem::take(&mut video.scratch);
    {
        let stream = video.stream.as_mut().unwrap();
        stream.advance(time.delta_secs(), 1.0, &mut scratch);
        video.finished = stream.finished;
    }
    video.scratch = scratch;

    // image にフレームデータを書き込む
    let image_handle = video.image.clone();
    if let Some(mut image) = images.get_mut(&image_handle)
        && let Some(data) = image.data.as_mut()
        && data.len() == video.scratch.len()
    {
        data.copy_from_slice(&video.scratch);
    }
}

/// Loadingステートを離れた時に読み込みUIを削除する。
fn cleanup_loading_screen(mut commands: Commands, roots: Query<Entity, With<LoadingScreenRoot>>) {
    commands.remove_resource::<LoadingVideo>();
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

/// 要求したシーンアセットがすべて利用可能になるまでアプリをLoadingに留める。
fn check_asset_loading(
    asset_handles: Res<LoadingAssetHandles>,
    mut loading_progress: ResMut<LoadingProgress>,
    mut next_state: ResMut<NextState<AppState>>,
    gltfs: Res<Assets<Gltf>>,
    images: Res<Assets<Image>>,
    fonts: Res<Assets<Font>>,
    mut video: Option<ResMut<LoadingVideo>>,
) {
    let loaded_count = count_loaded_assets(&asset_handles, &gltfs, &images, &fonts);
    loading_progress.loaded_assets = loaded_count;

    // 必須アセットがすべて揃ったら動画のループを止める。
    // 動画は残りを高速で再生しきってから finished になり、
    // その時点で初めて InGame へ遷移する（mp4 の途中で
    // マップへ行かない）。
    if loaded_count >= loading_progress.total_assets
        && let Some(video) = video.as_mut()
        && let Some(stream) = video.stream.as_mut()
    {
        stream.loop_playback = false;
    }

    let video_finished = video.as_ref().is_none_or(|video| video.finished);
    if loaded_count >= loading_progress.total_assets && video_finished {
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
