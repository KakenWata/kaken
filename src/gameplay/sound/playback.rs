use bevy::prelude::*;
use bevy_kira_audio::prelude::*;
use rand::seq::SliceRandom;

use super::{SoundAssets, SoundSettings};

pub fn play_footstep_stone(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    if let Some(sound) = sound_assets
        .player_footstep_stone
        .choose(&mut rand::thread_rng())
    {
        audio
            .play(sound.clone())
            .with_volume(sound_settings.sfx_volume_decibels());
    }
}

pub fn play_footstep_ground(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    if let Some(sound) = sound_assets
        .player_footstep_ground
        .choose(&mut rand::thread_rng())
    {
        audio
            .play(sound.clone())
            .with_volume(sound_settings.sfx_volume_decibels());
    }
}

pub fn play_sword_swing(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    if let Some(sound) = sound_assets
        .player_sword_swing
        .choose(&mut rand::thread_rng())
    {
        audio
            .play(sound.clone())
            .with_volume(sound_settings.sfx_volume_decibels());
    }
}

pub fn play_sword_summon(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    if let Some(sound) = sound_assets
        .player_sword_summon
        .choose(&mut rand::thread_rng())
    {
        audio
            .play(sound.clone())
            .with_volume(sound_settings.sfx_volume_decibels());
    }
}

pub fn play_sword_guard(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    audio
        .play(sound_assets.player_sword_guard.clone())
        .with_volume(sound_settings.sfx_volume_decibels());
}

pub fn play_ice_sword_fly(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    audio
        .play(sound_assets.player_ice_sword_fly.clone())
        .with_volume(sound_settings.sfx_volume_decibels());
}

pub fn play_dragon_footstep(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    audio
        .play(sound_assets.dragon_footstep.clone())
        .with_volume(sound_settings.sfx_volume_decibels());
}

pub fn play_dragon_fire(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    if let Some(sound) = sound_assets.dragon_fire.choose(&mut rand::thread_rng()) {
        audio
            .play(sound.clone())
            .with_volume(sound_settings.sfx_volume_decibels());
    }
}

pub fn play_dragon_breath(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    if let Some(sound) = sound_assets.dragon_breath.choose(&mut rand::thread_rng()) {
        audio
            .play(sound.clone())
            .with_volume(sound_settings.sfx_volume_decibels());
    }
}

pub fn play_combat_guard(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    if let Some(sound) = sound_assets.combat_guard.choose(&mut rand::thread_rng()) {
        audio
            .play(sound.clone())
            .with_volume(sound_settings.sfx_volume_decibels());
    }
}

pub fn play_combat_sword_hit(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    audio
        .play(sound_assets.combat_sword_hit.clone())
        .with_volume(sound_settings.sfx_volume_decibels());
}

pub fn play_combat_ice(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    audio
        .play(sound_assets.combat_ice.clone())
        .with_volume(sound_settings.sfx_volume_decibels());
}

pub fn play_combat_wind_cut(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    audio
        .play(sound_assets.combat_wind_cut.clone())
        .with_volume(sound_settings.sfx_volume_decibels());
}

pub fn play_combat_parry(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    if let Some(sound) = sound_assets.combat_parry.choose(&mut rand::thread_rng()) {
        audio
            .play(sound.clone())
            .with_volume(sound_settings.sfx_volume_decibels());
    }
}

pub fn play_environment_grass(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    audio
        .play(sound_assets.environment_grass.clone())
        .with_volume(sound_settings.sfx_volume_decibels());
}

pub fn play_environment_grass_field(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    if let Some(sound) = sound_assets
        .environment_grass_field
        .choose(&mut rand::thread_rng())
    {
        audio
            .play(sound.clone())
            .with_volume(sound_settings.sfx_volume_decibels());
    }
}

pub fn play_environment_cloth(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    audio
        .play(sound_assets.environment_cloth.clone())
        .with_volume(sound_settings.sfx_volume_decibels());
}

pub fn play_ui_menu_decide(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    audio
        .play(sound_assets.ui_menu_decide.clone())
        .with_volume(sound_settings.sfx_volume_decibels());
}
