use bevy::prelude::*;
use bevy_kira_audio::AudioSource as KiraAudioSource;

#[derive(Resource)]
pub struct SoundAssets {
    pub bgm: Handle<KiraAudioSource>,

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

impl Default for SoundAssets {
    fn default() -> Self {
        Self {
            bgm: Handle::default(),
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

pub fn load_sounds(mut commands: Commands, asset_server: Res<AssetServer>) {
    let sound_assets = SoundAssets {
        bgm: asset_server.load("sound/bgm.mp3"),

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
}
