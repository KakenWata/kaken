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

use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;

use super::particles::{debris_shard_mesh, FxAssets, FxKind};
use crate::gameplay::constants::{ICE_VOLLEY_FX, SKILL_CRYSTAL_GLTF};
use crate::gameplay::PauseMenuState;

// ---------------------------------------------------------------------------
// 調整用定数
// ---------------------------------------------------------------------------

/// 小さい氷片の総数（最後の大氷片は別枠）。
const SMALL_SHARD_COUNT: usize = 18;
/// 小氷片が出現し始める間隔（増えていく感じを出す）。
const SHARD_SPAWN_INTERVAL: f32 = 0.04;
/// 小氷片の飛行時間：手前の着弾点ほど速く、目標に近いほど遅い。
/// 距離に応じて変えることで「敵へ向かって順にボンと着弾する」
/// リズムが生まれる。軌道が見えるようある程度の時間を取る。
const SHARD_FLIGHT_NEAR: f32 = 0.5;
const SHARD_FLIGHT_FAR: f32 = 0.95;
const SHARD_FLIGHT_JITTER: f32 = 0.05;
/// 発生リングの半径（キャスト地点中心）。
/// 広めに取って発射位置自体をばらけさせ、直線の列に見えないようにする。
const SHARD_RING_RADIUS: f32 = 2.4;
/// 大氷片の出現ディレイと飛行時間（合計で着弾タイミングを決める）。
/// 小氷片の最後の着弾より後に来るよう遅めに取る。
const FINAL_SHARD_DELAY: f32 = 1.6;
const FINAL_SHARD_FLIGHT: f32 = 0.7;
/// 氷片の発生高さ（キャスト地点の上空）。地面スレスレだと
/// 「地面から生える」ように見えるので、ある程度上から放つ。
const SHARD_SPAWN_HEIGHT: f32 = 2.4;
/// 小氷片の着弾点の高さ（地面からの浮き）。空中で弾けるよう
/// 目標の少し上に着弾させる。
const SHARD_BURST_HEIGHT: f32 = 1.4;
/// 大氷片の発生・着弾の高さ。
const FINAL_SHARD_SPAWN_HEIGHT: f32 = 3.2;
const FINAL_SHARD_BURST_HEIGHT: f32 = 2.2;
/// 左右への着弾点のずれの基礎量（大きめに取って扇状に散らす）。
const SHARD_LATERAL_STEP: f32 = 1.3;
/// 着弾後に消え始めるまでの余韻と、縮小にかける時間。
const SHARD_FADE_DELAY: f32 = 0.12;
const SHARD_FADE_TIME: f32 = 0.32;
/// 小氷片の基本スケールと大氷片のスケール（メッシュフォールバック用）。
/// メッシュ自体が約0.2単位と小さいので、あまり小さくすると
/// 遠目に1個の「ボン」にしか見えない。控えめだが視認できる値。
const SMALL_SHARD_SCALE: f32 = 1.6;
const FINAL_SHARD_SCALE: f32 = 3.5;
/// 氷片に使う3Dモデル（crystal.glb）のスケール。
/// GLBは高さ約12mあるので、氷片として見える大きさへ縮める。
const GLB_SMALL_SHARD_SCALE: f32 = 0.065;
const GLB_FINAL_SHARD_SCALE: f32 = 0.22;
/// 小氷片の左右交互の着弾点のずれ量は SHARD_LATERAL_STEP を参照。
/// 最初の小氷片が狙う進行度（0=キャスト地点、1=目標地点）。
/// 0より大きくすることで、最初の「ボン」は手前に落ちる。
const SHARD_PROGRESS_START: f32 = 0.3;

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
    /// 弧の高さ（個体ごとに変えて軌道をばらけさせる）。
    arc_height: f32,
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
    asset_server: Option<Res<AssetServer>>,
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
            // 氷片は氷の3Dモデル（crystal.glb）をそのまま使う。
            // アセットサーバーが無い環境（テスト）では従来の
            // 破片メッシュへフォールバックする。
            let crystal_scene = asset_server.as_ref().map(|server| {
                server.load(GltfAssetLabel::Scene(0).from_asset(SKILL_CRYSTAL_GLTF))
            });
            spawn_all_shards(
                &mut commands,
                &mut assets,
                &mut meshes,
                &mut materials,
                volley.origin,
                volley.target,
                crystal_scene,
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
        // イーズアウト（速く飛び出して着弾で減速）にして、
        // 発射直後から軌道が目で追えるようにする。
        let eased = 1.0 - (1.0 - flight_t) * (1.0 - flight_t);
        let mut position = shard.start.lerp(shard.end, eased);
        // わずかに弧を描く（直線的すぎないように）。
        position.y += (flight_t * std::f32::consts::PI).sin() * shard.arc_height;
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
    crystal_scene: Option<Handle<WorldAsset>>,
) {
    // GLBモデルを使う場合はメッシュ/マテリアルは不要
    // （アセットサーバーが無いテスト環境のみ従来メッシュを構築）。
    let use_glb = crystal_scene.is_some();
    if !use_glb {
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
    }
    let fallback_assets = if use_glb {
        None
    } else {
        assets.mesh.clone().zip(assets.material.clone())
    };

    // 視線方向（水平）と、それに直交する右方向。
    let to_target = Vec3::new(target.x - origin.x, 0.0, target.z - origin.z);
    let aim_dir = if to_target.length_squared() > 1e-4 {
        to_target.normalize()
    } else {
        Vec3::Z
    };
    let right_dir = Vec3::new(-aim_dir.z, 0.0, aim_dir.x);

    // --- 小氷片：リング状に時間差で出現し、目標へ向かって
    //     順番に着弾点を進める（左にボン、右にボン…の流れ） ---
    let path_len = to_target.length().max(1.0);
    let progress_span = 1.0 - SHARD_PROGRESS_START;
    let last_index = (SMALL_SHARD_COUNT - 1) as f32;
    for i in 0..SMALL_SHARD_COUNT {
        // 目標に向かう進行度。個体番号が大きいほど遠くに着弾する。
        let progress =
            SHARD_PROGRESS_START + progress_span * i as f32 / last_index;
        // 左右交互にずらして散らす。
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let lateral_offset =
            side * SHARD_LATERAL_STEP * (1.0 + (i % 3) as f32 * 0.5);
        // 発生位置：キャスト地点の上空のリング上（時間差で増えていく）。
        // 地面からではなく頭上から放つので「飛んでくる」見え方になる。
        let angle = i as f32 * 2.399_963;
        let ring_radius = SHARD_RING_RADIUS + (i % 4) as f32 * 0.22;
        let start = origin
            + right_dir * angle.cos() * ring_radius
            + aim_dir * angle.sin() * ring_radius * 0.8
            + Vec3::Y * (SHARD_SPAWN_HEIGHT + (i % 4) as f32 * 0.7);

        // 決定論的な小さなばらつき。
        let jitter = Vec3::new(
            (i as f32 * 12.989_8).sin(),
            (i as f32 * 78.233).sin() * 0.4,
            (i as f32 * 37.719).sin(),
        ) * 0.5;
        // 着弾点は地面ではなく空中（目標の少し上）。
        // 地面に刺さるのではなく宙で弾ける「ボン」の見え方にする。
        let end = origin
            + aim_dir * (path_len * progress)
            + right_dir * lateral_offset
            + Vec3::Y * (SHARD_BURST_HEIGHT + (i % 4) as f32 * 0.45)
            + jitter * Vec3::new(1.0, 0.3, 1.0);

        let delay = i as f32 * SHARD_SPAWN_INTERVAL * 1.4;
        let flight_time = SHARD_FLIGHT_NEAR
            + (SHARD_FLIGHT_FAR - SHARD_FLIGHT_NEAR) * progress
            + (i % 5) as f32 * SHARD_FLIGHT_JITTER;

        // GLB使用時は氷の3Dモデルをそのまま縮小して使う。
        let base_scale = if use_glb {
            GLB_SMALL_SHARD_SCALE * (0.8 + (i % 3) as f32 * 0.15)
        } else {
            SMALL_SHARD_SCALE * (0.8 + (i % 3) as f32 * 0.15)
        };

        let mut shard_entity = commands.spawn((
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
                base_scale,
                arc_height: 0.9 + (i % 3) as f32 * 0.5,
                is_final: false,
                arrived: false,
            },
            Transform::from_translation(start).with_scale(Vec3::splat(0.001)),
            Visibility::Hidden,
            crate::gameplay::GameplayEntity,
        ));
        if let Some(scene) = &crystal_scene {
            shard_entity.insert(WorldAssetRoot(scene.clone()));
        } else if let Some((mesh, material)) = &fallback_assets {
            shard_entity.insert((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
            ));
        }
    }

    // --- 大氷片：遅れて飛んでくる主役。着弾時に衝撃エフェクト ---
    let final_base_scale = if use_glb {
        GLB_FINAL_SHARD_SCALE
    } else {
        FINAL_SHARD_SCALE
    };
    let mut final_entity = commands.spawn((
        IceShard {
            delay: FINAL_SHARD_DELAY,
            age: 0.0,
            flight_time: FINAL_SHARD_FLIGHT,
            start: origin + Vec3::Y * FINAL_SHARD_SPAWN_HEIGHT,
            end: target + Vec3::Y * FINAL_SHARD_BURST_HEIGHT,
            spin_axis: Vec3::Y,
            spin_speed: 2.5,
            base_scale: final_base_scale,
            arc_height: 1.8,
            is_final: true,
            arrived: false,
        },
        Transform::from_translation(origin + Vec3::Y * FINAL_SHARD_SPAWN_HEIGHT)
            .with_scale(Vec3::splat(0.001)),
        Visibility::Hidden,
        crate::gameplay::GameplayEntity,
    ));
    if let Some(scene) = &crystal_scene {
        final_entity.insert(WorldAssetRoot(scene.clone()));
    } else if let Some((mesh, material)) = &fallback_assets {
        final_entity.insert((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
        ));
    }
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

        // 寿命（大氷片で約2.74秒）を超えるまで時間を進めると全て消える。
        // テストでは Time が自動進行しないため手動で進める。
        for _ in 0..200 {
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

    /// 小氷片の着弾点が「プレイヤー→目標」へ向かって順に分散し、
    /// 左右に散らばること（左ボン右ボン…の流れの配置検証）。
    #[test]
    fn ice_volley_shards_march_toward_the_target() {
        if !ICE_VOLLEY_FX {
            return;
        }
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<IceVolleyAssets>()
            .insert_resource(Time::<()>::default())
            .insert_resource(PauseMenuState::default())
            .add_systems(Startup, |mut commands: Commands| {
                spawn_ice_volley(&mut commands, Vec3::ZERO, Vec3::new(0.0, 0.0, 10.0));
            })
            .add_systems(Update, update_ice_volley);

        // 親スポーン → 氷片一括スポーンまで2フレーム。
        app.update();
        app.update();

        let mut small_ends: Vec<Vec3> = Vec::new();
        let mut final_end: Option<Vec3> = None;
        for shard in app.world_mut().query::<&IceShard>().iter(app.world()) {
            if shard.is_final {
                final_end = Some(shard.end);
            } else {
                small_ends.push(shard.end);
            }
        }

        assert_eq!(small_ends.len(), SMALL_SHARD_COUNT);
        // 大氷片は目標地点の上空（空中で弾ける高さ）に着弾する。
        let final_end = final_end.expect("大氷片がスポーンされていない");
        assert!(
            (final_end.x - 0.0).abs() < 1e-3
                && (final_end.z - 10.0).abs() < 1e-3
                && final_end.y > FINAL_SHARD_BURST_HEIGHT * 0.5,
            "大氷片の着弾点が想定と違う: {final_end:?}"
        );

        // 小氷片は目標方向（+Z）へ 30%〜100% の範囲に分散して着弾する。
        let zs: Vec<f32> = small_ends.iter().map(|end| end.z).collect();
        let min_z = zs.iter().copied().fold(f32::MAX, f32::min);
        let max_z = zs.iter().copied().fold(f32::MIN, f32::max);
        assert!(
            min_z > 1.5 && min_z < 4.5,
            "最初の着弾点が手前すぎる/遠すぎる: min_z={min_z}"
        );
        assert!(
            max_z > 8.0 && max_z <= 11.0,
            "最後の着弾点が目標に届いていない: max_z={max_z}"
        );
        // 全て同一点に潰れていないこと（分散している）。
        assert!(
            max_z - min_z > 4.0,
            "着弾点が1箇所に集中している: range={}",
            max_z - min_z
        );
        // 左右に散らばっていること（x方向のばらつき）。
        let max_abs_x = small_ends
            .iter()
            .map(|end| end.x.abs())
            .fold(0.0_f32, f32::max);
        assert!(max_abs_x > 0.5, "左右への散らばりがない: {max_abs_x}");
    }
}
