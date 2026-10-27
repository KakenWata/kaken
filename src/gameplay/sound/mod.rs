pub mod assets;
pub mod playback;
pub mod settings;

pub use assets::*;
pub use playback::*;
pub use settings::*;

use bevy::prelude::*;
use bevy_kira_audio::prelude::{AudioApp, AudioChannel, AudioControl};
use bevy_kira_audio::{AudioPlugin, AudioSource};

#[derive(Resource)]
pub struct BgmChannel;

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
            .add_systems(
                Update,
                (
                    settings::sync_sound_settings_from_game_settings,
                    sync_bgm_volume,
                )
                    .chain()
                    .run_if(resource_changed::<crate::menu::settings::GameSettings>),
            );
    }
}

fn start_bgm(
    sound_assets: Res<SoundAssets>,
    sound_settings: Res<SoundSettings>,
    bgm: Res<AudioChannel<BgmChannel>>,
) {
    let volume_db = if sound_settings.enabled {
        sound_settings.music_volume_decibels()
    } else {
        volume_amplitude_to_decibels(0.0)
    };
    bgm.play(sound_assets.bgm.clone())
        .looped()
        .with_volume(volume_db);
}

fn sync_bgm_volume(sound_settings: Res<SoundSettings>, bgm: Res<AudioChannel<BgmChannel>>) {
    let volume_db = if sound_settings.enabled {
        sound_settings.music_volume_decibels()
    } else {
        volume_amplitude_to_decibels(0.0)
    };
    bgm.set_volume(volume_db);
}
