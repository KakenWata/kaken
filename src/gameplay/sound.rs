use crate::menu::settings::GameSettings;
use bevy::prelude::*;
use bevy_kira_audio::AudioSource as KiraAudioSource;
use bevy_kira_audio::prelude::*;
use rand::seq::SliceRandom;

#[derive(Resource)]
pub struct SoundAssets {
    // Player sounds
    pub player_footstep_stone: Vec<Handle<KiraAudioSource>>,
    pub player_footstep_ground: Vec<Handle<KiraAudioSource>>,
    pub player_sword_swing: Vec<Handle<KiraAudioSource>>,
    pub player_sword_summon: Vec<Handle<KiraAudioSource>>,
    pub player_sword_guard: Handle<KiraAudioSource>,
    pub player_ice_sword_fly: Handle<KiraAudioSource>,

    // Dragon sounds
    pub dragon_footstep: Handle<KiraAudioSource>,
    pub dragon_fire: Vec<Handle<KiraAudioSource>>,
    pub dragon_breath: Vec<Handle<KiraAudioSource>>,

    // Combat sounds
    pub combat_guard: Vec<Handle<KiraAudioSource>>,
    pub combat_sword_hit: Handle<KiraAudioSource>,
    pub combat_ice: Handle<KiraAudioSource>,
    pub combat_wind_cut: Handle<KiraAudioSource>,
    pub combat_parry: Vec<Handle<KiraAudioSource>>,

    // Environment sounds
    pub environment_grass: Handle<KiraAudioSource>,
    pub environment_grass_field: Vec<Handle<KiraAudioSource>>,
    pub environment_cloth: Handle<KiraAudioSource>,

    // UI sounds
    pub ui_menu_decide: Handle<KiraAudioSource>,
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
}

impl Default for SoundAssets {
    fn default() -> Self {
        Self {
            player_footstep_stone: Vec::new(),
            player_footstep_ground: Vec::new(),
            player_sword_swing: Vec::new(),
            player_sword_summon: Vec::new(),
            player_sword_guard: Handle::default(),
            player_ice_sword_fly: Handle::default(),
            dragon_footstep: Handle::default(),
            dragon_fire: Vec::new(),
            dragon_breath: Vec::new(),
            combat_guard: Vec::new(),
            combat_sword_hit: Handle::default(),
            combat_ice: Handle::default(),
            combat_wind_cut: Handle::default(),
            combat_parry: Vec::new(),
            environment_grass: Handle::default(),
            environment_grass_field: Vec::new(),
            environment_cloth: Handle::default(),
            ui_menu_decide: Handle::default(),
        }
    }
}
pub struct SoundPlugin;
impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(AudioPlugin)
            .add_systems(Startup, load_sounds)
            .add_systems(
                Update,
                sync_sound_settings_from_game_settings.run_if(resource_changed::<GameSettings>),
            );
    }
}

fn load_sounds(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    settings: Res<GameSettings>,
) {
    let sound_assets = SoundAssets {
        // Player sounds
        player_footstep_stone: vec![
            asset_server.load("sound/player_footstep_stone_1.wav"),
            asset_server.load("sound/player_footstep_stone_2.wav"),
            asset_server.load("sound/player_footstep_stone_3.wav"),
        ],
        player_footstep_ground: vec![
            asset_server.load("sound/player_footstep_ground_1.wav"),
            asset_server.load("sound/player_footstep_ground_2.wav"),
            asset_server.load("sound/player_footstep_ground_3.wav"),
        ],
        player_sword_swing: vec![
            asset_server.load("sound/player_sword_swing_1.wav"),
            asset_server.load("sound/player_sword_swing_2.wav"),
            asset_server.load("sound/player_sword_swing_3.wav"),
            asset_server.load("sound/player_sword_swing_4.wav"),
        ],
        player_sword_summon: vec![
            asset_server.load("sound/player_sword_summon_1.wav"),
            asset_server.load("sound/player_sword_summon_2.wav"),
            asset_server.load("sound/player_sword_summon_3.wav"),
        ],
        player_sword_guard: asset_server.load("sound/player_sword_guard_1.wav"),
        player_ice_sword_fly: asset_server.load("sound/player_ice_sword_fly_1.wav"),

        // Dragon sounds
        dragon_footstep: asset_server.load("sound/dragon_footstep_1.wav"),
        dragon_fire: vec![
            asset_server.load("sound/dragon_fire_1.wav"),
            asset_server.load("sound/dragon_fire_2.wav"),
        ],
        dragon_breath: vec![
            asset_server.load("sound/dragon_breath_1.wav"),
            asset_server.load("sound/dragon_breath_2.wav"),
            asset_server.load("sound/dragon_breath_3.wav"),
            asset_server.load("sound/dragon_breath_4.wav"),
        ],

        // Combat sounds
        combat_guard: vec![
            asset_server.load("sound/combat_guard_1.wav"),
            asset_server.load("sound/combat_guard_2.wav"),
        ],
        combat_sword_hit: asset_server.load("sound/combat_sword_hit_1.wav"),
        combat_ice: asset_server.load("sound/combat_ice_1.wav"),
        combat_wind_cut: asset_server.load("sound/combat_wind_cut_1.wav"),
        combat_parry: vec![
            asset_server.load("sound/combat_parry_1.wav"),
            asset_server.load("sound/combat_parry_2.wav"),
        ],

        // Environment sounds
        environment_grass: asset_server.load("sound/environment_grass_1.wav"),
        environment_grass_field: vec![
            asset_server.load("sound/environment_grass_field_1.wav"),
            asset_server.load("sound/environment_grass_field_2.wav"),
            asset_server.load("sound/environment_grass_field_3.wav"),
            asset_server.load("sound/environment_grass_field_4.wav"),
        ],
        environment_cloth: asset_server.load("sound/environment_cloth_1.wav"),

        // UI sounds
        ui_menu_decide: asset_server.load("sound/ui_menu_select.wav"),
    };

    commands.insert_resource(sound_assets);
    commands.insert_resource(SoundSettings::from_game_settings(&settings));
}

pub fn sync_sound_settings_from_game_settings(
    settings: Res<GameSettings>,
    mut sound_settings: ResMut<SoundSettings>,
) {
    sound_settings.sync_from_game_settings(&settings);
}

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
            .with_volume(sound_settings.sfx_volume);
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
            .with_volume(sound_settings.sfx_volume);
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
            .with_volume(sound_settings.sfx_volume);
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
            .with_volume(sound_settings.sfx_volume);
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
        .with_volume(sound_settings.sfx_volume);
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
        .with_volume(sound_settings.sfx_volume);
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
        .with_volume(sound_settings.sfx_volume);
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
            .with_volume(sound_settings.sfx_volume);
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
            .with_volume(sound_settings.sfx_volume);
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
            .with_volume(sound_settings.sfx_volume);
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
        .with_volume(sound_settings.sfx_volume);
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
        .with_volume(sound_settings.sfx_volume);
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
        .with_volume(sound_settings.sfx_volume);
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
            .with_volume(sound_settings.sfx_volume);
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
        .with_volume(sound_settings.sfx_volume);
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
            .with_volume(sound_settings.sfx_volume);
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
        .with_volume(sound_settings.sfx_volume);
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
        .with_volume(sound_settings.sfx_volume);
}
