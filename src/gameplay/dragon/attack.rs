//! ドラゴン攻撃の実体（[P0-1]）。
//!
//! [C1] の原則どおり「挙動」と「見た目」を分離してある:
//!
//! * 挙動 : `DragonBehavior` の状態機械（Idle → Telegraph → Attack → Recover）と
//!          `AttackPattern` の秒数データ。アニメーション長は一切埋め込まない。
//! * 実体 : 攻撃の瞬間に **このモジュールが攻撃エンティティを spawn する**
//!          （ドラゴンのメッシュ自身には判定を持たせない）。よって未リギングでも成立する。
//! * 表現 : 現状はプレースホルダ（発光球・地面マーカー・点滅・サウンド）。
//!          リギング後は RiggedAnimator に差し替えるだけで、
//!          `DragonAct` を介しているためこのファイルの生成ロジックは変更不要。
//!
//! 攻撃の種類ごとの実体:
//!
//! | DragonAct  | 実体                                                        | ダメージ源                        |
//! |------------|-------------------------------------------------------------|-----------------------------------|
//! | Breath     | プレイヤーへ飛ぶ炎弾（前方へ直進）                          | `damage` = `BREATH_DAMAGE`(30)    |
//! | Charge     | 突進中のボディに追従するゾーン                              | `damage` = `CHARGE_DAMAGE`(40)    |
//! | TailSweep  | ドラゴン足元の静止ゾーン（`AttackPattern.range` を半径に）  | `damage` = `TAIL_SWEEP_DAMAGE`(25)|
//!
//! ダメージの適用は `character/damage.rs::damage_detection` の1箇所に集約されている。
//! ここは `Character.damage_detection_total` に加算するだけ（[B5] の運用ルール 4）。

use super::{DragonAct, DragonActCues, DragonBehavior, DragonBehaviorState};
use crate::gameplay::character::Character;
use crate::gameplay::character::damage::{AttackHits, Team, apply_zone_damage};
use crate::gameplay::run_stats::RunStats;
use crate::gameplay::sound::{
    play_combat_wind_cut, play_dragon_breath, play_dragon_fire, play_dragon_footstep,
    play_dragon_roar,
};
use crate::gameplay::{Dragon, GameplayEntity, PauseMenuState, Player};
use avian3d::prelude::Position;
use bevy::prelude::*;

// ============================================================================
// 攻撃の数値（根拠コメント付き・[C6]）
// ============================================================================

/// 炎弾の速度（units/sec）。`BREATH_RANGE`(15.0) を約0.7秒で走り抜ける。
pub const BREATH_PROJECTILE_SPEED: f32 = 22.0;

/// 炎弾の見た目／ヒット半径。弾の見た目と判定を一致させる。
pub const BREATH_HIT_RADIUS: f32 = 2.0;

/// 突進ゾーンのヒット半径。ドラゴンの胴体幅（見た目スケールで概ね4〜6）の半分＋余裕。
pub const CHARGE_HIT_RADIUS: f32 = 3.0;

/// 突進でドラゴンが前方へ移動する最大距離。移動は `sin` カーブで往復するので
/// 必ず元の位置に戻る（戻り忘れによる位置ずれを構造的に防ぐ）。
pub const CHARGE_LUNGE_DISTANCE: f32 = 8.0;

/// 地上攻撃ゾーンの高さに使う「ドラゴンの脚」フォールバック値。
///
/// 見た目メッシュは entity 原点（y=10, scale 0.5）から下へ約10.5まで広がり、
/// 脚はほぼ地面の高さにある（GLB のワールドバウンスから算出）。
/// プレイヤーの現在高さが取得できる場合はそちらを使う（地面の高さを持つ
/// リソースが未実装のための暫定。地形リソース導入時に差し替えること）。
pub const DRAGON_FEET_OFFSET: f32 = 9.5;

/// 予兆マーカーの地面からの浮かせ量（Zファイティング回避）。
pub const TELEGRAPH_MARKER_LIFT: f32 = 0.05;

// ============================================================================
// コンポーネント
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragonAttackKind {
    /// ブレス（炎弾）
    Breath,
    /// 突進（ボディアタック）
    Charge,
    /// 尻尾払い（足元の広範囲）
    TailSweep,
}

/// ドラゴンの攻撃エンティティ。`AttackPattern` の数値をそのまま持つ。
#[derive(Component)]
pub struct DragonAttack {
    pub kind: DragonAttackKind,
    /// 生存時間 = `AttackPattern.attack_duration`。
    pub timer: Timer,
    pub hit_radius: f32,
    pub damage: i32,
    /// 1つの攻撃が敵1体に与えるヒットは1回だけ（[B5] の運用ルール 3）。
    pub hit: AttackHits,
    /// 炎弾などの移動速度。尻尾払いは零。
    pub velocity: Vec3,
    /// 発射地点（移動距離の上限判定に使う）。
    pub origin: Vec3,
    /// 移動できる最大距離（= `AttackPattern.range`）。
    pub max_travel: f32,
}

/// 予兆（テレグラフ）の地面マーカー。アニメーションに依存しない予兆表現。
#[derive(Component)]
pub struct TelegraphMarker {
    pub timer: Timer,
    pub base_scale: f32,
}

/// 突進中のドラゴンの移動（Behavior 側）。
///
/// `RigidBody::Static` のボディは avian が速度を無視するため、`LinearVelocity` では
/// 動かない（avian のドキュメント: 静的ボディは位置を直接書き換えて動かす）。
/// そこで Transform と avian の `Position` を毎フレーム直接書き換える。
#[derive(Component)]
pub struct DragonLunge {
    pub origin: Vec3,
    pub direction: Vec3,
    pub distance: f32,
    pub duration: f32,
    pub elapsed: f32,
}

// ============================================================================
// 生成システム
// ============================================================================

/// 予兆と攻撃の実体を「アクションごとに1回」生成する。
///
/// `DragonActCues` を介して `DragonBehavior` の状態を受け取るだけなので、
/// アニメーション（RiggedAnimator）が入っても変更不要（[C1]）。
pub fn spawn_dragon_attacks(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
    fx_assets: Res<crate::gameplay::fx::particles::FxAssets>,
    pause_menu: Res<PauseMenuState>,
    player_query: Query<&Transform, (With<Player>, Without<Dragon>)>,
    mut dragon_query: Query<
        (Entity, &Transform, &DragonBehavior, &mut DragonActCues),
        With<Dragon>,
    >,
) {
    // ポーズ中は世界が止まる（[B3]）。
    if pause_menu.open {
        return;
    }

    let player_position = player_query.single().ok().map(|t| t.translation);

    for (entity, transform, behavior, mut cues) in dragon_query.iter_mut() {
        let origin = transform.translation;

        match behavior.state {
            DragonBehaviorState::Telegraph(act) => {
                if cues.telegraph_done {
                    continue;
                }
                cues.telegraph_done = true;

                if act == DragonAct::Breath {
                    cues.locked_target = Some(breath_target(origin, player_position));
                }
                let telegraph_player_position = if act == DragonAct::Breath {
                    cues.locked_target
                } else {
                    player_position
                };
                spawn_telegraph_marker(
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    act,
                    behavior,
                    origin,
                    telegraph_player_position,
                );
                // 予兆はアニメーション非依存の手段で出す（[C1]）: 地面マーカー＋音。
                match act {
                    DragonAct::Breath => play_dragon_breath(&sound_assets, &sound_settings, &audio),
                    DragonAct::Charge => {
                        // 突進直前は咆哮に地響きを重ねる。
                        play_dragon_roar(&sound_assets, &sound_settings, &audio);
                        play_dragon_footstep(&sound_assets, &sound_settings, &audio);
                    }
                    // 尻尾払いは足音（地響き）を予兆にする。
                    _ => play_dragon_footstep(&sound_assets, &sound_settings, &audio),
                }
            }
            DragonBehaviorState::Attack(act) => {
                if cues.attack_done {
                    continue;
                }
                cues.attack_done = true;

                let attack_player_position = if act == DragonAct::Breath {
                    Some(breath_attack_target(
                        cues.locked_target,
                        origin,
                        player_position,
                    ))
                } else {
                    player_position
                };
                spawn_attack_entity(
                    &mut commands,
                    &asset_server,
                    &mut meshes,
                    &mut materials,
                    &fx_assets,
                    act,
                    behavior,
                    origin,
                    attack_player_position,
                );

                match act {
                    DragonAct::Breath => play_dragon_fire(&sound_assets, &sound_settings, &audio),
                    DragonAct::Charge => {
                        play_dragon_footstep(&sound_assets, &sound_settings, &audio);
                        // 突進中はボディが前方へ往復する（Behavior 側の移動）。
                        let direction = lunge_direction(origin, player_position);
                        let duration = behavior_attack_duration(behavior, act, 1.5);
                        commands.entity(entity).insert(DragonLunge {
                            origin,
                            direction,
                            distance: CHARGE_LUNGE_DISTANCE,
                            duration,
                            elapsed: 0.0,
                        });
                    }
                    // 尻尾の風切り音。
                    _ => play_combat_wind_cut(&sound_assets, &sound_settings, &audio),
                }
            }
            _ => {}
        }
    }
}

/// 突進の向き（水平）。プレイヤーがいなければドラゴンの -Z。
fn lunge_direction(origin: Vec3, player_position: Option<Vec3>) -> Vec3 {
    let Some(target) = player_position else {
        return Vec3::NEG_Z;
    };
    let to_target = Vec3::new(target.x - origin.x, 0.0, target.z - origin.z);
    to_target.normalize_or_zero()
}

/// 地上攻撃ゾーンの中心（[DRAGON_FEET_OFFSET] の説明を参照）。
fn ground_level_center(origin: Vec3, player_position: Option<Vec3>) -> Vec3 {
    let y = player_position
        .map(|target| target.y)
        .unwrap_or(origin.y - DRAGON_FEET_OFFSET);
    Vec3::new(origin.x, y, origin.z)
}

/// ブレスはテレグラフが最初に表示された時点で選ばれた地点を狙う。
fn breath_target(origin: Vec3, player_position: Option<Vec3>) -> Vec3 {
    player_position.unwrap_or_else(|| ground_level_center(origin, None))
}

/// 発射までテレグラフで選ばれたターゲットを維持する。
/// 先行するテレグラフなしで攻撃が始まった場合のみ現在位置を使う。
fn breath_attack_target(
    locked_target: Option<Vec3>,
    origin: Vec3,
    player_position: Option<Vec3>,
) -> Vec3 {
    locked_target.unwrap_or_else(|| breath_target(origin, player_position))
}

fn breath_aim_position(target: Vec3) -> Vec3 {
    target + Vec3::Y * 0.9
}

/// `AttackPattern` の攻撃持続時間（見つからなければ既定値）。
fn behavior_attack_duration(behavior: &DragonBehavior, act: DragonAct, fallback: f32) -> f32 {
    super::get_pattern_by_act(behavior, act)
        .map(|pattern| pattern.attack_duration)
        .unwrap_or(fallback)
}

/// `AttackPattern` の予兆時間（見つからなければ既定値）。
fn behavior_telegraph_duration(behavior: &DragonBehavior, act: DragonAct, fallback: f32) -> f32 {
    super::get_pattern_by_act(behavior, act)
        .map(|pattern| pattern.telegraph_duration)
        .unwrap_or(fallback)
}

/// 予兆マーカーを置く場所と半径。
///
/// * Breath  : 炎弾が飛んでくる先（プレイヤーの足元）
/// * Charge  : 突進の起点（ドラゴンの足元）
/// * TailSweep: ドラゴンの足元（`AttackPattern.range` がそのまま半径）
fn telegraph_target(
    act: DragonAct,
    behavior: &DragonBehavior,
    origin: Vec3,
    player_position: Option<Vec3>,
) -> (Vec3, f32) {
    let ground_center = ground_level_center(origin, player_position);
    match act {
        DragonAct::Breath => (
            breath_target(origin, player_position),
            BREATH_HIT_RADIUS + 1.0,
        ),
        DragonAct::Charge => (ground_center, CHARGE_HIT_RADIUS + 1.0),
        _ => (
            ground_center,
            super::get_pattern_by_act(behavior, act)
                .map(|pattern| pattern.range)
                .unwrap_or(TAIL_SWEEP_FALLBACK_RADIUS),
        ),
    }
}

/// `AttackPattern` が見つからない場合の尻尾払い半径（`TAIL_SWEEP_RANGE` 相当）。
const TAIL_SWEEP_FALLBACK_RADIUS: f32 = 8.0;

/// 地面に置く円盤の Transform（Bevy の `Circle` は XY 平面なので X で倒す）。
fn ground_disc_transform(center: Vec3, radius: f32) -> Transform {
    Transform::from_translation(center + Vec3::Y * TELEGRAPH_MARKER_LIFT)
        .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
        .with_scale(Vec3::splat(radius))
}

/// 予兆の地面マーカー（アニメーション非依存の予兆表現・[C1]）。
fn spawn_telegraph_marker(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    act: DragonAct,
    behavior: &DragonBehavior,
    origin: Vec3,
    player_position: Option<Vec3>,
) {
    let (center, radius) = telegraph_target(act, behavior, origin, player_position);

    let material = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.35, 0.1, 0.30),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });

    commands.spawn((
        GameplayEntity,
        TelegraphMarker {
            timer: Timer::from_seconds(
                behavior_telegraph_duration(behavior, act, 1.0),
                TimerMode::Once,
            ),
            base_scale: radius,
        },
        Mesh3d(meshes.add(Circle::new(1.0))),
        MeshMaterial3d(material),
        ground_disc_transform(center, radius),
    ));
}

// ============================================================================
// 攻撃エンティティの生成
// ============================================================================

/// 炎テクスチャ（未使用だったアセットを [C1] の方針どおり活用する）。
pub const DRAGON_FIRE_TEXTURE: &str = "dragon/textures/Ani_Fire_A.png";

/// 突進ゾーンをボディの前方どれだけに置くか（体の前半分）。
pub const CHARGE_FOLLOW_OFFSET: f32 = 2.5;

/// 攻撃パターンの数値（`damage`, `range`, `attack_duration`）。
/// `AttackPattern` が無い場合はそのアクションの既定定数を使う。
fn pattern_values(behavior: &DragonBehavior, act: DragonAct) -> (i32, f32, f32) {
    let fallback = match act {
        DragonAct::Breath => (
            super::BREATH_DAMAGE,
            super::BREATH_RANGE,
            super::BREATH_ATTACK_DURATION,
        ),
        DragonAct::Charge => (
            super::CHARGE_DAMAGE,
            super::CHARGE_RANGE,
            super::CHARGE_ATTACK_DURATION,
        ),
        _ => (
            super::TAIL_SWEEP_DAMAGE,
            super::TAIL_SWEEP_RANGE,
            super::TAIL_SWEEP_ATTACK_DURATION,
        ),
    };

    super::get_pattern_by_act(behavior, act)
        .map(|pattern| (pattern.damage, pattern.range, pattern.attack_duration))
        .unwrap_or(fallback)
}

/// 攻撃の実体を spawn する（[P0-1] の中心）。
fn spawn_attack_entity(
    commands: &mut Commands,
    asset_server: &Res<AssetServer>,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    fx_assets: &crate::gameplay::fx::particles::FxAssets,
    act: DragonAct,
    behavior: &DragonBehavior,
    origin: Vec3,
    player_position: Option<Vec3>,
) {
    let (damage, range, attack_duration) = pattern_values(behavior, act);
    let timer = Timer::from_seconds(attack_duration, TimerMode::Once);
    let ground_center = ground_level_center(origin, player_position);

    let kind = match act {
        DragonAct::Breath => DragonAttackKind::Breath,
        DragonAct::Charge => DragonAttackKind::Charge,
        _ => DragonAttackKind::TailSweep,
    };

    match kind {
        DragonAttackKind::Breath => {
            // 発射位置は胴体前面（リギング後は口のボーン位置へ差し替える）。
            let aim = player_position
                .map(breath_aim_position)
                .unwrap_or(origin + Vec3::NEG_Z);
            let base_direction = (aim - origin).normalize_or_zero();
            let base_direction = if base_direction == Vec3::ZERO {
                Vec3::NEG_Z
            } else {
                base_direction
            };

            // phase 3（HP25%以下）は激昂し、左右へ拡散した3方向に吐く。
            // それ以外は従来どおり正面1方向。
            let spread_angles: &[f32] = if behavior.phase >= 3 {
                &[
                    -super::BREATH_ENRAGE_SPREAD_ANGLE,
                    0.0,
                    super::BREATH_ENRAGE_SPREAD_ANGLE,
                ]
            } else {
                &[0.0]
            };

            let material = materials.add(StandardMaterial {
                base_color_texture: Some(asset_server.load(DRAGON_FIRE_TEXTURE)),
                unlit: true,
                alpha_mode: AlphaMode::Add,
                ..default()
            });

            for &angle in spread_angles {
                let direction = Quat::from_rotation_y(angle) * base_direction;
                let spawn_position = origin + direction * 2.0;

                // ブレス発射の火炎エフェクト。
                crate::gameplay::fx::particles::spawn_effect(
                    commands,
                    fx_assets,
                    crate::gameplay::fx::particles::FxKind::Breath,
                    spawn_position,
                );

                commands.spawn((
                    GameplayEntity,
                    DragonAttack {
                        kind,
                        timer: timer.clone(),
                        hit_radius: BREATH_HIT_RADIUS,
                        damage,
                        hit: AttackHits {
                            targets: Vec::new(),
                        },
                        velocity: direction * BREATH_PROJECTILE_SPEED,
                        origin: spawn_position,
                        max_travel: range,
                    },
                    Mesh3d(meshes.add(Sphere::new(BREATH_HIT_RADIUS))),
                    MeshMaterial3d(material.clone()),
                    Transform::from_translation(spawn_position),
                    GlobalTransform::default(),
                ));
            }
        }
        DragonAttackKind::Charge => {
            // 突進中のボディ（足元）に追従するゾーン。位置は update_dragon_attacks が更新する。
            let direction = lunge_direction(origin, player_position);
            let center = ground_center + direction * CHARGE_FOLLOW_OFFSET;

            let material = materials.add(StandardMaterial {
                base_color: Color::srgba(1.0, 0.45, 0.1, 0.35),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            });

            commands.spawn((
                GameplayEntity,
                DragonAttack {
                    kind,
                    timer,
                    hit_radius: CHARGE_HIT_RADIUS,
                    damage,
                    hit: AttackHits {
                        targets: Vec::new(),
                    },
                    velocity: Vec3::ZERO,
                    origin: center,
                    max_travel: range,
                },
                Mesh3d(meshes.add(Circle::new(1.0))),
                MeshMaterial3d(material),
                ground_disc_transform(center, CHARGE_HIT_RADIUS),
            ));
        }
        DragonAttackKind::TailSweep => {
            // ドラゴン足元の静止ゾーン。半径は AttackPattern.range をそのまま使う。
            let material = materials.add(StandardMaterial {
                base_color: Color::srgba(0.7, 0.9, 1.0, 0.28),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            });

            commands.spawn((
                GameplayEntity,
                DragonAttack {
                    kind,
                    timer,
                    hit_radius: range,
                    damage,
                    hit: AttackHits {
                        targets: Vec::new(),
                    },
                    velocity: Vec3::ZERO,
                    origin: ground_center,
                    max_travel: 0.0,
                },
                Mesh3d(meshes.add(Circle::new(1.0))),
                MeshMaterial3d(material),
                ground_disc_transform(ground_center, range),
            ));
        }
    }
}

// ============================================================================
// 更新システム
// ============================================================================

/// 攻撃の実体を動かし、ゾーン判定を行い、寿命で消す。
///
/// ダメージは `apply_zone_damage`（`character/damage.rs`）に一本化されている（[B5]）。
pub fn update_dragon_attacks(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    dragon_query: Query<(&Transform, Option<&DragonLunge>), With<Dragon>>,
    player_query: Query<&Transform, (With<Player>, Without<Dragon>)>,
    mut attack_query: Query<
        (Entity, &mut DragonAttack, &mut Transform),
        (Without<Dragon>, Without<Player>),
    >,
    mut characters: Query<(Entity, &mut Character, &GlobalTransform)>,
    mut run_stats: Option<ResMut<RunStats>>,
) {
    // ポーズ中は世界が止まる（[B3]）。
    if pause_menu.open {
        return;
    }

    let dt = time.delta_secs();
    let player_position = player_query.single().ok().map(|t| t.translation);
    // 突進ゾーンの追従に使うドラゴン姿勢はループ外で1回だけ取得する。
    let dragon_pose = dragon_query
        .single()
        .ok()
        .map(|(transform, lunge)| {
            (
                transform.translation,
                lunge.map(|lunge| lunge.direction).unwrap_or(Vec3::NEG_Z),
            )
        });

    for (entity, mut attack, mut transform) in attack_query.iter_mut() {
        attack.timer.tick(time.delta());

        match attack.kind {
            DragonAttackKind::Breath => {
                // 炎弾は直進する。
                transform.translation += attack.velocity * dt;
            }
            DragonAttackKind::Charge => {
                // 突進ゾーンはドラゴンの足元に追従する（ボディアタック）。
                if let Some((dragon_translation, direction)) = dragon_pose {
                    transform.translation =
                        ground_level_center(dragon_translation, player_position)
                            + direction * CHARGE_FOLLOW_OFFSET;
                }
            }
            // 尻尾払いは発生位置に固定。
            DragonAttackKind::TailSweep => {}
        }

        let center = transform.translation;
        // 1つの攻撃が敵1体に与えるヒットは1回だけ（AttackHits が管理）。
        let (hit_radius, damage) = (attack.hit_radius, attack.damage);
        let just_dodges = apply_zone_damage(
            &mut attack.hit,
            center,
            hit_radius,
            damage,
            Team::Enemy,
            &mut characters,
        );
        if let Some(stats) = run_stats.as_deref_mut() {
            stats.record_dodge_successes(just_dodges);
        }

        let traveled = (center - attack.origin).length();
        let out_of_range = attack.kind == DragonAttackKind::Breath && traveled > attack.max_travel;

        if attack.timer.is_finished() || out_of_range {
            commands.entity(entity).despawn();
        }
    }
}

/// 突進中のドラゴンの移動。
///
/// `RigidBody::Static` は avian が速度を適用しないため `LinearVelocity` ではなく
/// Transform と avian の `Position` を直接書き換える（avian のドキュメント:
/// 静的ボディを動かす唯一の方法は位置を手で変えること）。
/// 移動量は `sin` カーブなので必ず元の位置に戻る。
pub fn update_dragon_lunge(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut query: Query<(Entity, &mut DragonLunge, &mut Transform, &mut Position), With<Dragon>>,
) {
    if pause_menu.open {
        return;
    }

    let dt = time.delta_secs();

    for (entity, mut lunge, mut transform, mut position) in query.iter_mut() {
        lunge.elapsed += dt;

        let progress = if lunge.duration > 0.0 {
            (lunge.elapsed / lunge.duration).clamp(0.0, 1.0)
        } else {
            1.0
        };

        let offset = lunge.direction * lunge.distance * (std::f32::consts::PI * progress).sin();
        let translation = lunge.origin + offset;

        transform.translation = translation;
        position.0 = translation;

        if progress >= 1.0 {
            commands.entity(entity).remove::<DragonLunge>();
        }
    }
}

/// 予兆マーカーを進行に合わせて拡大し、予兆時間の経過で消す。
pub fn update_telegraph_markers(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut query: Query<(Entity, &mut TelegraphMarker, &mut Transform)>,
) {
    if pause_menu.open {
        return;
    }

    for (entity, mut marker, mut transform) in query.iter_mut() {
        marker.timer.tick(time.delta());

        // 予兆の進行に合わせてわずかに広げ「これから来る」ことを示す。
        let progress = marker.timer.fraction();
        transform.scale = Vec3::splat(marker.base_scale * (0.9 + 0.1 * progress));

        if marker.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breath_projectile_keeps_the_telegraphed_target_when_player_moves() {
        let origin = Vec3::new(2.0, 10.0, -3.0);
        let player_at_telegraph = Vec3::new(12.0, 0.0, 8.0);
        let player_at_launch = Vec3::new(-7.0, 0.0, 4.0);
        let behavior = DragonBehavior::default();

        let locked_target = breath_target(origin, Some(player_at_telegraph));
        let (marker_center, _) =
            telegraph_target(DragonAct::Breath, &behavior, origin, Some(locked_target));
        let projectile_target =
            breath_attack_target(Some(locked_target), origin, Some(player_at_launch));
        let projectile_aim = breath_aim_position(projectile_target);

        assert_eq!(marker_center, player_at_telegraph);
        assert_eq!(projectile_target, marker_center);
        assert_eq!(projectile_aim.x, marker_center.x);
        assert_eq!(projectile_aim.z, marker_center.z);
        assert_ne!(projectile_target, player_at_launch);
    }
}
