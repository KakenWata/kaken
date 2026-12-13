use bevy::prelude::*;
use bevy_kira_audio::AudioSource as KiraAudioSource;

#[derive(Resource)]
pub struct SoundAssets {
    pub bgm: Handle<KiraAudioSource>,
    /// ドラゴン戦闘中に使うBGM（sound/gameBGM.mp3）。
    pub bgm_combat: Handle<KiraAudioSource>,

    // プレイヤーの効果音
    pub player_footstep_stone: Vec<Handle<KiraAudioSource>>,
    pub player_footstep_ground: Vec<Handle<KiraAudioSource>>,
    pub player_sword_swing: Vec<Handle<KiraAudioSource>>,
    pub player_sword_summon: Vec<Handle<KiraAudioSource>>,
    pub player_sword_guard: Handle<KiraAudioSource>,
    pub player_ice_sword_fly: Handle<KiraAudioSource>,
    pub player_jump: Handle<KiraAudioSource>,
    pub player_dodge: Handle<KiraAudioSource>,
    pub player_hurt: Handle<KiraAudioSource>,
    pub player_landing: Handle<KiraAudioSource>,

    // ドラゴンの効果音
    pub dragon_footstep: Handle<KiraAudioSource>,
    pub dragon_roar: Vec<Handle<KiraAudioSource>>,
    pub dragon_fire: Vec<Handle<KiraAudioSource>>,
    pub dragon_breath: Vec<Handle<KiraAudioSource>>,

    // 戦闘の効果音
    pub combat_guard: Vec<Handle<KiraAudioSource>>,
    pub combat_sword_hit: Handle<KiraAudioSource>,
    pub combat_ice: Handle<KiraAudioSource>,
    pub combat_wind_cut: Handle<KiraAudioSource>,
    pub combat_parry: Vec<Handle<KiraAudioSource>>,

    // 環境音
    pub environment_grass_field: Vec<Handle<KiraAudioSource>>,

    // UIの効果音
    pub ui_menu_decide: Handle<KiraAudioSource>,
    pub ui_menu_back: Handle<KiraAudioSource>,
    pub ui_menu_hover: Handle<KiraAudioSource>,
}

impl Default for SoundAssets {
    fn default() -> Self {
        Self {
            bgm: Handle::default(),
            bgm_combat: Handle::default(),
            player_footstep_stone: Vec::new(),
            player_footstep_ground: Vec::new(),
            player_sword_swing: Vec::new(),
            player_sword_summon: Vec::new(),
            player_sword_guard: Handle::default(),
            player_ice_sword_fly: Handle::default(),
            player_jump: Handle::default(),
            player_dodge: Handle::default(),
            player_hurt: Handle::default(),
            player_landing: Handle::default(),
            dragon_footstep: Handle::default(),
            dragon_roar: Vec::new(),
            dragon_fire: Vec::new(),
            dragon_breath: Vec::new(),
            combat_guard: Vec::new(),
            combat_sword_hit: Handle::default(),
            combat_ice: Handle::default(),
            combat_wind_cut: Handle::default(),
            combat_parry: Vec::new(),
            environment_grass_field: Vec::new(),
            ui_menu_decide: Handle::default(),
            ui_menu_back: Handle::default(),
            ui_menu_hover: Handle::default(),
        }
    }
}

pub fn load_sounds(mut commands: Commands, asset_server: Res<AssetServer>) {
    let sound_assets = SoundAssets {
        bgm: asset_server.load("sound/bgm.wav"),
        bgm_combat: asset_server.load("sound/gameBGM.mp3"),

        // プレイヤーの効果音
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
        player_jump: asset_server.load("sound/player_jump.wav"),
        player_dodge: asset_server.load("sound/player_dodge.wav"),
        player_hurt: asset_server.load("sound/player_hurt.wav"),
        player_landing: asset_server.load("sound/player_landing_1.wav"),

        // ドラゴンの効果音
        dragon_footstep: asset_server.load("sound/dragon_footstep_1.wav"),
        dragon_roar: vec![asset_server.load("sound/dragon_roar.wav")],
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

        // 戦闘の効果音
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
            asset_server.load("sound/combat_parry_3.wav"),
        ],

        // 環境音
        environment_grass_field: vec![
            asset_server.load("sound/environment_grass_field_1.wav"),
            asset_server.load("sound/environment_grass_field_2.wav"),
            asset_server.load("sound/environment_grass_field_3.wav"),
            asset_server.load("sound/environment_grass_field_4.wav"),
            asset_server.load("sound/environment_ambience_1.wav"),
        ],

        // UIの効果音
        ui_menu_decide: asset_server.load("sound/ui_menu_select.wav"),
        ui_menu_back: asset_server.load("sound/ui_menu_back.wav"),
        ui_menu_hover: asset_server.load("sound/ui_menu_hover.wav"),
    };

    commands.insert_resource(sound_assets);
}
