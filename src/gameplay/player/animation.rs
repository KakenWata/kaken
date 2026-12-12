use super::super::*;
use bevy::animation::graph::AnimationGraph;
use bevy::animation::{AnimationTargetId, RepeatAnimation};
use std::collections::HashMap;

use crate::gameplay::combat::CombatState;
use crate::gameplay::PauseMenuState;
use crate::gameplay::scene::PlayerColliderInitialized;
use crate::gameplay::constants::{
    MIN_GROUND_NORMAL_Y, PLAYER_COLLIDER_HALF_HEIGHT, PLAYER_GROUND_PROBE_DISTANCE,
    SYNC_ANIMATION_SPEED_TO_MOVEMENT,
};

use super::animation_test::PlayerAnimationTest;
use super::ground_stick::player_ground_ray_origin_with_height;
use super::super::ground_probe::PlayerGroundProbe;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayerAnimationKind {
    Idle,
    Walk,
    Sprint,
    SprintLeft,
    JogDiagonal,
    SideStep,
    Jump,
    Roll,
    Guard,
    Cast,
}

pub(crate) fn select_player_animation(
    combat_state: CombatState,
    horizontal_speed: f32,
    grounded: bool,
) -> PlayerAnimationKind {
    match combat_state {
        CombatState::Dodging => {
            return PlayerAnimationKind::Roll;
        }
        // Guard/Cast は上半身レイヤーとして別途重ねるため、
        // ここでは下半身の移動アニメーションをそのまま選ぶ。
        CombatState::Guarding
        | CombatState::CastingSkillA
        | CombatState::CastingSkillB => {}
        CombatState::Idle | CombatState::Attacking => {}
    }

    if !grounded {
        PlayerAnimationKind::Jump
    } else if horizontal_speed < LOCOMOTION_IDLE_SPEED {
        PlayerAnimationKind::Idle
    } else if horizontal_speed >= LOCOMOTION_SPRINT_SPEED {
        PlayerAnimationKind::Sprint
    } else {
        PlayerAnimationKind::Walk
    }
}

pub(crate) fn animation_node(
    kind: PlayerAnimationKind,
    animations: &PlayerAnimations,
) -> AnimationNodeIndex {
    match kind {
        PlayerAnimationKind::Idle => animations.idle_node,
        PlayerAnimationKind::Walk => animations.walk_node,
        PlayerAnimationKind::Sprint => animations.sprint_node,
        PlayerAnimationKind::SprintLeft => animations.sprint_left_node,
        PlayerAnimationKind::JogDiagonal => animations.jog_diagonal_node,
        PlayerAnimationKind::SideStep => animations.side_step_node,
        PlayerAnimationKind::Jump => animations.jump_node,
        PlayerAnimationKind::Roll => animations.roll_node,
        PlayerAnimationKind::Guard => animations.guard_node,
        PlayerAnimationKind::Cast => animations.cast_node,
    }
}

fn animation_repeats(kind: PlayerAnimationKind) -> bool {
    matches!(
        kind,
        PlayerAnimationKind::Idle
            | PlayerAnimationKind::Walk
            | PlayerAnimationKind::Sprint
            | PlayerAnimationKind::SprintLeft
            | PlayerAnimationKind::JogDiagonal
            | PlayerAnimationKind::SideStep
    )
}

fn animation_speed(
    kind: PlayerAnimationKind,
    combat_state: CombatState,
    horizontal_speed: f32,
) -> f32 {
    const CAST_CLIP_DURATION: f32 = 4.77;

    // ロコモーション系は実移動速度に比例させて再生し、
    // クリップの歩調と実際の移動速度のズレ（足の滑り）を抑える。
    let clip_reference = match kind {
        PlayerAnimationKind::Walk => Some(WALK_CLIP_REFERENCE_SPEED),
        PlayerAnimationKind::Sprint => Some(SPRINT_CLIP_REFERENCE_SPEED),
        PlayerAnimationKind::SprintLeft => Some(SPRINT_LEFT_CLIP_REFERENCE_SPEED),
        PlayerAnimationKind::JogDiagonal => Some(JOG_DIAGONAL_CLIP_REFERENCE_SPEED),
        PlayerAnimationKind::SideStep => Some(SIDE_STEP_CLIP_REFERENCE_SPEED),
        _ => None,
    };
    if let Some(reference) = clip_reference {
        if SYNC_ANIMATION_SPEED_TO_MOVEMENT {
            return (horizontal_speed / reference)
                .clamp(LOCOMOTION_CLIP_SPEED_MIN, LOCOMOTION_CLIP_SPEED_MAX);
        }
        // 逆モード：アニメは等速のまま、移動側を基準速度に合わせる
        // （movement.rs 側でクランプする）。
        return 1.0;
    }

    if kind != PlayerAnimationKind::Cast {
        return 1.0;
    }

    let action_duration = match combat_state {
        CombatState::CastingSkillA => 1.5,
        CombatState::CastingSkillB => 2.0,
        _ => return 1.0,
    };

    CAST_CLIP_DURATION / action_duration
}

// ============================================================================
// アニメーションレイヤー / ブレンドツリー
// ============================================================================
//
// Unity の AnimatorController に相当する仕組みを AnimationGraph の
// ルートブレンドノードで実現する。全クリップはルートの子なので、
// 各クリップの重みは「アクティブな全クリップの重みの合計」で正規化される。
//
// - ロコモーション層: idle/walk/sprint を速度に応じて連続ブレンドする
//   （ブレンドツリー相当）。
// - 上半身オーバーレイ層: guard/cast はマスクで上半身だけに適用され、
//   下半身はロコモーションのまま動く（AvatarMask 相当）。
// - 全身オーバーライド層: roll/jump は全身を上書きする。

/// ガード構えを上半身にどれだけ効かせるか（大きいほどガード姿勢が強い）。
const GUARD_LAYER_WEIGHT: f32 = 2.5;
/// 詠唱モーションを上半身にどれだけ効かせるか。
const CAST_LAYER_WEIGHT: f32 = 2.5;
/// 重みの平滑化速度（大きいほど速く追従）。
const WEIGHT_SMOOTH_SPEED: f32 = 12.0;
/// この重み以下のクリップは停止する。
const MIN_ACTIVE_WEIGHT: f32 = 0.01;
/// idle が抜ける速度の目安。
const LOCOMOTION_IDLE_SPEED: f32 = 0.5;
/// sprint クリップが主役になる速度の目安（locomotion_weights と同じ境界）。
const LOCOMOTION_SPRINT_SPEED: f32 = 2.5;
/// walk クリップが基準とする移動速度（m/s）。実速度との比を再生速度に使う。
/// クリップの歩幅と実移動が合わない場合はこの値を調整する
/// （小さくすると同じ速度でアニメが速くなる＝歩幅が大きく見える）。
/// 値はGLBのArmatureルートモーションを実測した歩行速度（約0.69m/s）。
/// ゲームの移動速度よりかなり遅いクリップなので、高速域では
/// sprint クリップ側に重みを寄せてある（locomotion_weights 参照）。
pub(crate) const WALK_CLIP_REFERENCE_SPEED: f32 = 0.7;
/// sprint 系クリップが基準とする移動速度。
/// 実測のダッシュ歩行速度（約4.0m/s）。
pub(crate) const SPRINT_CLIP_REFERENCE_SPEED: f32 = 4.0;
/// jog_diagonal / side_step / sprint_left の実測速度（現在の選択ロジックでは未使用）。
const JOG_DIAGONAL_CLIP_REFERENCE_SPEED: f32 = 1.9;
const SIDE_STEP_CLIP_REFERENCE_SPEED: f32 = 0.4;
const SPRINT_LEFT_CLIP_REFERENCE_SPEED: f32 = 4.7;
/// ロコモーション再生速度のクランプ範囲。極端な加減速で
/// 足が滑りすぎたり逆再生気味になったりしないよう制限する。
const LOCOMOTION_CLIP_SPEED_MIN: f32 = 0.5;
// 上限を上げるほど速い移動に対応できるが、足の動きが速くなりすぎて
// 不自然になる。sprint 実測4.0m/s × 3.5 = 14m/s が DASH_SPEED と一致。
const LOCOMOTION_CLIP_SPEED_MAX: f32 = 3.5;

/// ボーンのマスクグループ（AnimationMask のビット位置）。
/// mask_groups では「そのターゲットが属するグループ」のビットを立て、
/// ノードの mask では「マスクアウトするグループ」のビットを立てる。
pub(crate) const MASK_GROUP_UPPER: u64 = 1 << 0;
pub(crate) const MASK_GROUP_LOWER: u64 = 1 << 1;

/// ボーン名からマスクグループを判定する。
/// 下半身（脚・腰）以外はすべて上半身扱い。指・ツイストボーン等の
/// 未知の名前も上半身に入れておく（脚の曲げがガードで破綻するよりマシ）。
pub(crate) fn bone_mask_group(name: &str) -> u64 {
    const LOWER_BONES: &[&str] = &[
        "Hips",
        "UpperLeg_L",
        "UpperLeg_R",
        "LowerLeg_L",
        "LowerLeg_R",
        "Foot_L",
        "Foot_R",
        "Toe_L",
        "Toe_R",
    ];
    if LOWER_BONES.contains(&name) {
        MASK_GROUP_LOWER
    } else {
        MASK_GROUP_UPPER
    }
}

/// スポーン済みのリグから AnimationTargetId を集め、
/// AnimationGraph の mask_groups を構築する。1回だけ実行される。
pub(in crate::gameplay) fn apply_player_animation_masks(
    mut graphs: ResMut<Assets<AnimationGraph>>,
    animations: Res<PlayerAnimations>,
    targets: Query<(&Name, &AnimationTargetId)>,
    mut applied: Local<bool>,
) {
    if *applied {
        return;
    }

    let mut upper = 0usize;
    let mut lower = 0usize;
    let mut assignments: Vec<(AnimationTargetId, u64)> = Vec::new();
    for (name, target_id) in &targets {
        let group = bone_mask_group(name.as_str());
        assignments.push((*target_id, group));
        if group == MASK_GROUP_LOWER {
            lower += 1;
        } else {
            upper += 1;
        }
    }

    // リグがまだ読み込まれていなければ次フレームに再試行。
    if upper == 0 && lower == 0 {
        return;
    }
    *applied = true;

    let Some(mut graph) = graphs.get_mut(&animations.graph.0) else {
        return;
    };

    for (target_id, group) in assignments {
        graph.mask_groups.insert(target_id, group);
    }

    // guard/cast は下半身グループをマスクアウトし、上半身だけに効かせる。
    for node in [animations.guard_node, animations.cast_node] {
        if let Some(graph_node) = graph.get_mut(node) {
            graph_node.add_mask(MASK_GROUP_LOWER);
        }
    }

    info!(
        "[Animation] mask groups applied: upper={upper} lower={lower} bones"
    );
}

/// 速度からロコモーション3種（idle/walk/sprint）の目標重みを返す。
/// ブレンドツリー相当：速度が上がるにつれ idle→walk→sprint と連続的に遷移する。
fn locomotion_weights(horizontal_speed: f32) -> (f32, f32, f32) {
    let idle = 1.0 - (horizontal_speed / LOCOMOTION_IDLE_SPEED).clamp(0.0, 1.0);
    // walk の実測歩幅（約0.7m/s）はゲームの移動速度よりかなり遅い。
    // そのため walk は 0.4〜3.2 m/s の低〜中速だけを担当し、
    // 2.5 m/s 以降は sprint（実測約4.0m/s）にバトンタッチする。
    // こうしないと walk を 6m/s で再生するのに 8倍超の速度が必要になり、
    // どうクランプしても足が滑り続ける。
    let walk_rise = ((horizontal_speed - 0.4) / 1.0).clamp(0.0, 1.0);
    let walk_fall = 1.0 - ((horizontal_speed - 2.2) / 1.0).clamp(0.0, 1.0);
    let walk = walk_rise * walk_fall;
    let sprint = ((horizontal_speed - 2.5) / 2.0).clamp(0.0, 1.0);
    (idle, walk, sprint)
}

/// 全ノードの目標重みを計算する。
/// 戻り値は (ノード, 目標重み) のリスト。重み0のものは停止対象。
fn target_weights(kind: PlayerAnimationKind, animations: &PlayerAnimations) -> Vec<(AnimationNodeIndex, f32)> {
    let mut weights: Vec<(AnimationNodeIndex, f32)> = Vec::with_capacity(10);

    // テストモードでは選択クリップだけを単独で再生する（従来通り）。
    let selected = animation_node(kind, animations);
    for candidate in [
        animations.idle_node,
        animations.walk_node,
        animations.sprint_node,
        animations.sprint_left_node,
        animations.jog_diagonal_node,
        animations.side_step_node,
        animations.jump_node,
        animations.roll_node,
        animations.guard_node,
        animations.cast_node,
    ] {
        weights.push((candidate, if candidate == selected { 1.0 } else { 0.0 }));
    }
    weights
}

/// 通常モードのレイヤー重みを計算する。
fn layered_weights(
    animations: &PlayerAnimations,
    horizontal_speed: f32,
    grounded: bool,
    combat_state: CombatState,
) -> Vec<(AnimationNodeIndex, f32)> {
    let mut weights: Vec<(AnimationNodeIndex, f32)> = [
        animations.idle_node,
        animations.walk_node,
        animations.sprint_node,
        animations.sprint_left_node,
        animations.jog_diagonal_node,
        animations.side_step_node,
        animations.jump_node,
        animations.roll_node,
        animations.guard_node,
        animations.cast_node,
    ]
    .into_iter()
    .map(|node| (node, 0.0))
    .collect();

    let set = |weights: &mut Vec<(AnimationNodeIndex, f32)>, node: AnimationNodeIndex, w: f32| {
        if let Some(entry) = weights.iter_mut().find(|(n, _)| *n == node) {
            entry.1 = w;
        }
    };

    match combat_state {
        CombatState::Dodging => {
            // 回避は全身オーバーライド。
            set(&mut weights, animations.roll_node, 1.0);
        }
        _ => {
            if !grounded {
                // 空中はジャンプクリップで全身を上書き。
                set(&mut weights, animations.jump_node, 1.0);
            } else {
                // ロコモーションを速度で連続ブレンド。
                let (idle_w, walk_w, sprint_w) = locomotion_weights(horizontal_speed);
                set(&mut weights, animations.idle_node, idle_w);
                set(&mut weights, animations.walk_node, walk_w);
                set(&mut weights, animations.sprint_node, sprint_w);
            }

            // 上半身オーバーレイ：脚はロコモーションのまま。
            match combat_state {
                CombatState::Guarding => {
                    set(&mut weights, animations.guard_node, GUARD_LAYER_WEIGHT);
                }
                CombatState::CastingSkillA | CombatState::CastingSkillB => {
                    set(&mut weights, animations.cast_node, CAST_LAYER_WEIGHT);
                }
                _ => {}
            }
        }
    }

    weights
}

/// 1フレーム分の目標重みを各クリップへ適用する。
/// `smoothed` に平滑化済みの重みを保持し、アニメーションの
/// 開始・停止・再生速度もここで管理する。
fn apply_layer_weights(
    player: &mut AnimationPlayer,
    weights: &[(AnimationNodeIndex, f32)],
    smoothed: &mut HashMap<AnimationNodeIndex, f32>,
    combat_state: CombatState,
    animations: &PlayerAnimations,
    dt: f32,
    horizontal_speed: f32,
) {
    for &(node, target) in weights {
        let current = *smoothed.get(&node).unwrap_or(&0.0);
        // 指数平滑で重みを追従させ、硬い切替を防ぐ。
        let blend = (WEIGHT_SMOOTH_SPEED * dt).min(1.0);
        let w = current + (target - current) * blend;
        smoothed.insert(node, w);

        let active = player.is_playing_animation(node);
        if w <= MIN_ACTIVE_WEIGHT {
            if active {
                player.stop(node);
            }
            continue;
        }

        if !active {
            let animation = player.play(node);
            // ループ系は repeat、それ以外は1回再生。
            let kind = kind_of_node(node, animations);
            if animation_repeats(kind) {
                animation.repeat();
            } else {
                animation.set_repeat(RepeatAnimation::Never);
            }
            animation.set_speed(animation_speed(kind, combat_state, horizontal_speed));
        } else if let Some(animation) = player.animation_mut(node) {
            // 状態や速度が変わったときだけ速度を更新（cast の尺合わせ、
            // ロコモーションの実速度同期）。
            animation.set_speed(animation_speed(
                kind_of_node(node, animations),
                combat_state,
                horizontal_speed,
            ));
        }

        if let Some(animation) = player.animation_mut(node) {
            animation.set_weight(w);
        }
    }
}

/// ノードインデックスから PlayerAnimationKind を逆引きする。
fn kind_of_node(node: AnimationNodeIndex, animations: &PlayerAnimations) -> PlayerAnimationKind {
    [
        (animations.idle_node, PlayerAnimationKind::Idle),
        (animations.walk_node, PlayerAnimationKind::Walk),
        (animations.sprint_node, PlayerAnimationKind::Sprint),
        (animations.sprint_left_node, PlayerAnimationKind::SprintLeft),
        (animations.jog_diagonal_node, PlayerAnimationKind::JogDiagonal),
        (animations.side_step_node, PlayerAnimationKind::SideStep),
        (animations.jump_node, PlayerAnimationKind::Jump),
        (animations.roll_node, PlayerAnimationKind::Roll),
        (animations.guard_node, PlayerAnimationKind::Guard),
        (animations.cast_node, PlayerAnimationKind::Cast),
    ]
    .into_iter()
    .find(|(n, _)| *n == node)
    .map(|(_, kind)| kind)
    .unwrap_or(PlayerAnimationKind::Idle)
}

pub(in crate::gameplay) fn player_animation(
    mut commands: Commands,
    animations: Res<PlayerAnimations>,
    animation_test: Res<PlayerAnimationTest>,
    pause_menu: Res<PauseMenuState>,
    time: Res<Time>,
    spatial_query: SpatialQuery,
    ground_probe: Res<PlayerGroundProbe>,
    mut last_test_restart: Local<Option<u64>>,
    mut last_grounded_time: Local<HashMap<Entity, f32>>,
    mut smoothed_weights: Local<HashMap<Entity, HashMap<AnimationNodeIndex, f32>>>,
    // プレイヤーEntity → AnimationPlayer を持つ子孫Entityのキャッシュ。
    // ボーン数十個の子孫ツリーを毎フレーム舐めるのを避けるため、
    // 一度見つけたホストを使い回す。リグ未ロードの間は空のまま
    // 再スキャンが続く。
    mut anim_hosts: Local<HashMap<Entity, Vec<Entity>>>,
    mut player_query: Query<
        (
            Entity,
            &Children,
            &Transform,
            &LinearVelocity,
            &mut Character,
            Option<&PlayerColliderInitialized>,
        ),
        With<Player>,
    >,
    children_query: Query<&Children>,
    mut animation_players: Query<
        (
            Entity,
            &mut AnimationPlayer,
            Option<&AnimationGraphHandle>,
        ),
    >,
) {
    if pause_menu.open {
        return;
    }

    let restart_test_animation =
        animation_test.enabled && *last_test_restart != Some(animation_test.restart_generation);
    let dt = time.delta_secs();

    for (player_entity, children, transform, velocity, mut character, collider_info) in
        &mut player_query
    {
        let hosts = anim_hosts.entry(player_entity).or_default();
        if hosts.is_empty() {
            let mut descendants = Vec::new();
            collect_descendants(children, &children_query, &mut descendants);
            hosts.extend(
                descendants
                    .into_iter()
                    .filter(|entity| animation_players.contains(*entity)),
            );
        }

        let planar_velocity = Vec3::new(velocity.x, 0.0, velocity.z);
        let half_height = collider_info
            .map(|info| info.half_height)
            .unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);

        let ground_hit = if SHARED_GROUND_PROBE {
            ground_probe
                .hit_for(player_entity)
                .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)
        } else {
            ray_debug::cast_ray(
                &spatial_query,
                player_ground_ray_origin_with_height(transform.translation, half_height),
                Dir3::NEG_Y,
                PLAYER_GROUND_PROBE_DISTANCE,
                true,
                &SpatialQueryFilter::from_excluded_entities([player_entity]),
            )
            .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)
        };

        let now = time.elapsed_secs();

        if ground_hit {
            last_grounded_time.insert(player_entity, now);
        }

        let grounded = ground_hit
            || last_grounded_time
                .get(&player_entity)
                .is_some_and(|last| now - *last <= 0.14);

        for &entity in hosts.iter() {
            let Ok((animation_entity, mut player, graph)) =
                animation_players.get_mut(entity)
            else {
                continue;
            };

            if graph.is_none_or(|graph| graph.0 != animations.graph.0) {
                player.stop_all();

                commands
                    .entity(animation_entity)
                    .insert(animations.graph.clone());

                continue;
            }

            // 回避アニメーションが終わったら状態を戻す。
            if character.combat_state == CombatState::Dodging
                && player
                    .animation(animations.roll_node)
                    .is_some_and(|animation| animation.is_finished())
            {
                character.combat_state = CombatState::Idle;
                character.dodge_direction = None;
            }

            let horizontal_speed = planar_velocity.length();

            let kind = if animation_test.enabled {
                animation_test.selected
            } else {
                select_player_animation(character.combat_state, horizontal_speed, grounded)
            };

            let weights = if animation_test.enabled {
                target_weights(kind, &animations)
            } else {
                layered_weights(
                    &animations,
                    horizontal_speed,
                    grounded,
                    character.combat_state,
                )
            };

            if restart_test_animation {
                // テスト用：選択ノードを即時リプレイ。
                let node = animation_node(kind, &animations);
                if player.is_playing_animation(node) {
                    player.play(node).replay();
                }
            }

            let entity_weights = smoothed_weights.entry(entity).or_default();
            apply_layer_weights(
                &mut player,
                &weights,
                entity_weights,
                character.combat_state,
                &animations,
                dt,
                horizontal_speed,
            );
        }
    }

    if animation_test.enabled {
        *last_test_restart = Some(animation_test.restart_generation);
    }
}

pub(crate) fn collect_descendants(
    children: &Children,
    children_query: &Query<&Children>,
    result: &mut Vec<Entity>,
) {
    for child in children.iter() {
        result.push(child);

        if let Ok(grandchildren) = children_query.get(child) {
            collect_descendants(grandchildren, children_query, result);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gameplay::constants::{DASH_SPEED, MOVE_SPEED};

    #[test]
    fn movement_chooses_idle_walk_or_sprint_regardless_of_direction() {
        assert_eq!(
            select_player_animation(CombatState::Idle, 0.0, true,),
            PlayerAnimationKind::Idle
        );

        assert_eq!(
            select_player_animation(CombatState::Idle, 1.5, true,),
            PlayerAnimationKind::Walk
        );

        assert_eq!(
            select_player_animation(CombatState::Idle, DASH_SPEED, true,),
            PlayerAnimationKind::Sprint
        );
    }

    #[test]
    fn combat_and_airborne_states_override_locomotion_animation() {
        assert_eq!(
            select_player_animation(CombatState::Dodging, 0.0, true,),
            PlayerAnimationKind::Roll
        );

        // Guard/Cast は上半身レイヤーなので下半身はロコモーションを選ぶ。
        assert_eq!(
            select_player_animation(CombatState::Guarding, 0.0, true,),
            PlayerAnimationKind::Idle
        );
        assert_eq!(
            select_player_animation(CombatState::CastingSkillA, 1.5, true,),
            PlayerAnimationKind::Walk
        );

        assert_eq!(
            select_player_animation(CombatState::Idle, 0.0, false,),
            PlayerAnimationKind::Jump
        );
    }

    #[test]
    fn looping_animations_repeat_and_skill_cast_speed_matches_action_duration() {
        assert!(animation_repeats(PlayerAnimationKind::Idle));
        assert!(animation_repeats(PlayerAnimationKind::Walk));
        assert!(animation_repeats(PlayerAnimationKind::Sprint));
        assert!(animation_repeats(PlayerAnimationKind::JogDiagonal));
        assert!(animation_repeats(PlayerAnimationKind::SideStep));

        assert!(!animation_repeats(PlayerAnimationKind::Jump));
        assert!(!animation_repeats(PlayerAnimationKind::Roll));
        assert!(!animation_repeats(PlayerAnimationKind::Cast));

        assert!(
            (animation_speed(PlayerAnimationKind::Cast, CombatState::CastingSkillA, MOVE_SPEED,) * 1.5
                - 4.77)
                .abs()
                < f32::EPSILON
        );

        assert!(
            (animation_speed(PlayerAnimationKind::Cast, CombatState::CastingSkillB, MOVE_SPEED,) * 2.0
                - 4.77)
                .abs()
                < f32::EPSILON
        );
    }

    #[test]
    fn locomotion_clip_speed_scales_with_actual_movement_speed() {
        // 基準速度ちょうどなら等速。
        assert!(
            (animation_speed(
                PlayerAnimationKind::Walk,
                CombatState::Idle,
                WALK_CLIP_REFERENCE_SPEED
            ) - 1.0)
                .abs()
                < f32::EPSILON
        );
        // 半分の速度なら半分の再生速度。
        assert!(
            (animation_speed(
                PlayerAnimationKind::Walk,
                CombatState::Idle,
                WALK_CLIP_REFERENCE_SPEED * 0.5
            ) - 0.5)
                .abs()
                < f32::EPSILON
        );
        // 極端な速度でもクランプされる。
        assert_eq!(
            animation_speed(PlayerAnimationKind::Walk, CombatState::Idle, 0.0),
            LOCOMOTION_CLIP_SPEED_MIN
        );
        assert_eq!(
            animation_speed(PlayerAnimationKind::Walk, CombatState::Idle, 100.0),
            LOCOMOTION_CLIP_SPEED_MAX
        );
        // sprint は基準速度が異なる。
        assert!(
            (animation_speed(
                PlayerAnimationKind::Sprint,
                CombatState::Idle,
                SPRINT_CLIP_REFERENCE_SPEED
            ) - 1.0)
                .abs()
                < f32::EPSILON
        );
        // ジャンプ等は速度に依らず等速。
        assert_eq!(
            animation_speed(PlayerAnimationKind::Jump, CombatState::Idle, MOVE_SPEED * 2.0),
            1.0
        );
    }

    #[test]
    fn locomotion_weights_blend_continuously_with_speed() {
        let (idle, walk, sprint) = locomotion_weights(0.0);
        assert_eq!(idle, 1.0);
        assert_eq!(walk, 0.0);
        assert_eq!(sprint, 0.0);

        // 歩行速度帯（〜2m/s）では walk が主、sprint はまだ 0。
        let (_, walk, sprint) = locomotion_weights(1.5);
        assert!(walk > 0.9);
        assert_eq!(sprint, 0.0);

        // MOVE_SPEED では sprint が主になる（walk の実測歩幅が遅いため
        // 高速域は sprint にバトンタッチする）。
        let (_, walk, sprint) = locomotion_weights(MOVE_SPEED);
        assert!(sprint > 0.9);
        assert_eq!(walk, 0.0);

        // ダッシュ速度では sprint が主になる。
        let (_, walk, sprint) = locomotion_weights(DASH_SPEED);
        assert_eq!(sprint, 1.0);
        assert_eq!(walk, 0.0);
    }
}
