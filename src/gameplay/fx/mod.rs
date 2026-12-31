pub mod blob_shadow;
pub mod flame;
pub mod hit_stop;
pub mod landing;
pub mod parry_impact;
pub mod particles;
pub mod screen_pulse;
pub mod slash_arc;
pub mod trail;

use bevy::prelude::*;

/// ゲームプレイ中のビジュアルエフェクト群。
/// GPUパーティクル(bevy_hanabi)、剣/ダッシュのリボントレイル、
/// キャラクター下の簡易接地影(ブロブシャドウ)をまとめる。
pub struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<hit_stop::HitStop>()
            .init_resource::<screen_pulse::ParryScreenPulse>()
            .init_resource::<slash_arc::SlashArcAssets>()
            .add_message::<parry_impact::ParryImpactEvent>()
            .add_systems(Update, hit_stop::apply_hit_stop)
            .add_systems(
                Update,
                screen_pulse::update_parry_screen_pulse.run_if(in_state(crate::AppState::InGame)),
            )
            .add_systems(
                OnExit(crate::AppState::InGame),
                hit_stop::reset_hit_stop_on_exit,
            )
            .add_systems(Startup, particles::build_fx_assets)
            .add_systems(
                Update,
                (
                    particles::tick_delayed_effects,
                    parry_impact::update_parry_impact_rings,
                    parry_impact::consume_parry_impact_events,
                )
                    .run_if(in_state(crate::AppState::InGame)),
            )
            .add_systems(
                Update,
                slash_arc::sync_slash_arcs
                    .run_if(in_state(crate::AppState::InGame))
                    .after(crate::gameplay::player::attack::update_sword_attacks),
            )
            .add_systems(
                Update,
                landing::spawn_landing_effects
                    .run_if(in_state(crate::AppState::InGame))
                    .after(crate::gameplay::ground_probe::probe_player_ground),
            )
            .add_systems(
                PostUpdate,
                (
                    trail::ensure_trail_ribbons,
                    trail::update_trails,
                    blob_shadow::ensure_blob_shadows,
                    blob_shadow::update_blob_shadows,
                    particles::despawn_expired_effects,
                )
                    .chain()
                    .after(TransformSystems::Propagate)
                    .run_if(in_state(crate::AppState::InGame)),
            );
    }
}
