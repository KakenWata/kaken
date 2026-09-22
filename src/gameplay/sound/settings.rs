use crate::menu::settings::GameSettings;
use bevy::prelude::*;

#[derive(Resource)]
pub struct SoundSettings {
    pub master_volume: f32,
    pub sfx_volume: f32,
    pub music_volume: f32,
    pub enabled: bool,
}

impl SoundSettings {
    /// Volume at which SFX are played. Master volume is baked in so play
    /// functions only need to read `sfx_volume`.
    pub fn from_game_settings(settings: &GameSettings) -> Self {
        Self {
            master_volume: settings.master_volume,
            sfx_volume: settings.master_volume * settings.sfx_volume,
            music_volume: settings.master_volume * settings.bgm_volume,
            enabled: settings.sound_enabled,
        }
    }

    pub fn sync_from_game_settings(&mut self, settings: &GameSettings) {
        self.master_volume = settings.master_volume;
        self.sfx_volume = settings.master_volume * settings.sfx_volume;
        self.music_volume = settings.master_volume * settings.bgm_volume;
        self.enabled = settings.sound_enabled;
    }
}

pub fn init_sound_settings(
    settings: Res<GameSettings>,
    mut commands: Commands,
) {
    commands.insert_resource(SoundSettings::from_game_settings(&settings));
}

pub fn sync_sound_settings_from_game_settings(
    settings: Res<GameSettings>,
    mut sound_settings: ResMut<SoundSettings>,
) {
    sound_settings.sync_from_game_settings(&settings);
}
