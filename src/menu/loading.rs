use crate::gameplay::{
    DRAGON_GLTF, JP_FONT, MAP_COL_GLB, MAP_GLB, PLAYER_ANIMATION_GLBS, PLAYER_GLB, SKY_GLB,
    SKY_PMREM_EXR, SWORD_GLB, UI_FONT, skybox_uses_glb,
};
use crate::menu::video::{self, LoadingVideoStream};
use crate::{AppState, UiFont};
use bevy::asset::RenderAssetUsages;
use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
#[cfg(test)]
use bevy::state::app::StatesPlugin;

pub struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), setup_loading_screen)
            .add_systems(
                Update,
                (
                    update_loading_progress,
                    update_loading_video,
                    check_asset_loading,
                )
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
    sky_exr: Option<Handle<Image>>,
    sky_gltf: Option<Handle<Gltf>>,
    sword_gltf: Option<Handle<Gltf>>,
    ui_font: Option<Handle<Font>>,
    jp_font: Option<Handle<Font>>,
}

#[derive(Component)]
struct LoadingScreenRoot;

#[derive(Component)]
struct ProgressText;

#[derive(Resource)]
struct LoadingVideo {
    image: Handle<Image>,
    stream: Option<LoadingVideoStream>,
    started_at: f32,
    finished: bool,
    scratch: Vec<u8>,
}

/// ゲームプレイに必要な全アセットを要求し、読み込みUIを生成する。
fn setup_loading_screen(
    mut commands: Commands,
    ui_font: Res<UiFont>,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    time: Res<Time>,
) {
    commands.spawn((LoadingScreenRoot, Camera2d::default()));

    const ACCENT: Color = Color::srgb(0.35, 0.72, 0.95);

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
        started_at: time.elapsed_secs(),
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

            parent.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(36.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![(
                    Text::new("0%"),
                    TextFont {
                        font: FontSource::Handle(ui_font.0.clone()),
                        font_size: FontSize::Px(18.0),
                        ..default()
                    },
                    TextColor(ACCENT),
                    ProgressText,
                )],
            ));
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
        // 空は skybox.glb があればGLB、なければEXRを読み込む。
        sky_exr: (!skybox_uses_glb()).then(|| asset_server.load(SKY_PMREM_EXR)),
        sky_gltf: skybox_uses_glb().then(|| asset_server.load(SKY_GLB)),
        sword_gltf: Some(asset_server.load(SWORD_GLB)),
        ui_font: Some(asset_server.load(UI_FONT)),
        jp_font: Some(asset_server.load(JP_FONT)),
    });
}

/// 読み込みが完了した必須アセットの数を表示する。
fn update_loading_progress(
    loading_progress: Res<LoadingProgress>,
    mut progress_text_query: Query<&mut Text, With<ProgressText>>,
) {
    if loading_progress.total_assets == 0 {
        return;
    }

    let percentage =
        (loading_progress.loaded_assets as f32 / loading_progress.total_assets as f32) * 100.0;
    let percentage = percentage.min(100.0);

    if let Ok(mut text) = progress_text_query.single_mut() {
        text.0 = format!("{:.0}%", percentage);
    }
}

fn update_loading_video(
    time: Res<Time>,
    loading_progress: Res<LoadingProgress>,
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

    // stream の借用スコープを限定し、advance に必要な値を計算する
    let started_at = video.started_at;
    let elapsed = (time.elapsed_secs() - started_at).max(0.0);
    let (duration, playhead) = {
        let s = video.stream.as_ref().unwrap();
        (s.duration, s.playhead)
    };
    let remaining_video = (duration - playhead).max(0.0);
    let remaining_load = video::remaining_load_seconds(
        loading_progress.loaded_assets,
        loading_progress.total_assets,
        elapsed,
        duration,
    );
    let speed = video::playback_speed(remaining_video, remaining_load);

    // scratch を swap して stream の可変借用と分離する
    let mut scratch = std::mem::take(&mut video.scratch);
    {
        let stream = video.stream.as_mut().unwrap();
        stream.advance(time.delta_secs(), speed, &mut scratch);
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
    if let Some(ref handle) = asset_handles.sky_gltf {
        if gltfs.get(handle).is_some() {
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
