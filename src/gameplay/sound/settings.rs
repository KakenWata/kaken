use crate::menu::settings::GameSettings;
use bevy::prelude::*;

const MIN_AUDIBLE_VOLUME_DB: f32 = -60.0;

pub fn volume_amplitude_to_decibels(amplitude: f32) -> f32 {
    let amplitude = if amplitude.is_finite() {
        amplitude.clamp(0.0, 1.0)
    } else {
        0.0
    };

    if amplitude == 0.0 {
        MIN_AUDIBLE_VOLUME_DB
    } else {
        (20.0 * amplitude.log10()).max(MIN_AUDIBLE_VOLUME_DB)
    }
}

#[derive(Resource)]
pub struct SoundSettings {
    pub master_volume: f32,
    pub sfx_volume: f32,
    pub music_volume: f32,
    pub ambient_volume: f32,
    pub enabled: bool,
}

impl SoundSettings {
    /// SFXの再生音量。マスター音量は焼き込み済みなので、
    /// 再生関数は `sfx_volume` だけを読めばよい。
    pub fn from_game_settings(settings: &GameSettings) -> Self {
        Self {
            master_volume: settings.master_volume,
            sfx_volume: settings.master_volume * settings.sfx_volume,
            music_volume: settings.master_volume * settings.bgm_volume,
            ambient_volume: settings.master_volume * settings.ambient_volume,
            enabled: settings.sound_enabled,
        }
    }

    pub fn sync_from_game_settings(&mut self, settings: &GameSettings) {
        self.master_volume = settings.master_volume;
        self.sfx_volume = settings.master_volume * settings.sfx_volume;
        self.music_volume = settings.master_volume * settings.bgm_volume;
        self.ambient_volume = settings.master_volume * settings.ambient_volume;
        self.enabled = settings.sound_enabled;
    }

    pub fn sfx_volume_decibels(&self) -> f32 {
        volume_amplitude_to_decibels(self.sfx_volume)
    }

    pub fn music_volume_decibels(&self) -> f32 {
        volume_amplitude_to_decibels(self.music_volume)
    }

    pub fn ambient_volume_decibels(&self) -> f32 {
        volume_amplitude_to_decibels(self.ambient_volume)
    }
}

pub fn init_sound_settings(settings: Res<GameSettings>, mut commands: Commands) {
    commands.insert_resource(SoundSettings::from_game_settings(&settings));
}

pub fn sync_sound_settings_from_game_settings(
    settings: Res<GameSettings>,
    mut sound_settings: ResMut<SoundSettings>,
) {
    sound_settings.sync_from_game_settings(&settings);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_linear_amplitude_to_decibels_for_kira() {
        assert_eq!(volume_amplitude_to_decibels(1.0), 0.0);
        assert!((volume_amplitude_to_decibels(0.5) + 6.0206).abs() < 0.001);
        assert_eq!(volume_amplitude_to_decibels(0.1), -20.0);
        assert_eq!(volume_amplitude_to_decibels(0.0), MIN_AUDIBLE_VOLUME_DB);
    }

    #[test]
    fn volume_conversion_clamps_invalid_and_out_of_range_values() {
        assert_eq!(volume_amplitude_to_decibels(2.0), 0.0);
        assert_eq!(volume_amplitude_to_decibels(-1.0), MIN_AUDIBLE_VOLUME_DB);
        assert_eq!(
            volume_amplitude_to_decibels(f32::NAN),
            MIN_AUDIBLE_VOLUME_DB
        );
    }
}
