//! 闘技場の purpleCrystal：ドラゴンHPが閾値を割った時に出現する
//! 時限式の追加破壊対象。
//!
//! 仕様:
//! - ドラゴンHPが 50% / 20% を割るたびに、ドラゴンを中心とした
//!   円状にクリスタルが出現する（フェーズごとに1回ずつ）。
//! - 制限時間内に全て壊すと大ダメージ。1つ壊すごとに小ダメージ。
//! - 時間切れになると、残っているクリスタル1つにつきドラゴンが回復する。
//!
//! 破壊判定は木箱（breakable.rs）と同じ攻撃ゾーンを共用する
//! （`collect_attack_zones`）。クリスタルは1ヒットで砕ける。

use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy_kira_audio::prelude::Audio;

use crate::gameplay::breakable::collect_attack_zones;
use crate::gameplay::character::Character;
use crate::gameplay::player::attack::{HomingSword, SwordAttack};
use crate::gameplay::player::skill::IceConeAttack;
use crate::gameplay::player::weapon::HeldSword;
use crate::gameplay::sound::{SoundAssets, SoundSettings, play_combat_sword_hit};
use super::DragonSpawnIntro;
use crate::gameplay::{Dragon, GameplayEntity, LocalPlayer, PauseMenuState};

// ============================================================================
// 定数
// ============================================================================

/// クリスタルのビジュアルGLB。
pub const PURPLE_CRYSTAL_GLTF: &str = "3d/dragon/purpleCrystal.glb";

/// クリスタルウェーブ機能のON/OFF。
/// false にすると出現・時間切れ・破壊判定の全てを停止する。
pub const CRYSTAL_WAVES_ENABLED: bool = true;

/// クリスタルの当たり判定半径（中心からの距離）。
const CRYSTAL_HIT_RADIUS: f32 = 2.4;
/// ビジュアルのスケール。GLBは約2.4×2.8mなので3倍でボス級の大きさにする。
const CRYSTAL_VISUAL_SCALE: f32 = 3.0;
/// 1回目のウェーブが出るHP割合（50%）。
const CRYSTAL_WAVE_HP_THRESHOLD_1: f32 = 0.5;
/// 2回目のウェーブが出るHP割合（20%）。
const CRYSTAL_WAVE_HP_THRESHOLD_2: f32 = 0.2;
/// HP50%時の波：クリスタル数。
const CRYSTAL_WAVE_PHASE2_COUNT: usize = 6;
/// HP20%時の波：こちらは多めに出す。
const CRYSTAL_WAVE_PHASE3_COUNT: usize = 8;
/// ドラゴン中心からの配置半径。
const CRYSTAL_WAVE_RADIUS: f32 = 12.0;
/// クリスタル出現から時間切れまでの秒数。
const CRYSTAL_WAVE_LIFETIME: f32 = 20.0;
/// 1つ壊すごとのドラゴンダメージ。
const CRYSTAL_BREAK_DAMAGE: i32 = 15;
/// 全て壊した時の追加大ダメージ。
const CRYSTAL_CLEAR_DAMAGE: i32 = 150;
/// 時間切れ時、残り1つにつきドラゴンが回復するHP。
const CRYSTAL_HEAL_PER_CRYSTAL: i32 = 30;
/// 地面スナップ用レイの開始高さと飛距離。
const CRYSTAL_SNAP_RAY_UP: f32 = 30.0;
const CRYSTAL_SNAP_RAY_DISTANCE: f32 = 80.0;
/// 地面ヒット点からの浮かせ量（めり込み防止）。
const CRYSTAL_GROUND_LIFT: f32 = 0.2;

// ============================================================================
// コンポーネント / リソース
// ============================================================================

/// 闘技場に出現したクリスタル1つ。破壊されるとエンティティごと消える。
#[derive(Component)]
pub struct BreakableCrystal {
    /// true になったら以後の攻撃判定を無視する（多重破壊防止）。
    pub broken: bool,
    /// 所属する波（CrystalWave）のエンティティ。
    pub wave: Entity,
    /// 中心からの当たり判定半径。
    pub radius: f32,
}

/// 1回の出現ウェーブを管理する親エンティティ。
/// 残り数・制限時間・全破壊ボーナス適用済みフラグを持つ。
#[derive(Component)]
pub struct CrystalWave {
    /// 対象のドラゴン。
    pub dragon: Entity,
    /// 制限時間タイマー。終了時に残りクリスタル分の回復が入る。
    pub timer: Timer,
    /// 未破壊のクリスタル数。
    pub remaining: usize,
    /// 全破壊ボーナスを適用済みか。
    pub cleared: bool,
}

/// 各フェーズの波を出現済みか管理するリソース。
/// `spawned[phase]` = そのフェーズの波を出したか。
/// ドラゴン出現時にリセットされる（scene.rs の spawn_dragon）。
#[derive(Resource, Default)]
pub struct CrystalWaveTracker {
    spawned: [bool; 4],
}

/// ドラゴン→クリスタルへ伸びる紫の回復リンクビーム。
/// 「このクリスタルを壊さないとドラゴンが回復する」ことを
/// レーダーのように可視化する。対象クリスタルが消えると一緒に消える。
#[derive(Component)]
pub struct CrystalLinkBeam {
    /// リンク先のクリスタルエンティティ。
    crystal: Entity,
}

// ============================================================================
// スポーン
// ============================================================================

/// 指定位置にクリスタルを1つ出す。`position` は底面中央のワールド座標。
fn spawn_crystal(
    commands: &mut Commands,
    asset_server: &Res<AssetServer>,
    position: Vec3,
    wave: Entity,
) {
    let root = commands
        .spawn((
            GameplayEntity,
            BreakableCrystal {
                broken: false,
                wave,
                radius: CRYSTAL_HIT_RADIUS,
            },
            Transform::from_translation(position),
            GlobalTransform::default(),
        ))
        .id();

    // ビジュアル：GLBのメッシュは原点より下に伸びる
    // （bounds y -2.12..0.71、x/z も +0.5 ずれ）ので、
    // 底面が地面に来て中央に来るよう補正した Transform を掛ける。
    commands.spawn((
        WorldAssetRoot(
            asset_server.load(GltfAssetLabel::Scene(0).from_asset(PURPLE_CRYSTAL_GLTF)),
        ),
        Visibility::Inherited,
        Transform::from_xyz(
            -0.5 * CRYSTAL_VISUAL_SCALE,
            2.12 * CRYSTAL_VISUAL_SCALE,
            -0.5 * CRYSTAL_VISUAL_SCALE,
        )
        .with_scale(Vec3::splat(CRYSTAL_VISUAL_SCALE)),
        GlobalTransform::default(),
        ChildOf(root),
    ));
}

/// クリスタルをドラゴン中心の円状に `count` 個出す。
/// `angle_offset` で2回目の波の配置をずらす。
#[allow(clippy::too_many_arguments)]
fn spawn_crystal_wave(
    commands: &mut Commands,
    asset_server: &Res<AssetServer>,
    spatial_query: &SpatialQuery,
    dragon: Entity,
    dragon_pos: Vec3,
    count: usize,
    angle_offset: f32,
) {
    let wave = commands
        .spawn((
            GameplayEntity,
            CrystalWave {
                dragon,
                timer: Timer::from_seconds(CRYSTAL_WAVE_LIFETIME, TimerMode::Once),
                remaining: count,
                cleared: false,
            },
        ))
        .id();

    for index in 0..count {
        let angle = ring_angle(index, count, angle_offset);
        let x = dragon_pos.x + angle.cos() * CRYSTAL_WAVE_RADIUS;
        let z = dragon_pos.z + angle.sin() * CRYSTAL_WAVE_RADIUS;
        let y = crystal_ground_height(spatial_query, x, z, dragon_pos.y) + CRYSTAL_GROUND_LIFT;
        spawn_crystal(commands, asset_server, Vec3::new(x, y, z), wave);
    }

    info!("[Crystal] wave spawned: count={count} center={dragon_pos:?}");
}

/// 円状配置の `index` 番目の角度（ラジアン）。
/// `count` 等分し `offset` で全体を回転させる。
fn ring_angle(index: usize, count: usize, offset: f32) -> f32 {
    offset + index as f32 / count.max(1) as f32 * std::f32::consts::TAU
}

/// 指定XZの地面高さを真下へのレイで求める。
/// 地面が見つからない場合は fallback_y を返す。
fn crystal_ground_height(
    spatial_query: &SpatialQuery,
    x: f32,
    z: f32,
    fallback_y: f32,
) -> f32 {
    let origin = Vec3::new(x, fallback_y + CRYSTAL_SNAP_RAY_UP, z);
    crate::gameplay::ray_debug::cast_ray(
        spatial_query,
        origin,
        Dir3::NEG_Y,
        CRYSTAL_SNAP_RAY_DISTANCE,
        true,
        &SpatialQueryFilter::default(),
    )
    .filter(|hit| hit.normal.y >= crate::gameplay::MIN_GROUND_NORMAL_Y)
    .map(|hit| origin.y - hit.distance)
    .unwrap_or(fallback_y)
}

// ============================================================================
// フェーズ検出 → ウェーブ出現 / 時間切れ処理
// ============================================================================

/// ドラゴンのHP割合を監視し、50%/20% 割れで
/// クリスタルのウェーブを出現させる（各閾値1回ずつ）。
pub fn update_crystal_waves(
    mut commands: Commands,
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    asset_server: Res<AssetServer>,
    mut tracker: ResMut<CrystalWaveTracker>,
    dragon_query: Query<
        (Entity, &Character, &GlobalTransform),
        (With<Dragon>, Without<DragonSpawnIntro>),
    >,
) {
    if pause_menu.open || !CRYSTAL_WAVES_ENABLED {
        return;
    }

    // --- 出現トリガー（HP割合で判定。フェーズ境界とは独立） ---
    if let Ok((dragon_entity, character, dragon_transform)) = dragon_query.single() {
        let dragon_pos = dragon_transform.translation();
        let hp_ratio = character.hp as f32 / character.max_hp.max(1) as f32;
        if hp_ratio <= CRYSTAL_WAVE_HP_THRESHOLD_1 && !tracker.spawned[2] {
            tracker.spawned[2] = true;
            spawn_crystal_wave(
                &mut commands,
                &asset_server,
                &spatial_query,
                dragon_entity,
                dragon_pos,
                CRYSTAL_WAVE_PHASE2_COUNT,
                0.0,
            );
        }
        if hp_ratio <= CRYSTAL_WAVE_HP_THRESHOLD_2 && !tracker.spawned[3] {
            tracker.spawned[3] = true;
            spawn_crystal_wave(
                &mut commands,
                &asset_server,
                &spatial_query,
                dragon_entity,
                dragon_pos,
                CRYSTAL_WAVE_PHASE3_COUNT,
                0.7,
            );
        }
    }
}

/// 各ウェーブの制限時間を進め、時間切れ時に
/// 残りクリスタル1つにつきドラゴンを回復させる。
///
/// `update_crystal_waves` とは別システムにしている：
/// こちらは `&mut Character` を取るため、HP読み取り用の
/// `&Character` クエリと同じシステムに置けない（B0001競合）。
pub fn tick_crystal_waves(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut waves: Query<(Entity, &mut CrystalWave)>,
    crystals: Query<(Entity, &GlobalTransform, &BreakableCrystal)>,
    mut characters: Query<&mut Character>,
    fx_assets: Res<crate::gameplay::fx::particles::FxAssets>,
    settings: Res<crate::menu::settings::GameSettings>,
) {
    if pause_menu.open || !CRYSTAL_WAVES_ENABLED {
        return;
    }

    // --- 時間切れ処理：残りクリスタル1つにつきドラゴンが回復 ---
    for (wave_entity, mut wave) in &mut waves {
        wave.timer.tick(time.delta());
        if !wave.timer.is_finished() {
            continue;
        }

        // この波に残っているクリスタルを集める（破壊済みは即despawn済み）。
        let mut remaining: Vec<(Entity, Vec3)> = Vec::new();
        for (crystal_entity, crystal_transform, crystal) in &crystals {
            if crystal.wave == wave_entity && !crystal.broken {
                remaining.push((crystal_entity, crystal_transform.translation()));
            }
        }
        let heal = CRYSTAL_HEAL_PER_CRYSTAL * remaining.len() as i32;
        if heal > 0
            && let Ok(mut dragon_character) = characters.get_mut(wave.dragon)
        {
            let before = dragon_character.hp;
            dragon_character.hp = (dragon_character.hp + heal).min(dragon_character.max_hp);
            info!("[Crystal] wave expired: heal={heal} (hp {before} -> {})", dragon_character.hp);
        }

        // 残りクリスタルは回復エフェクトを出して消える。
        if settings.fx_mesh_particles_enabled {
            for (_, pos) in &remaining {
                crate::gameplay::fx::particles::spawn_effect(
                    &mut commands,
                    &fx_assets,
                    crate::gameplay::fx::particles::FxKind::Guard,
                    *pos + Vec3::Y * 1.0,
                );
            }
        }
        for (crystal_entity, _) in remaining {
            commands.entity(crystal_entity).despawn();
        }
        commands.entity(wave_entity).despawn();
    }
}

// ============================================================================
// ドラゴン→クリスタルの回復リンクビーム
// ============================================================================

/// ビームの太さ（メッシュのXYスケール）と明滅の速さ。
const LINK_BEAM_THICKNESS: f32 = 0.18;
const LINK_BEAM_PULSE_SPEED: f32 = 5.0;
/// ビームの両端の高さオフセット（ドラゴン胸元／クリスタル中央付近）。
const LINK_BEAM_DRAGON_HEIGHT: f32 = 3.0;
const LINK_BEAM_CRYSTAL_HEIGHT: f32 = 2.0;

/// 未破壊のクリスタルそれぞれに、ドラゴンから伸びる紫のビームを維持する。
/// クリスタルが破壊・時間切れで消えるとビームも消える。
pub fn update_crystal_link_beams(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    dragon_query: Query<&GlobalTransform, (With<Dragon>, Without<DragonSpawnIntro>)>,
    crystals: Query<(Entity, &GlobalTransform, &BreakableCrystal)>,
    mut beams: Query<(Entity, &mut Transform, &CrystalLinkBeam)>,
    settings: Res<crate::menu::settings::GameSettings>,
) {
    if pause_menu.open || !CRYSTAL_WAVES_ENABLED || !settings.fx_mesh_particles_enabled {
        return;
    }
    let Ok(dragon_transform) = dragon_query.single() else {
        return;
    };
    let dragon_pos = dragon_transform.translation() + Vec3::Y * LINK_BEAM_DRAGON_HEIGHT;

    // crystal -> beam entity の対応表。
    let mut beam_by_crystal: std::collections::HashMap<Entity, Entity> =
        std::collections::HashMap::new();
    for (beam_entity, _, beam) in &beams {
        beam_by_crystal.insert(beam.crystal, beam_entity);
    }

    // 未破壊クリスタルを集め、ビームを spawn または更新する。
    let mut alive_crystals: Vec<(Entity, Vec3)> = Vec::new();
    for (crystal_entity, crystal_transform, crystal) in &crystals {
        if crystal.broken {
            continue;
        }
        let crystal_pos =
            crystal_transform.translation() + Vec3::Y * LINK_BEAM_CRYSTAL_HEIGHT;
        alive_crystals.push((crystal_entity, crystal_pos));

        if let Some(&beam_entity) = beam_by_crystal.get(&crystal_entity) {
            if let Ok((_, mut beam_transform, _)) = beams.get_mut(beam_entity) {
                place_link_beam(&mut beam_transform, dragon_pos, crystal_pos, time.elapsed_secs());
            }
        } else {
            spawn_link_beam(
                &mut commands,
                &mut meshes,
                &mut materials,
                crystal_entity,
                dragon_pos,
                crystal_pos,
            );
        }
    }

    // クリスタルが消えた（破壊・時間切れ）ビームを掃除する。
    for (beam_entity, _, beam) in &beams {
        if !alive_crystals.iter().any(|(entity, _)| *entity == beam.crystal) {
            commands.entity(beam_entity).despawn();
        }
    }
}

/// ビームを dragon_pos → crystal_pos の線分上に配置する。
/// Z軸方向に長さ1の直方体メッシュを使い、スケールで伸ばす。
fn place_link_beam(
    transform: &mut Transform,
    dragon_pos: Vec3,
    crystal_pos: Vec3,
    elapsed: f32,
) {
    let mid = (dragon_pos + crystal_pos) * 0.5;
    let delta = crystal_pos - dragon_pos;
    let length = delta.length().max(0.001);
    let dir = delta / length;
    // 明滅：太さを時間で脈動させる。
    let pulse = 1.0 + 0.35 * (elapsed * LINK_BEAM_PULSE_SPEED).sin();
    let thickness = LINK_BEAM_THICKNESS * pulse;

    *transform = Transform::from_translation(mid)
        .with_rotation(Quat::from_rotation_arc(Vec3::Z, dir))
        .with_scale(Vec3::new(thickness, thickness, length));
}

/// 紫の加算合成ビームを1本スポーンする。
fn spawn_link_beam(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    crystal: Entity,
    dragon_pos: Vec3,
    crystal_pos: Vec3,
) {
    let material = materials.add(StandardMaterial {
        base_color: Color::srgba(0.65, 0.25, 1.0, 0.55),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        ..default()
    });
    let mut transform = Transform::default();
    place_link_beam(&mut transform, dragon_pos, crystal_pos, 0.0);
    commands.spawn((
        GameplayEntity,
        CrystalLinkBeam { crystal },
        Mesh3d(meshes.add(Cuboid::new(1.0, 1.0, 1.0))),
        MeshMaterial3d(material),
        transform,
        GlobalTransform::default(),
    ));
}

// ============================================================================
// 攻撃ゾーンとの距離判定 → 破壊
// ============================================================================

/// 攻撃ゾーンがクリスタルに届いたら破壊し、
/// ドラゴンへ小ダメージ（全破壊時は追加で大ダメージ）を与える。
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn detect_crystal_hits(
    mut commands: Commands,
    pause_menu: Res<PauseMenuState>,
    mut crystals: Query<(Entity, &GlobalTransform, &mut BreakableCrystal)>,
    mut waves: Query<&mut CrystalWave>,
    mut characters: Query<&mut Character>,
    sword_attacks: Query<(&SwordAttack, &HeldSword), Without<HomingSword>>,
    homing_swords: Query<(Entity, &HomingSword)>,
    homing_positions: Query<&GlobalTransform, With<HomingSword>>,
    ice_cones: Query<(&IceConeAttack, &GlobalTransform)>,
    player_transforms: Query<&Transform, With<LocalPlayer>>,
    sound_assets: Res<SoundAssets>,
    sound_settings: Res<SoundSettings>,
    audio: Res<Audio>,
    fx_assets: Res<crate::gameplay::fx::particles::FxAssets>,
    settings: Res<crate::menu::settings::GameSettings>,
) {
    if pause_menu.open || !CRYSTAL_WAVES_ENABLED {
        return;
    }

    let hits = collect_attack_zones(
        &sword_attacks,
        &homing_swords,
        &homing_positions,
        &ice_cones,
        &player_transforms,
    );
    if hits.is_empty() {
        return;
    }

    // 各ゾーンについて、範囲内のクリスタルを近い順に最大 limit 個だけ選ぶ。
    let mut to_break: Vec<(Entity, Vec3, Entity)> = Vec::new(); // (crystal, pos, wave)
    for (center, radius, limit) in &hits {
        let mut candidates: Vec<(Entity, Vec3, f32, Entity)> = Vec::new();
        for (crystal_entity, crystal_transform, crystal) in &crystals {
            if crystal.broken {
                continue;
            }
            let crystal_pos = crystal_transform.translation();
            let distance = center.distance(crystal_pos);
            if distance <= radius + crystal.radius {
                candidates.push((crystal_entity, crystal_pos, distance, crystal.wave));
            }
        }
        candidates.sort_by(|a, b| a.2.total_cmp(&b.2));
        for (entity, pos, _, wave) in candidates.into_iter().take(*limit) {
            to_break.push((entity, pos, wave));
        }
    }
    to_break.sort_by_key(|(entity, _, _)| *entity);
    to_break.dedup_by_key(|(entity, _, _)| *entity);

    let mut broke_any = false;
    for (crystal_entity, crystal_pos, wave_entity) in to_break {
        let Ok((_, _, mut crystal)) = crystals.get_mut(crystal_entity) else {
            continue;
        };
        if crystal.broken {
            continue;
        }
        crystal.broken = true;
        broke_any = true;

        // 砕けるエフェクトを出してエンティティごと消す。
        if settings.fx_mesh_particles_enabled {
            crate::gameplay::fx::particles::spawn_effect(
                &mut commands,
                &fx_assets,
                crate::gameplay::fx::particles::FxKind::HitIce,
                crystal_pos + Vec3::Y * 1.0,
            );
        }
        commands.entity(crystal_entity).despawn();

        // 波の残り数を減らし、ドラゴンへ小ダメージ。
        if let Ok(mut wave) = waves.get_mut(wave_entity) {
            wave.remaining = wave.remaining.saturating_sub(1);
            if let Ok(mut dragon_character) = characters.get_mut(wave.dragon) {
                dragon_character.damage_detection_total += CRYSTAL_BREAK_DAMAGE;
            }
            // 全破壊：追加で大ダメージ（一度だけ）。
            if wave.remaining == 0 && !wave.cleared {
                wave.cleared = true;
                if let Ok(mut dragon_character) = characters.get_mut(wave.dragon) {
                    dragon_character.damage_detection_total += CRYSTAL_CLEAR_DAMAGE;
                }
                info!("[Crystal] all crystals broken: clear bonus damage");
            }
        }
    }

    if broke_any {
        play_combat_sword_hit(&sound_assets, &sound_settings, &audio);
    }
}

// ============================================================================
// テスト
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracker_defaults_to_no_waves_spawned() {
        let tracker = CrystalWaveTracker::default();
        assert!(tracker.spawned.iter().all(|spawned| !*spawned));
    }

    #[test]
    fn ring_angle_splits_circle_evenly() {
        let count = 6;
        let angles: Vec<f32> = (0..count).map(|i| ring_angle(i, count, 0.0)).collect();
        // 隣接角の差は 2π/count。
        let step = std::f32::consts::TAU / count as f32;
        for pair in angles.windows(2) {
            assert!((pair[1] - pair[0] - step).abs() < 1e-5);
        }
        // 先頭と末尾+1周は一致する。
        assert!((angles[0] + std::f32::consts::TAU - angles[count - 1] - step).abs() < 1e-5);
    }

    #[test]
    fn ring_angle_applies_offset() {
        assert!((ring_angle(0, 8, 0.7) - 0.7).abs() < 1e-6);
    }

    #[test]
    fn ring_angle_handles_zero_count() {
        // count=0 でも panic しない。
        let _ = ring_angle(0, 0, 0.0);
    }

    #[test]
    fn wave_counts_are_positive_and_lifetime_is_reasonable() {
        assert!(CRYSTAL_WAVE_PHASE2_COUNT > 0);
        assert!(CRYSTAL_WAVE_PHASE3_COUNT > 0);
        assert!(CRYSTAL_WAVE_LIFETIME > 0.0);
        // 大ダメージは小ダメージより大きいはず。
        assert!(CRYSTAL_CLEAR_DAMAGE > CRYSTAL_BREAK_DAMAGE);
        // 時間切れの回復ペナルティは小ダメージより大きい（破壊を急かす）。
        assert!(CRYSTAL_HEAL_PER_CRYSTAL > CRYSTAL_BREAK_DAMAGE);
    }
}
