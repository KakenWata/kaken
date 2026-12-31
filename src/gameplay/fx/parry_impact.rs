//! パリィ成功時の「接触面」に沿ったメッシュリング群。
//!
//! Hanabi のパーティクルはカメラ向き billboard が主で、接触面に
//! 垂直な幾何学的なリングは表現しにくい。ここでは Annulus メッシュを
//! 接触面の法線（攻撃が飛んできた方向）に合わせて置き、
//! `update_parry_impact_rings` が時間軸に沿って拡大・減衰させる。
//!
//! レイヤー構成（T=0 がパリィ接触フレーム）:
//! - T+0.00s  エネルギーリング: 白〜淡シアンの細い輪が接触面内で拡大
//! - T+0.08s  衝撃波リング:   一回り薄く速く広がるクールな二次リング
//! - （残光粒子は particles::DelayedEffect 経由で T+0.2s に別途発生）

use bevy::math::primitives::Annulus;
use bevy::prelude::*;

use crate::gameplay::{GameplayEntity, PauseMenuState};

/// パリィ成功の接触イベント。`damage_detection` が発行し、
/// `consume_parry_impact_events` が接触面法線に沿ったリングを生成する。
/// damage_detection は Bevy のシステム引数上限（16）に達しているため、
/// メッシュ/マテリアル資産を直接持たせずメッセージ経由にしている。
#[derive(Message, Clone, Copy, Debug)]
pub struct ParryImpactEvent {
    /// 剣と敵攻撃が接触したワールド座標。
    pub contact: Vec3,
    /// プレイヤー表面から攻撃側へ向かう接触面法線（単位ベクトル）。
    pub normal: Vec3,
}

/// `ParryImpactEvent` を消費して接触面リングを実際にスポーンする。
pub fn consume_parry_impact_events(
    mut commands: Commands,
    mut events: MessageReader<ParryImpactEvent>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for event in events.read() {
        info!(
            "[ParryImpact] contact={:?} normal={:?}",
            event.contact, event.normal
        );
        spawn_parry_impact(
            &mut commands,
            &mut meshes,
            &mut materials,
            event.contact,
            event.normal,
        );
    }
}

/// 接触面法線の接触点からの押し出し量 [m]。
/// プレイヤーのカプセル面と z-fight しない程度の距離。
const CONTACT_PLANE_OFFSET: f32 = 0.08;
/// リングのアニメーション全体に掛けるイージング指数。
const SCALE_EASE_EXPONENT: f32 = 3.0;
/// 透明度の減衰カーブ指数（大きいほど終盤が早く消える）。
const ALPHA_FADE_EXPONENT: f32 = 1.6;

/// パリィ接触点に展開するリングの種別。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParryRingKind {
    /// 主エネルギーリング（白→淡シアン、太めの帯）。
    Energy,
    /// 遅延する衝撃波リング（青白く薄い二次リング）。
    Shockwave,
}

/// 接触面に置かれ、時間とともに拡大・減衰して消えるリング。
#[derive(Component)]
pub struct ParryImpactRing {
    /// 発生からの全体タイマー（delay + duration を含む）。
    pub timer: Timer,
    /// アニメーション開始までの遅延 [s]（T+オフセット）。
    pub delay_secs: f32,
    /// リングが拡大する時間 [s]。
    pub duration_secs: f32,
    pub start_scale: f32,
    pub end_scale: f32,
    /// 不透明度のピーク値。
    pub peak_alpha: f32,
    /// リングの種別（色・フェード形状の分岐用）。
    pub kind: ParryRingKind,
    /// 接触点ワールド座標（デバッグ表示用）。
    pub contact: Vec3,
    /// 接触面法線（攻撃の飛来方向。デバッグ表示用）。
    pub normal: Vec3,
    /// 法線方向へ向けた固定回転（Annulus のローカル +Z を法線に合わせる）。
    pub base_rotation: Quat,
}

/// 接触点と法線からリングの回転を求める。
/// Annulus はローカル XY 平面・法線 +Z なので、+Z を法線へ写す。
fn ring_rotation(normal: Vec3) -> Quat {
    Quat::from_rotation_arc(Vec3::Z, normal)
}

/// パリィ接触点にエネルギーリング＋衝撃波リングを生成する。
/// `normal` は「プレイヤー表面から攻撃側へ向かう」単位ベクトル
/// （= 接触面の法線）。ゼロベクトルは呼び出し側で除外済み想定だが、
/// 念のため Z 軸へフォールバックする。
pub fn spawn_parry_impact(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    contact: Vec3,
    normal: Vec3,
) {
    let normal = normal.normalize_or(Vec3::Z);
    let center = contact + normal * CONTACT_PLANE_OFFSET;
    let rotation = ring_rotation(normal);

    // --- T+0.00s: 主エネルギーリング -------------------------------
    // 白に近い高輝度から淡いシアンへ抜ける、太めの帯。
    let energy_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.92, 0.97, 1.0, 0.0),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    commands.spawn((
        GameplayEntity,
        ParryImpactRing {
            timer: Timer::from_seconds(0.50, TimerMode::Once),
            delay_secs: 0.0,
            duration_secs: 0.42,
            start_scale: 0.45,
            end_scale: 2.3,
            peak_alpha: 0.85,
            kind: ParryRingKind::Energy,
            contact,
            normal,
            base_rotation: rotation,
        },
        Mesh3d(meshes.add(Annulus::new(0.78, 1.0))),
        MeshMaterial3d(energy_mat),
        Transform::from_translation(center).with_rotation(rotation),
    ));

    // --- T+0.08s: 衝撃波リング --------------------------------------
    // 細い帯・低輝度・やや大きく長めに広がる二次リング。
    let shock_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.6, 0.78, 1.0, 0.0),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    commands.spawn((
        GameplayEntity,
        ParryImpactRing {
            timer: Timer::from_seconds(0.66, TimerMode::Once),
            delay_secs: 0.08,
            duration_secs: 0.55,
            start_scale: 0.3,
            end_scale: 3.1,
            peak_alpha: 0.5,
            kind: ParryRingKind::Shockwave,
            contact,
            normal,
            base_rotation: rotation,
        },
        Mesh3d(meshes.add(Annulus::new(0.90, 1.0))),
        MeshMaterial3d(shock_mat),
        Transform::from_translation(center).with_rotation(rotation),
    ));
}

/// パリィリングを時間軸に沿って拡大・減衰させ、期限で消す。
/// ポーズ中はタイマーを止める（他のゲームロジックと同じ方式）。
pub fn update_parry_impact_rings(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    settings: Option<Res<crate::menu::settings::GameSettings>>,
    mut rings: Query<(
        Entity,
        &mut ParryImpactRing,
        &mut Transform,
        &MeshMaterial3d<StandardMaterial>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut gizmos: Option<Gizmos>,
) {
    if pause_menu.open {
        return;
    }

    // デバッグ：Contact Debug 有効時に接触点と法線を可視化する。
    let show_debug = crate::gameplay::constants::PARRY_CONTACT_DEBUG_LINES
        && settings
            .as_deref()
            .is_some_and(|s| s.show_contact_debug);

    for (entity, mut ring, mut transform, mesh_material) in &mut rings {
        ring.timer.tick(time.delta());
        let elapsed = ring.timer.elapsed_secs();
        let local_t = elapsed - ring.delay_secs;

        if show_debug && let Some(gizmos) = gizmos.as_mut() {
            // 法線アロー（黄）と接触面の輪郭円（シアン）を描く。
            let tip = ring.contact + ring.normal * 1.4;
            gizmos.line(ring.contact, tip, Color::srgb(1.0, 0.85, 0.2));
            for i in 0..12 {
                let a0 = (i as f32) * std::f32::consts::TAU / 12.0;
                let a1 = ((i + 1) as f32) * std::f32::consts::TAU / 12.0;
                let p0 = ring.base_rotation
                    * (Vec3::new(a0.cos(), a0.sin(), 0.0) * 0.5)
                    + ring.contact
                    + ring.normal * CONTACT_PLANE_OFFSET;
                let p1 = ring.base_rotation
                    * (Vec3::new(a1.cos(), a1.sin(), 0.0) * 0.5)
                    + ring.contact
                    + ring.normal * CONTACT_PLANE_OFFSET;
                gizmos.line(p0, p1, Color::srgb(0.3, 0.8, 1.0));
            }
        }

        if ring.timer.is_finished() {
            commands.entity(entity).despawn();
            continue;
        }

        if local_t < 0.0 {
            // 遅延中は完全に透明にしておく。
            if let Some(mut material) = materials.get_mut(&mesh_material.0) {
                material.base_color.set_alpha(0.0);
            }
            continue;
        }

        let t = (local_t / ring.duration_secs).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t).powf(SCALE_EASE_EXPONENT);
        let scale = ring.start_scale + (ring.end_scale - ring.start_scale) * eased;
        transform.scale = Vec3::splat(scale);

        let alpha = ring.peak_alpha * (1.0 - t).powf(ALPHA_FADE_EXPONENT);
        if let Some(mut material) = materials.get_mut(&mesh_material.0) {
            match ring.kind {
                // 主リング：終盤に向けて青白さが増す（白熱→冷却）。
                ParryRingKind::Energy => {
                    material.base_color = Color::srgba(
                        0.92 - 0.35 * t,
                        0.97 - 0.15 * t,
                        1.0,
                        alpha,
                    );
                }
                // 衝撃波：淡い青のまま薄く消える。
                ParryRingKind::Shockwave => {
                    material.base_color = Color::srgba(0.6, 0.78, 1.0, alpha);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 法線 +Z（カメラ向き既定）では回転が恒等に近いこと。
    #[test]
    fn ring_rotation_identity_for_z_normal() {
        let rot = ring_rotation(Vec3::Z);
        let rotated = rot * Vec3::Z;
        assert!((rotated - Vec3::Z).length() < 1e-4);
    }

    /// 水平法線（例: +X）では Annulus の法線がその方向を向くこと。
    #[test]
    fn ring_rotation_aligns_z_to_horizontal_normal() {
        let rot = ring_rotation(Vec3::X);
        let rotated = rot * Vec3::Z;
        assert!((rotated - Vec3::X).length() < 1e-4);
    }

    /// ParryImpactEvent 1件につきリング2枚（エネルギー＋衝撃波）が
    /// スポーンされ、寿命後に確実に消えること。
    #[test]
    fn impact_event_spawns_two_rings_that_eventually_despawn() {
        let mut app = App::new();
        app.add_plugins((
            bevy::asset::AssetPlugin::default(),
            bevy::time::TimePlugin,
        ))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_message::<ParryImpactEvent>()
        .add_systems(Update, consume_parry_impact_events)
        .add_systems(Update, update_parry_impact_rings);
        app.init_resource::<PauseMenuState>();

        app.world_mut()
            .resource_mut::<Messages<ParryImpactEvent>>()
            .write(ParryImpactEvent {
                contact: Vec3::new(1.0, 2.0, 3.0),
                normal: Vec3::X,
            });
        app.update();

        fn ring_count(app: &mut App) -> usize {
            let mut query = app
                .world_mut()
                .query_filtered::<Entity, With<ParryImpactRing>>();
            query.iter(app.world()).count()
        }
        assert_eq!(ring_count(&mut app), 2);

        // 実時間でタイマーを進め、全リングが消えるまで待つ。
        // 最長寿命は Shockwave の 0.66s + 余裕。
        for _ in 0..240 {
            app.update();
            if ring_count(&mut app) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(ring_count(&mut app), 0);
    }
}
