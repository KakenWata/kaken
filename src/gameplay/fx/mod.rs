pub mod blob_shadow;
pub mod hit_stop;
pub mod particles;
pub mod trail;

use bevy::prelude::*;

/// ゲームプレイ中のビジュアルエフェクト群。
/// GPUパーティクル(bevy_hanabi)、剣/ダッシュのリボントレイル、
/// キャラクター下の簡易接地影(ブロブシャドウ)をまとめる。
pub struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<hit_stop::HitStop>()
            .add_systems(Update, hit_stop::apply_hit_stop)
            .add_systems(
                OnExit(crate::AppState::InGame),
                hit_stop::reset_hit_stop_on_exit,
            )
            .add_systems(Startup, particles::build_fx_assets)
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
