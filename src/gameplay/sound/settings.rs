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

    pub fn sfx_volume_decibels(&self) -> f32 {
        volume_amplitude_to_decibels(self.sfx_volume)
    }

    pub fn music_volume_decibels(&self) -> f32 {
        volume_amplitude_to_decibels(self.music_volume)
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
