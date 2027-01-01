//! パリィ・オーラ（エネルギー殻）演出。
//!
//! 旧実装（`parry_glow`）はパリィ中にプレイヤー全メッシュの
//! マテリアルを unlit オレンジへ差し替えており、「キャラクター本体が
//! オレンジに染まる」問題があった。本実装はプレイヤーの各
//! `SkinnedMesh` エンティティを複製し、専用の `ParryAuraMaterial`
//! （Fresnel + ノイズの WGSL シェーダ）を持つ「外殻」メッシュを
//! 子として追加する。スキニングはジョイント行列から頂点を変形する
//! ため殻は骨格アニメーションへ完全追従し、本体マテリアルは不変。
//!
//! 状態:
//! - ParryActive: パリィ系タイマーが生きている間、殻を表示。
//! - ParrySuccess: `ParryImpactEvent` / `last_defense_result` を検出し、
//!   強度スパイク＋プレイヤー中心のオレンジ・ショックウェーブを発火。
//! - ParryFailed: 成功バーストは出さず、終了後は自然にフェード。
//! - ParryEnding: パリィ終了後 ~0.4s で強度を指数減衰させて消去。

use std::collections::HashSet;

use bevy::mesh::skinning::SkinnedMesh;
use bevy::prelude::*;

use crate::gameplay::character::{Character, DefenseResultKind};
use crate::gameplay::fx::parry_impact::ParryImpactEvent;
use crate::gameplay::{PauseMenuState, Player};
use crate::vfx::bridge::StylizedVfxEvent;
use crate::vfx::materials::ParryAuraMaterial;

/// パリィ殻メッシュの強度追従速度（/秒）。
const AURA_ATTACK_RATE: f32 = 7.0;
const AURA_RELEASE_RATE: f32 = 2.6;
/// 成功バーストの余韻の減衰速度（/秒）。
const AURA_PULSE_DECAY: f32 = 2.4;
/// バースト時の強度上乗せ。
const AURA_SUCCESS_BONUS: f32 = 1.15;
/// この強度を下回ったら殻を消去する。
const AURA_DESPAWN_THRESHOLD: f32 = 0.01;
/// パリィ成功時にキャラクター中心へ出すショックウェーブの半径。
const PARRY_BURST_RADIUS: f32 = 2.0;

/// パリィ・オーラ殻。プレイヤーのスキンドメッシュを複製した
/// 外殻エンティティに付与する。
#[derive(Component)]
pub struct ParryAuraShell {
    /// この殻専用のマテリアル（強度・時間を毎フレーム更新する）。
    pub material: Handle<ParryAuraMaterial>,
    /// スムージング済みの基本強度 0..1。
    pub intensity: f32,
    /// 成功バーストの余韻 0..1（減衰する）。
    pub pulse: f32,
}

fn collect_descendants(
    entity: Entity,
    children_query: &Query<&Children>,
    out: &mut Vec<Entity>,
) {
    let Ok(children) = children_query.get(entity) else {
        return;
    };
    for child in children.iter() {
        out.push(child);
        collect_descendants(child, children_query, out);
    }
}

/// プレイヤー配下のスキンドメッシュを走査し、オーラ殻の
/// スポーン・強度更新・消去を行う。
#[allow(clippy::too_many_arguments)]
pub fn update_player_parry_aura(
    time: Res<Time>,
    pause: Res<PauseMenuState>,
    settings: Option<Res<crate::menu::settings::GameSettings>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut aura_materials: ResMut<Assets<ParryAuraMaterial>>,
    mut vfx_events: MessageWriter<StylizedVfxEvent>,
    players: Query<(Entity, &Character, &GlobalTransform), With<Player>>,
    children_query: Query<&Children>,
    sources: Query<(Entity, &Mesh3d, &SkinnedMesh)>,
    all_meshes: Query<&Mesh3d>,
    has_visibility: Query<(), With<Visibility>>,
    mut shells: Query<(
        Entity,
        &ChildOf,
        &mut ParryAuraShell,
        &MeshMaterial3d<ParryAuraMaterial>,
    )>,
    mut impact_events: MessageReader<ParryImpactEvent>,
    mut success_latch: Local<bool>,
) {
    if pause.open {
        return;
    }
    let Some((player_entity, character, player_gt)) = players.iter().next() else {
        return;
    };

    let dt = time.delta_secs();
    let now = time.elapsed_secs();

    let enabled = crate::gameplay::constants::PARRY_AURA_SHELL
        && settings
            .as_deref()
            .is_none_or(|s| s.fx_parry_effect_enabled);
    // パリィ「実行中」全体をオーラで包む（成功・空振り・被弾を問わない）。
    // 既存の点灯条件と同一: 試行ロック＋判定窓＋硬直＋カウンター窓。
    let active = enabled
        && (character.parry_cooldown > 0.0
            || character.parry_window > 0.0
            || character.parry_recovery > 0.0
            || character.parry_counter_timer > 0.0);

    // --- 成功検出 -----------------------------------------------------
    // ParryImpactEvent はパリィ成立の接触イベント（PARRY_IMPACT_RINGS
    // でゲートされる場合があるため last_defense_result でも拾う）。
    let mut success = false;
    for _ in impact_events.read() {
        success = true;
    }
    // last_defense_result は成功後 ~4 秒保持されるため、立ち上がり
    // エッジのみをバースト条件にする（連続フレームの多重発火を防ぐ）。
    // 窓内の連続パリィ成功は ParryImpactEvent 側が個別に拾う。
    let was_success = *success_latch;
    let is_success = character.last_defense_result == Some(DefenseResultKind::ParrySuccess);
    *success_latch = is_success;
    if is_success && !was_success {
        success = true;
    }
    if success {
        // プレイヤー中心（胸元）へオレンジの制動ショックウェーブ。
        // 既存の接触点リング/炎とは別レイヤーの「身体を包む」パルス。
        let center = player_gt.translation() + Vec3::Y * 1.0;
        vfx_events.write(StylizedVfxEvent::ParryBurst {
            position: center,
            radius: PARRY_BURST_RADIUS,
        });
    }

    // --- 殻の収集 -----------------------------------------------------
    let mut descendants = Vec::new();
    descendants.push(player_entity);
    collect_descendants(player_entity, &children_query, &mut descendants);

    // 殻エンティティ自身と、その複製元（親）をスポーン対象から除く。
    // （殻も SkinnedMesh+Mesh3d を持つため、自分自身の殻を
    //   更に複製しないよう entity 集合でも弾く）
    let mut shell_entities: HashSet<Entity> = HashSet::new();
    let mut shell_parents: HashSet<Entity> = HashSet::new();
    for (entity, child_of, _, _) in shells.iter() {
        shell_entities.insert(entity);
        shell_parents.insert(child_of.parent());
    }

    // --- スポーン（パリィ中のみ。終了後のフェードは既存殻で行う）-----
    // プレイヤーはスキンドメッシュ1枚＋ボーン追従の剛体メッシュ群で
    // 構成される。スキン付きは SkinnedMesh を複製して骨格へ追従させ、
    // 非スキン（武器・頭部・装飾パーツ等）は同じ親の下に
    // Transform 追従の殻を置く。シェーダは SKINNED 定義の有無で
    // どちらの経路も処理する。
    if active {
        let mut spawned = 0usize;
        for entity in &descendants {
            if shell_parents.contains(entity) || shell_entities.contains(entity) {
                continue;
            }
            let material = aura_materials.add(ParryAuraMaterial::parry());
            let burst = if success { AURA_SUCCESS_BONUS } else { 0.0 };
            let shell = ParryAuraShell {
                material,
                intensity: 0.0,
                pulse: burst,
            };
            if let Ok((_, mesh3d, skinned)) = sources.get(*entity) {
                commands.spawn((
                    Mesh3d(mesh3d.0.clone()),
                    MeshMaterial3d::<ParryAuraMaterial>(shell.material.clone()),
                    skinned.clone(),
                    Transform::default(),
                    Visibility::Inherited,
                    ChildOf(*entity),
                    shell,
                ));
                spawned += 1;
            } else if let Ok(mesh3d) = all_meshes.get(*entity) {
                commands.spawn((
                    Mesh3d(mesh3d.0.clone()),
                    MeshMaterial3d::<ParryAuraMaterial>(shell.material.clone()),
                    Transform::default(),
                    Visibility::Inherited,
                    ChildOf(*entity),
                    shell,
                ));
                spawned += 1;
            }
        }
        if spawned > 0 {
            let total_meshes = descendants
                .iter()
                .filter(|e| all_meshes.get(**e).is_ok())
                .count();
            let meshes_without_vis = descendants
                .iter()
                .filter(|e| {
                    all_meshes.get(**e).is_ok() && has_visibility.get(**e).is_err()
                })
                .count();
            info!(
                "[ParryAura] spawned {spawned} shells / mesh_entities={total_meshes} no_vis={meshes_without_vis} (success={success})"
            );
        }
    }

    // --- デバッグ: KAKEN_AURA_DEBUG 時にプレイヤーへ単純な箱を1個だけ
    // オーラマテリアルで被せ、殻経路（スキン/複製）とマテリアル経路を
    // 分離して切り分ける。殻スポーン済みなら二重に出さない。
    if active
        && std::env::var_os("KAKEN_AURA_DEBUG").is_some()
        && !shells.iter().any(|(_, co, _, _)| co.parent() == player_entity)
    {
        let mesh = meshes.add(Cuboid::new(0.6, 1.8, 0.6));
        let material = aura_materials.add(ParryAuraMaterial::parry());
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d::<ParryAuraMaterial>(material.clone()),
            Transform::from_xyz(0.0, 0.9, 0.0),
            Visibility::Inherited,
            ChildOf(player_entity),
            ParryAuraShell {
                material,
                intensity: 0.0,
                pulse: 0.0,
            },
        ));
    }

    // --- 強度更新・フェード・消去 ------------------------------------
    // 基本強度は脈動する。成功時は pulse が上乗せされて一瞬強くなる。
    let breathe = (now * 14.0).sin() * 0.5 + 0.5;
    let mut target = if active { 0.85 + breathe * 0.15 } else { 0.0 };
    // 検証用: KAKEN_AURA_FORCE=<強度> でパリィ中の強度を強制上書きする。
    if active
        && let Ok(v) = std::env::var("KAKEN_AURA_FORCE")
        && let Ok(f) = v.parse::<f32>()
    {
        target = f;
    }

    let mut despawn: Vec<(Entity, Handle<ParryAuraMaterial>)> = Vec::new();
    for (entity, _, mut shell, mat) in &mut shells {
        let rate = if target > shell.intensity {
            AURA_ATTACK_RATE
        } else {
            AURA_RELEASE_RATE
        };
        shell.intensity += (target - shell.intensity) * (1.0 - (-rate * dt).exp());
        shell.pulse = (shell.pulse - AURA_PULSE_DECAY * dt).max(0.0);
        if success {
            shell.pulse = shell.pulse.max(1.0);
        }

        let effective = (shell.intensity + shell.pulse * AURA_SUCCESS_BONUS).min(2.6);
        if let Some(mut material) = aura_materials.get_mut(&mat.0) {
            material.params.x = effective;
            material.params.y = now;
        }

        if !active
            && shell.pulse <= 0.0
            && shell.intensity <= AURA_DESPAWN_THRESHOLD
        {
            despawn.push((entity, shell.material.clone()));
        }
    }
    for (entity, material) in despawn {
        aura_materials.remove(&material);
        commands.entity(entity).despawn();
    }
}
