//! 着地時のエフェクト：接地復帰を検出してリング状の砂煙を出す。
//!
//! `PlayerGroundProbe`（`SHARED_GROUND_PROBE` 有効時）または
//! フォールバックのレイキャストで接地状態を追跡し、
//! 「十分な時間浮いていた後に着地」した瞬間だけ
//! [`FxKind::LandingRing`] と既存の [`FxKind::Dust`] を発生させる。
//! 小さな段差の出入りやステップ登りでは発火しないよう、
//! 空中滞在時間と落下速度の両方に閾値を設けている。

use avian3d::prelude::*;
use bevy::prelude::*;
use std::collections::HashMap;

use crate::gameplay::constants::{
    MIN_GROUND_NORMAL_Y, PLAYER_COLLIDER_HALF_HEIGHT, PLAYER_GROUND_PROBE_DISTANCE,
    SHARED_GROUND_PROBE,
};
use crate::gameplay::fx::particles::{self, FxAssets, FxKind};
use crate::gameplay::ground_probe::PlayerGroundProbe;
use crate::gameplay::player::ground_stick::{
    is_player_walkable_surface, player_ground_ray_origin_with_height,
};
use crate::gameplay::ray_debug;
use crate::gameplay::scene::PlayerColliderInitialized;
use crate::gameplay::sound::{SoundAssets, SoundSettings, play_player_landing};
use crate::gameplay::{PauseMenuState, Player};
use crate::menu::settings::GameSettings;

/// この秒数以上空中にいた着地だけをエフェクト対象にする。
/// 段差の出入りやステップ登りの誤検出を防ぐ。
const LANDING_MIN_AIRBORNE_SECS: f32 = 0.15;
/// この速度（m/s、負=落下）以上で着地した場合のみ発火する。
const LANDING_MIN_FALL_SPEED: f32 = -2.0;

/// プレイヤーごとの空中滞在トラッキング。
#[derive(Default)]
pub(crate) struct LandingTrack {
    /// 空中に入った時刻（接地中は None）。
    airborne_since: Option<f32>,
    /// 空中中に記録した最小垂直速度（最も速い落下速度）。
    min_vy: f32,
}

/// 接地判定。`player_is_grounded`（movement.rs）と同じ条件だが、
/// 共有プローブ優先・未使用時は歩行可能面フィルタ付きレイにフォールバックする。
fn player_landing_grounded(
    entity: Entity,
    translation: Vec3,
    half_height: f32,
    ground_probe: &PlayerGroundProbe,
    spatial_query: &SpatialQuery,
    names: &Query<&Name>,
) -> bool {
    if SHARED_GROUND_PROBE {
        return ground_probe
            .hit_for(entity)
            .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y);
    }

    let ray_origin = player_ground_ray_origin_with_height(translation, half_height);
    let filter = SpatialQueryFilter::from_excluded_entities([entity]);
    ray_debug::cast_ray_predicate(
        spatial_query,
        ray_origin,
        Dir3::NEG_Y,
        PLAYER_GROUND_PROBE_DISTANCE,
        true,
        &filter,
        &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
    )
    .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)
}

/// 空中→接地の遷移を検出し、着地エフェクトを発生させる。
/// `probe_player_ground` の後に実行して共有プローブの結果を使う。
pub fn spawn_landing_effects(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    settings: Res<GameSettings>,
    fx_assets: Res<FxAssets>,
    sound_assets: Res<SoundAssets>,
    sound_settings: Res<SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
    ground_probe: Res<PlayerGroundProbe>,
    spatial_query: SpatialQuery,
    names: Query<&Name>,
    players: Query<
        (
            Entity,
            &Transform,
            Option<&PlayerColliderInitialized>,
            &LinearVelocity,
        ),
        With<Player>,
    >,
    mut tracks: Local<HashMap<Entity, LandingTrack>>,
) {
    if pause_menu.open {
        return;
    }
    // `fx_landing_enabled` は見た目エフェクトのみを制御する。
    // 着地の検出と着地音は設定に関わらず常に動かす。

    let now = time.elapsed_secs();
    let mut landed_feet: Vec<Vec3> = Vec::new();

    for (entity, transform, collider_info, velocity) in players.iter() {
        let half_height = collider_info
            .map(|info| info.half_height)
            .unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let grounded = player_landing_grounded(
            entity,
            transform.translation,
            half_height,
            &ground_probe,
            &spatial_query,
            &names,
        );

        let track = tracks.entry(entity).or_default();
        if grounded {
            if let Some(since) = track.airborne_since.take() {
                let airborne_secs = now - since;
                if airborne_secs >= LANDING_MIN_AIRBORNE_SECS
                    && track.min_vy <= LANDING_MIN_FALL_SPEED
                {
                    // 足元（コライダー底面）をエフェクト原点にする。
                    landed_feet.push(transform.translation - Vec3::Y * half_height);
                }
            }
            track.min_vy = 0.0;
        } else {
            track.airborne_since.get_or_insert(now);
            track.min_vy = track.min_vy.min(velocity.y);
        }
    }

    // ディスポーン済みエンティティのトラックを掃除する。
    let live_entities: Vec<Entity> = players.iter().map(|(entity, ..)| entity).collect();
    tracks.retain(|entity, _| live_entities.contains(entity));

    for feet in landed_feet {
        // 着地音はエフェクト設定に関わらず鳴らす。
        play_player_landing(&sound_assets, &sound_settings, &audio);
        if settings.fx_landing_enabled {
            // リング状の砂煙＋従来の砂埃バーストを重ねて着地を強調する。
            particles::spawn_effect(&mut commands, &fx_assets, FxKind::LandingRing, feet);
            particles::spawn_effect(&mut commands, &fx_assets, FxKind::Dust, feet);
        }
    }
}
