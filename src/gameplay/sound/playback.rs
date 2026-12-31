use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use bevy_kira_audio::prelude::*;
use rand::seq::SliceRandom;
use std::collections::HashMap;

use super::{SoundAssets, SoundSettings};
use crate::gameplay::character::Character;
use crate::gameplay::combat::CombatState;
use crate::gameplay::{PauseMenuState, Player};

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

/// Parry whiff: the window closed without a successful deflect.
/// A quiet sword whoosh — clearly weaker than the metallic parry chime.
pub fn play_parry_whiff(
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
            .with_volume(sound_settings.sfx_volume_decibels() - 8.0);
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

/// ??????????????????????????
pub fn play_parry_cue(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    info!("[SFX] parry_cue play");
    // テレグラフSEは戦闘中の他音声に埋もれやすいため、
    // SFX基準に専用ゲインを上乗せして聴覚キューとして明確にする。
    // クリップ防止に +3dB で頭打ち（素材のピークが -1dB のため）。
    let volume_db = (sound_settings.sfx_volume_decibels()
        + crate::gameplay::constants::PARRY_CUE_EXTRA_GAIN_DB)
    .min(3.0);
    audio
        .play(sound_assets.parry_cue.clone())
        .with_volume(volume_db);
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
            .with_volume(sound_settings.ambient_volume_decibels());
    }
}

pub fn play_player_jump(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    audio
        .play(sound_assets.player_jump.clone())
        .with_volume(sound_settings.sfx_volume_decibels());
}

pub fn play_player_dodge(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    audio
        .play(sound_assets.player_dodge.clone())
        .with_volume(sound_settings.sfx_volume_decibels());
}

pub fn play_player_hurt(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    audio
        .play(sound_assets.player_hurt.clone())
        .with_volume(sound_settings.sfx_volume_decibels());
}

pub fn play_player_landing(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    audio
        .play(sound_assets.player_landing.clone())
        .with_volume(sound_settings.sfx_volume_decibels());
}

pub fn play_dragon_roar(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    if let Some(sound) = sound_assets.dragon_roar.choose(&mut rand::thread_rng()) {
        audio
            .play(sound.clone())
            .with_volume(sound_settings.sfx_volume_decibels());
    }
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

pub fn play_ui_menu_back(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    audio
        .play(sound_assets.ui_menu_back.clone())
        .with_volume(sound_settings.sfx_volume_decibels());
}

pub fn play_ui_menu_hover(
    sound_assets: &Res<SoundAssets>,
    sound_settings: &Res<SoundSettings>,
    audio: &Res<Audio>,
) {
    if !sound_settings.enabled {
        return;
    }
    audio
        .play(sound_assets.ui_menu_hover.clone())
        .with_volume(sound_settings.sfx_volume_decibels());
}

/// マウスでのボタン押下を検出してUI決定音を鳴らす。
/// メインメニュー・設定パネル・ポーズメニューなど、
/// Interaction を持つ全ての Button が対象になる。
/// キーボード決定(Enter/Space/Esc)は発生源側で個別に鳴らす。
/// SettingsBackButton は「戻る」音を別途鳴らすため除外する。
pub fn ui_decide_sound(
    buttons: Query<
        &Interaction,
        (
            Changed<Interaction>,
            With<Button>,
            Without<crate::menu::settings::SettingsBackButton>,
        ),
    >,
    sound_assets: Res<SoundAssets>,
    sound_settings: Res<SoundSettings>,
    audio: Res<Audio>,
) {
    if !buttons
        .iter()
        .any(|interaction| *interaction == Interaction::Pressed)
    {
        return;
    }
    play_ui_menu_decide(&sound_assets, &sound_settings, &audio);
}

/// ボタンへのマウスオーバーを検出してUIホバー音を鳴らす。
/// `Interaction::Hovered` への遷移時に1回だけ鳴る。
pub fn ui_hover_sound(
    buttons: Query<&Interaction, (Changed<Interaction>, With<Button>)>,
    sound_assets: Res<SoundAssets>,
    sound_settings: Res<SoundSettings>,
    audio: Res<Audio>,
) {
    if !buttons
        .iter()
        .any(|interaction| *interaction == Interaction::Hovered)
    {
        return;
    }
    play_ui_menu_hover(&sound_assets, &sound_settings, &audio);
}

// ---------------------------------------------------------------------------
// プレイヤーの行動SE（ジャンプ・回避）
// ---------------------------------------------------------------------------

/// ジャンプと判定する垂直速度のしきい値（m/s）。
/// 通常ジャンプは JUMP_SPEED=6.0、ダッシュジャンプは最大9.0。
const JUMP_SOUND_MIN_VY: f32 = 4.0;
/// この値以下からの上向き速度変化だけをジャンプとみなす。
const JUMP_SOUND_PREV_VY_MAX: f32 = 0.5;

/// ジャンプ・回避（ロール）の発生を物理状態の遷移から検出して鳴らす。
/// ジャンプは `player_move` 内の複数分岐（通常/ダッシュ/回避）で
/// 速度が立つため、入力ではなく `LinearVelocity.y` の立ち上がりで
/// 一括検出する。回避中のジャンプ成分は `CombatState::Dodging` で除外し、
/// 回避音（kaihi）と二重再生しないようにする。
pub fn player_action_sounds(
    pause_menu: Res<PauseMenuState>,
    players: Query<(Entity, &LinearVelocity, &Character), With<Player>>,
    sound_assets: Res<SoundAssets>,
    sound_settings: Res<SoundSettings>,
    audio: Res<Audio>,
    mut prev_vy: Local<HashMap<Entity, f32>>,
    mut prev_combat: Local<HashMap<Entity, CombatState>>,
) {
    if pause_menu.open {
        return;
    }

    let live: Vec<Entity> = players.iter().map(|(entity, ..)| entity).collect();
    prev_vy.retain(|entity, _| live.contains(entity));
    prev_combat.retain(|entity, _| live.contains(entity));

    for (entity, velocity, character) in &players {
        let vy = velocity.y;
        let last_vy = prev_vy.insert(entity, vy).unwrap_or(0.0);

        if last_vy <= JUMP_SOUND_PREV_VY_MAX
            && vy >= JUMP_SOUND_MIN_VY
            && character.combat_state != CombatState::Dodging
        {
            play_player_jump(&sound_assets, &sound_settings, &audio);
        }

        let last_combat = prev_combat
            .insert(entity, character.combat_state)
            .unwrap_or(character.combat_state);
        if last_combat != CombatState::Dodging && character.combat_state == CombatState::Dodging {
            play_player_dodge(&sound_assets, &sound_settings, &audio);
        }
    }
}
