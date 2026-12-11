//! スキルB（氷の範囲攻撃）のビジュアル：氷片の一斉射出。
//!
//! 見た目の流れ:
//! 1. 小さな氷片がキャスト地点の周囲（左右・前後）に時間差で増えていく
//! 2. それぞれが視線方向の目標点へ加速しながら飛んでいく
//! 3. 最後に一際大きな氷片が「どん」と着弾する
//! 4. 着弾後は時間経過とともに縮小して消える
//!
//! ダメージ・当たり判定は従来通り `skill.rs` の `IceConeAttack` ゾーンが
//! 担当するため、このモジュールは純粋に見た目だけを担当する。
//! `constants.rs` の `ICE_VOLLEY_FX` を `false` にすると無効化できる。

use bevy::prelude::*;

use super::particles::{debris_shard_mesh, FxAssets, FxKind};
use crate::gameplay::constants::ICE_VOLLEY_FX;
use crate::gameplay::PauseMenuState;

// ---------------------------------------------------------------------------
// 調整用定数
// ---------------------------------------------------------------------------

/// 小さい氷片の総数（最後の大氷片は別枠）。
const SMALL_SHARD_COUNT: usize = 18;
/// 小氷片が出現し始める間隔（増えていく感じを出す）。
const SHARD_SPAWN_INTERVAL: f32 = 0.022;
/// 小氷片の飛行時間のばらつき（基準＋個体差）。
const SHARD_FLIGHT_BASE: f32 = 0.45;
const SHARD_FLIGHT_JITTER: f32 = 0.05;
/// 発生リングの半径（キャスト地点中心）。
const SHARD_RING_RADIUS: f32 = 1.35;
/// 大氷片の出現ディレイと飛行時間（合計で着弾タイミングを決める）。
const FINAL_SHARD_DELAY: f32 = 0.55;
const FINAL_SHARD_FLIGHT: f32 = 0.5;
/// 着弾後に消え始めるまでの余韻と、縮小にかける時間。
const SHARD_FADE_DELAY: f32 = 0.12;
const SHARD_FADE_TIME: f32 = 0.32;
/// 小氷片の基本スケールと大氷片のスケール。
const SMALL_SHARD_SCALE: f32 = 3.0;
const FINAL_SHARD_SCALE: f32 = 7.0;
/// 目標点への到達時にばらける距離（集束感を出すため小さめ）。
const TARGET_SPREAD: f32 = 0.45;

// ---------------------------------------------------------------------------
// コンポーネント
// ---------------------------------------------------------------------------

/// 一斉射出の親エンティティ。初回更新で氷片をスポーンする。
#[derive(Component)]
pub struct IceVolley {
    origin: Vec3,
    target: Vec3,
    elapsed: f32,
    spawned: bool,
}

/// 個々の氷片。ディレイ→加速飛行→着弾→縮小消滅の一生を持つ。
#[derive(Component)]
pub struct IceShard {
    /// 出現までの待ち時間。
    delay: f32,
    /// 誕生からの経過時間。
    age: f32,
    /// 飛行にかける時間。
    flight_time: f32,
    start: Vec3,
    end: Vec3,
    /// 回転軸と角速度。
    spin_axis: Vec3,
    spin_speed: f32,
    base_scale: f32,
    /// 大氷片か（着弾時に衝撃エフェクトを出す）。
    is_final: bool,
    /// 着弾イベントを一度だけ処理したか。
    arrived: bool,
}

/// 氷片メッシュと氷っぽいマテリアルを遅延構築して保持する。
#[derive(Resource, Default)]
pub struct IceVolleyAssets {
    mesh: Option<Handle<Mesh>>,
    material: Option<Handle<StandardMaterial>>,
}

// ---------------------------------------------------------------------------
// スポーン
// ---------------------------------------------------------------------------

/// スキルB発動時に呼ぶ。実際の氷片は `update_ice_volley` が
/// アセット構築後に一括スポーンする。
pub fn spawn_ice_volley(
    commands: &mut Commands,
    origin: Vec3,
    target: Vec3,
) {
    if !ICE_VOLLEY_FX {
        return;
    }
    commands.spawn((
        IceVolley {
            origin,
            target,
            elapsed: 0.0,
            spawned: false,
        },
        Transform::default(),
        GlobalTransform::default(),
        crate::gameplay::GameplayEntity,
    ));
}

// ---------------------------------------------------------------------------
// 更新
// ---------------------------------------------------------------------------

/// `IceVolley` から氷片をスポーンし、各氷片の飛行・着弾・消滅を進める。
pub fn update_ice_volley(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut volley_query: Query<(Entity, &mut IceVolley)>,
    mut shard_query: Query<
        (
            Entity,
            &mut IceShard,
            &mut Transform,
            &mut Visibility,
        ),
    >,
    mut assets: ResMut<IceVolleyAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    fx_assets: Option<Res<FxAssets>>,
) {
    if pause_menu.open {
        return;
    }
    let dt = time.delta_secs();

    // 親エンティティ：経過時間を進め、初回に氷片を一括スポーンする。
    for (volley_entity, mut volley) in &mut volley_query {
        volley.elapsed += dt;
        if !volley.spawned {
            volley.spawned = true;
            spawn_all_shards(
                &mut commands,
                &mut assets,
                &mut meshes,
                &mut materials,
                volley.origin,
                volley.target,
            );
        }
        // 全氷片の寿命（最大ディレイ＋飛行＋フェード）を超えたら親を消す。
        if volley.elapsed > FINAL_SHARD_DELAY + FINAL_SHARD_FLIGHT + SHARD_FADE_DELAY + SHARD_FADE_TIME + 0.2
        {
            commands.entity(volley_entity).despawn();
        }
    }

    // 個々の氷片を進める。
    for (entity, mut shard, mut transform, mut visibility) in &mut shard_query {
        shard.age += dt;

        // 出現ディレイ中は非表示。
        if shard.age < shard.delay {
            *visibility = Visibility::Hidden;
            continue;
        }
        *visibility = Visibility::Inherited;

        let flight_t = ((shard.age - shard.delay) / shard.flight_time).clamp(0.0, 1.0);
        // 加速しながら目標へ飛ぶ（t² のイーズイン）。
        let eased = flight_t * flight_t;
        let mut position = shard.start.lerp(shard.end, eased);
        // わずかに弧を描く（直線的すぎないように）。
        position.y += (flight_t * std::f32::consts::PI).sin() * 0.35;
        transform.translation = position;

        // 常に回転しながら飛ぶ。
        transform.rotation = Quat::from_axis_angle(
            shard.spin_axis,
            shard.spin_speed * shard.age,
        );

        // スケール：出現直後に素早く膨らみ、着弾後は縮小して消える。
        let grow = (flight_t / 0.12).clamp(0.0, 1.0);
        let grow_eased = grow * grow * (3.0 - 2.0 * grow);
        let life_t = shard.age - shard.delay;
        let fade_start = shard.flight_time + SHARD_FADE_DELAY;
        let fade_t = if life_t > fade_start {
            ((life_t - fade_start) / SHARD_FADE_TIME).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let fade_eased = fade_t * fade_t * (3.0 - 2.0 * fade_t);
        let scale = shard.base_scale * grow_eased * (1.0 - fade_eased);
        transform.scale = Vec3::splat(scale.max(0.001));

        // 大氷片の着弾：衝撃エフェクトを一度だけ出す。
        if shard.is_final && !shard.arrived && flight_t >= 1.0 {
            shard.arrived = true;
            if let Some(fx) = &fx_assets {
                super::particles::spawn_effect(
                    &mut commands,
                    fx,
                    FxKind::Skill,
                    shard.end,
                );
            }
        }

        // 寿命切れで消滅。
        if life_t > shard.flight_time + SHARD_FADE_DELAY + SHARD_FADE_TIME {
            commands.entity(entity).despawn();
        }
    }
}

// ---------------------------------------------------------------------------
// 内部：氷片の一括スポーン
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn spawn_all_shards(
    commands: &mut Commands,
    assets: &mut IceVolleyAssets,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    origin: Vec3,
    target: Vec3,
) {
    if assets.mesh.is_none() {
        // 氷片メッシュは particles の破片メッシュを共用する
        // （M作成メッシュが届いたら FxAssets::debris_shard 差し替えで追従）。
        assets.mesh = Some(meshes.add(debris_shard_mesh()));
    }
    if assets.material.is_none() {
        assets.material = Some(materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.8, 1.0),
            metallic: 0.15,
            perceptual_roughness: 0.18,
            emissive: LinearRgba::new(0.15, 0.35, 0.6, 1.0),
            ..default()
        }));
    }
    let (Some(mesh), Some(material)) = (assets.mesh.clone(), assets.material.clone()) else {
        return;
    };

    // 視線方向（水平）と、それに直交する右方向。
    let to_target = Vec3::new(target.x - origin.x, 0.0, target.z - origin.z);
    let aim_dir = if to_target.length_squared() > 1e-4 {
        to_target.normalize()
    } else {
        Vec3::Z
    };
    let right_dir = Vec3::new(-aim_dir.z, 0.0, aim_dir.x);

    // --- 小氷片：リング状に時間差で出現し、目標へ収束する ---
    for i in 0..SMALL_SHARD_COUNT {
        // 黄金角で均等に広がるリング上の発生位置。
        let angle = i as f32 * 2.399_963;
        let ring_radius = SHARD_RING_RADIUS + (i % 4) as f32 * 0.22;
        let lateral = right_dir * angle.cos() * ring_radius;
        let forward_back = aim_dir * angle.sin() * ring_radius * 0.8;
        let start = origin
            + lateral
            + forward_back
            + Vec3::Y * (0.6 + (i % 3) as f32 * 0.45);

        // 目標点の周辺に決定論的なばらつきを持たせて集束させる。
        let spread = Vec3::new(
            (i as f32 * 12.989_8).sin(),
            (i as f32 * 78.233).sin() * 0.5,
            (i as f32 * 37.719).sin(),
        ) * TARGET_SPREAD;
        let end = target + spread;

        let delay = i as f32 * SHARD_SPAWN_INTERVAL;
        let flight_time = SHARD_FLIGHT_BASE + (i % 5) as f32 * SHARD_FLIGHT_JITTER;

        commands.spawn((
            IceShard {
                delay,
                age: 0.0,
                flight_time,
                start,
                end,
                spin_axis: Vec3::new(
                    (i as f32 * 3.1).sin(),
                    (i as f32 * 5.7).cos(),
                    (i as f32 * 2.3).sin(),
                )
                .normalize_or_zero(),
                spin_speed: 6.0 + (i % 4) as f32 * 3.0,
                base_scale: SMALL_SHARD_SCALE * (0.8 + (i % 3) as f32 * 0.15),
                is_final: false,
                arrived: false,
            },
            Transform::from_translation(start).with_scale(Vec3::splat(0.001)),
            Visibility::Hidden,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            crate::gameplay::GameplayEntity,
        ));
    }

    // --- 大氷片：遅れて飛んでくる主役。着弾時に衝撃エフェクト ---
    commands.spawn((
        IceShard {
            delay: FINAL_SHARD_DELAY,
            age: 0.0,
            flight_time: FINAL_SHARD_FLIGHT,
            start: origin + Vec3::Y * 1.6,
            end: target,
            spin_axis: Vec3::Y,
            spin_speed: 2.5,
            base_scale: FINAL_SHARD_SCALE,
            is_final: true,
            arrived: false,
        },
        Transform::from_translation(origin + Vec3::Y * 1.6)
            .with_scale(Vec3::splat(0.001)),
        Visibility::Hidden,
        Mesh3d(mesh),
        MeshMaterial3d(material),
        crate::gameplay::GameplayEntity,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_volley(mut commands: Commands) {
        spawn_ice_volley(&mut commands, Vec3::ZERO, Vec3::new(0.0, 0.0, 5.0));
    }

    /// 発動で親＋小18＋大1の氷片がスポーンされ、時間経過で消えること。
    #[test]
    fn ice_volley_spawns_shards_and_expires() {
        if !ICE_VOLLEY_FX {
            return;
        }
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<IceVolleyAssets>()
            .insert_resource(Time::<()>::default())
            .insert_resource(PauseMenuState::default())
            .add_systems(Startup, setup_volley)
            .add_systems(Update, update_ice_volley);

        // Startupで親スポーン → 最初のUpdateで氷片19体が出る。
        app.update();
        app.update();
        let shard_count = app
            .world_mut()
            .query_filtered::<Entity, With<IceShard>>()
            .iter(app.world())
            .count();
        assert_eq!(shard_count, SMALL_SHARD_COUNT + 1);

        // 寿命（最大約1.5秒）を超えるまで時間を進めると全て消える。
        // テストでは Time が自動進行しないため手動で進める。
        for _ in 0..120 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(16));
            app.update();
        }
        let remaining = app
            .world_mut()
            .query_filtered::<Entity, With<IceShard>>()
            .iter(app.world())
            .count();
        assert_eq!(remaining, 0);
    }
}
