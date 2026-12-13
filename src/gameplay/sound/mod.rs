pub mod assets;
pub mod playback;
pub mod settings;

pub use assets::*;
pub use playback::*;
pub use settings::*;

use bevy::prelude::*;
use bevy_kira_audio::prelude::{Audio, AudioApp, AudioChannel, AudioControl};
use bevy_kira_audio::{AudioPlugin, AudioSource};
use rand::Rng;

#[derive(Resource)]
pub struct BgmChannel;

/// ドラゴン戦闘中BGMの切り替え状態を追跡する。
#[derive(Resource, Default)]
pub struct BattleBgmState {
    /// 現在 combat BGM を再生中かどうか。
    pub combat: bool,
}

/// grass_card への近接判定と環境音の再生間隔を管理するタイマー。
#[derive(Resource)]
pub struct GrassAmbienceState {
    /// 近接スキャンの間隔(秒)。
    check_timer: Timer,
    /// 次に環境音を再生できるまでのタイマー。
    /// 終了していれば再生可能。
    play_timer: Timer,
}

impl Default for GrassAmbienceState {
    fn default() -> Self {
        Self {
            check_timer: Timer::from_seconds(0.25, TimerMode::Repeating),
            play_timer: Timer::from_seconds(0.0, TimerMode::Once),
        }
    }
}

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(AudioPlugin)
            .init_asset::<AudioSource>()
            .add_audio_channel::<BgmChannel>()
            .add_systems(
                Startup,
                (
                    settings::init_sound_settings,
                    assets::load_sounds,
                    start_bgm,
                )
                    .chain(),
            )
            .init_resource::<GrassAmbienceState>()
            .init_resource::<BattleBgmState>()
            .add_systems(Update, playback::ui_decide_sound)
            .add_systems(Update, playback::ui_hover_sound)
            .add_systems(
                Update,
                playback::player_action_sounds.run_if(in_state(crate::AppState::InGame)),
            )
            .add_systems(
                Update,
                play_grass_card_ambience.run_if(in_state(crate::AppState::InGame)),
            )
            .add_systems(
                Update,
                sync_battle_bgm.run_if(in_state(crate::AppState::InGame)),
            )
            .add_systems(
                Update,
                (
                    settings::sync_sound_settings_from_game_settings,
                    sync_bgm_volume,
                )
                    .chain()
                    .run_if(resource_changed::<crate::menu::settings::GameSettings>),
            )
            // ポーズ中の設定変更で音量が一時的に戻らないよう、
            // sync_bgm_volume の後に必ず再評価させる。
            .add_systems(Update, sync_bgm_pause.after(sync_bgm_volume));
    }
}

fn bgm_volume_db(sound_settings: &SoundSettings) -> f32 {
    if sound_settings.enabled {
        sound_settings.music_volume_decibels()
    } else {
        volume_amplitude_to_decibels(0.0)
    }
}

fn start_bgm(
    sound_assets: Res<SoundAssets>,
    sound_settings: Res<SoundSettings>,
    bgm: Res<AudioChannel<BgmChannel>>,
) {
    bgm.play(sound_assets.bgm.clone())
        .looped()
        .with_volume(bgm_volume_db(&sound_settings));
}

/// ドラゴンが出現している間は戦闘BGM（gameBGM.mp3）に切り替え、
/// 倒す/消えると通常BGM（bgm.wav）へ戻す。
/// `constants::BATTLE_BGM` でON/OFF可能。
fn sync_battle_bgm(
    dragon_query: Query<(), With<crate::gameplay::Dragon>>,
    sound_assets: Res<SoundAssets>,
    sound_settings: Res<SoundSettings>,
    bgm: Res<AudioChannel<BgmChannel>>,
    mut state: ResMut<BattleBgmState>,
) {
    if !crate::gameplay::constants::BATTLE_BGM {
        return;
    }
    let combat = !dragon_query.is_empty();
    if combat == state.combat {
        return;
    }
    state.combat = combat;
    let track = if combat {
        &sound_assets.bgm_combat
    } else {
        &sound_assets.bgm
    };
    bgm.stop();
    bgm.play(track.clone())
        .looped()
        .with_volume(bgm_volume_db(&sound_settings));
}

/// grass_card の環境音が聞こえる距離。
const GRASS_CARD_SOUND_RADIUS: f32 = 3.5;

/// grass_card(草むらオブジェクト)の近くを通ると草原の環境音を鳴らす。
/// 0.25 秒ごとにプレイヤーとの距離をスキャンし、
/// 近くにいる間は 1.5〜3.5 秒のランダム間隔で再生する。
/// ポーズメニュー中も再生を続ける(環境音はゲームワールドの
/// 凍結対象ではない)。
fn play_grass_card_ambience(
    time: Res<Time>,
    player_query: Query<&GlobalTransform, With<crate::gameplay::Player>>,
    named_query: Query<(&Name, &GlobalTransform), Without<crate::gameplay::Player>>,
    sound_assets: Res<SoundAssets>,
    sound_settings: Res<SoundSettings>,
    audio: Res<Audio>,
    mut state: ResMut<GrassAmbienceState>,
) {
    state.check_timer.tick(time.delta());
    state.play_timer.tick(time.delta());

    if !state.check_timer.just_finished() {
        return;
    }

    let Ok(player_transform) = player_query.single() else {
        return;
    };
    let player_position = player_transform.translation();

    let near_grass_card = named_query.iter().any(|(name, transform)| {
        name.as_str().to_ascii_lowercase().contains("grass_card")
            && transform
                .translation()
                .distance_squared(player_position)
                < GRASS_CARD_SOUND_RADIUS * GRASS_CARD_SOUND_RADIUS
    });

    if !near_grass_card {
        return;
    }

    if !state.play_timer.is_finished() {
        return;
    }

    playback::play_environment_grass_field(&sound_assets, &sound_settings, &audio);

    state.play_timer.set_duration(std::time::Duration::from_secs_f32(
        rand::thread_rng().gen_range(1.5..3.5),
    ));
    state.play_timer.reset();
}

fn sync_bgm_volume(sound_settings: Res<SoundSettings>, bgm: Res<AudioChannel<BgmChannel>>) {
    let volume_db = if sound_settings.enabled {
        sound_settings.music_volume_decibels()
    } else {
        volume_amplitude_to_decibels(0.0)
    };
    bgm.set_volume(volume_db);
}

/// ポーズメニュー表示中にBGMをミュートする。
/// `GameSettings::bgm_pause_enabled` でON/OFF可能（デフォルトON）。
/// ポーズ解除・設定変更・InGame離脱のいずれでも適切な音量へ戻す。
fn sync_bgm_pause(
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    game_settings: Res<crate::menu::settings::GameSettings>,
    sound_settings: Res<SoundSettings>,
    bgm: Res<AudioChannel<BgmChannel>>,
) {
    if !pause_menu.is_changed() && !game_settings.is_changed() {
        return;
    }
    let paused = pause_menu.open && game_settings.bgm_pause_enabled;
    let volume_db = if paused || !sound_settings.enabled {
        volume_amplitude_to_decibels(0.0)
    } else {
        sound_settings.music_volume_decibels()
    };
    bgm.set_volume(volume_db);
}
