use crate::AppState;
use avian3d::prelude::*;
use bevy::app::AnimationSystems;
use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;

use crate::gameplay::player::ground_stick::is_player_walkable_surface;
use super::ground_probe::PlayerGroundProbe;
use super::ray_debug;
use super::{
    MIN_GROUND_NORMAL_Y, PLAYER_GROUND_PROBE_DISTANCE, PLAYER_GROUND_PROBE_START, Player,
    SHARED_GROUND_PROBE,
};

const FOOT_RAY_START: f32 = 0.25;
const FOOT_RAY_DISTANCE: f32 = 2.5;
const FOOT_CONTACT_TARGET_DEPTH: f32 = 0.01;
const FLOATING_FEET_TOLERANCE: f32 = 0.05;
const VISUAL_ROOT_CORRECTION_DEADZONE: f32 = 0.005;
/// 視覚ルートの足接地補正の追従速度（1/秒）。
const FOOT_GROUNDING_DAMP_SPEED: f32 = 10.0;
/// 足レイから求めた補正量の上限。これを超えるズレはアニメーションや
/// マップ側の問題とみなし、視覚ルートでは追わない。
const FOOT_GROUNDING_MAX_CORRECTION: f32 = 0.25;
const PLAYER_VISUAL_CENTER_OFFSET_Y: f32 = 0.484;

// ============================================================================
// 足 IK（Two-Bone IK + Foot Planting）
// ============================================================================
//
// トレッドミル走行アニメはインプレースのため、再生速度の同期だけでは
// 加減速・旋回・段差で足が滑る。ここではアニメーション評価後に
// 股関節(UpperLeg)→膝(LowerLeg)→足首(Foot)の2ボーンIKを解き、
// スタンス中の足首ワールド位置を固定（プランティング）して滑りを消す。

/// 足 IK 全体の ON/OFF。`false` にすると従来通りアニメーションのみ。
pub const PLAYER_FOOT_IK: bool = true;

/// 足裏レイの開始高さ（足首の少し上）。段差の立ち上がりも拾えるよう
/// 遊脚の頂点より高めに取る。
const FOOT_IK_RAY_START: f32 = 0.5;
/// 足裏レイの最大距離。
const FOOT_IK_RAY_DISTANCE: f32 = 2.0;
/// 接地判定：アニメーション上の足首が地面からこの高さ以内なら接地開始。
const FOOT_IK_PLANT_ENTER_HEIGHT: f32 = 0.10;
/// 接地解除：この高さを超えて持ち上がったら遊脚へ戻す（ヒステリシス）。
const FOOT_IK_PLANT_EXIT_HEIGHT: f32 = 0.17;
/// プランティング中の足首とアニメーション足首の水平距離がこれを超えたら
/// 遊脚とみなして解除する（脚の伸びすぎ・不自然な引きずり防止）。
const FOOT_IK_MAX_PLANT_DRIFT: f32 = 0.55;
/// 地面から足首関節までの既定高さ。接地開始時に実測値で上書きする。
const FOOT_IK_DEFAULT_ANKLE_HEIGHT: f32 = 0.09;
/// 実測した足首高さのクランプ範囲。
const FOOT_IK_MIN_ANKLE_HEIGHT: f32 = 0.03;
const FOOT_IK_MAX_ANKLE_HEIGHT: f32 = 0.20;
/// つま先関節から足裏までの高さ。リグの形状から足首高さを
/// 算出する際に足すオフセット（実測で約0.02〜0.03）。
const FOOT_IK_TOE_SOLE_GAP: f32 = 0.025;
/// 遊脚中にIKを掛ける足首高さの上限。これより高い足先は空中なので
/// 補正しない（ジャンプの頂点などで足が不自然に下がるのを防ぐ）。
const FOOT_IK_SWING_HEIGHT: f32 = 0.35;
/// 遊脚中のIK重み（接地中は1.0）。
const FOOT_IK_SWING_WEIGHT: f32 = 0.5;
/// IK重みの追従速度（1/秒）。大きいほど切替が速い。
const FOOT_IK_WEIGHT_SPEED: f32 = 14.0;
/// プランティング中の足首Y座標の追従速度（1/秒）。
/// 地形の段差に足を滑らかに合わせる。
const FOOT_IK_PLANTED_Y_DAMP: f32 = 10.0;
/// IKターゲットがアニメーションの足首からこれ以上離れている場合は
/// 足首方向へ引き戻す（補正量の制限）。ステップアップ最大高(0.6m)の
/// 段差乗り越えを妨げないよう段差高さまで許容する。
const FOOT_IK_MAX_TARGET_OFFSET: f32 = 0.65;
/// ドリフト解除後に再プラントを待つ最大時間（秒）。
/// これを超えても足が持ち上がらない場合は再プラント判定を再開する。
/// 待ち続けるとIKウェイトが0へ減衰したまま戻らず、
/// アニメーション本来の浮きが残り続ける（足が浮いたままになる）。
const FOOT_IK_LIFTWAIT_TIMEOUT: f32 = 0.5;
/// 接地判定が外れてから足IKを維持する猶予時間（秒）。
/// 段差の降り際は1段ごとに短時間だけ非接地になり、
/// この間IKが完全に外れると足が浮いて見える。
const FOOT_IK_AIRBORNE_GRACE: f32 = 0.25;
/// 脚が完全に伸び切るのを防ぐマージン。
const FOOT_IK_REACH_MARGIN: f32 = 0.01;
/// 足首の接地面合わせの強さ（0.0=補正なし, 1.0=完全に寝かせる）。
/// アニメーション本来の足首角度を残すため全開にはしない。
const FOOT_IK_ALIGN_STRENGTH: f32 = 0.6;
/// この角度（ラジアン）を超える足首補正は適用しない。
/// 斜面や遊脚→接地の遷移で足が不自然にねじれるのを防ぐ。
const FOOT_IK_MAX_ALIGN_ANGLE: f32 = 0.5;
const PLAYER_ARMATURE_BIND_ROTATION: Quat =
    Quat::from_xyzw(0.16216345, -0.11740413, -0.019830104, 0.979554);
const PLAYER_ARMATURE_BIND_TRANSLATION: Vec3 = Vec3::new(0.0016083, -0.02752477, -0.24230832);

pub fn upright_player_visual_transform() -> Transform {
    let facing = Quat::from_rotation_y(std::f32::consts::PI);
    let armature_up = PLAYER_ARMATURE_BIND_ROTATION * Vec3::Y;
    let alignment = Quat::from_rotation_arc(armature_up, Vec3::Y);
    let rotation = facing * alignment;
    let translation =
        facing * (PLAYER_ARMATURE_BIND_TRANSLATION - alignment * PLAYER_ARMATURE_BIND_TRANSLATION);
    let translation = translation - Vec3::Y * PLAYER_VISUAL_CENTER_OFFSET_Y;
    Transform {
        translation,
        rotation,
        ..default()
    }
}

#[derive(Component, Default)]
pub struct IkState {
    pub grounded: bool,
    pub ground_normal: Option<Vec3>,
    pub ground_distance: Option<f32>,
    /// 接地を外れてからの経過秒。段差の降り際は1段ごとに
    /// 短時間だけ非接地になるため、猶予期間内は足IKを維持する。
    /// ジャンプの頂点など長い空中では 0 へリセットされIKが外れる。
    pub airborne_secs: f32,
}

#[derive(Component)]
pub struct FootBone {
    pub player: Entity,
    pub toe: Entity,
    /// IK ソルブ用の太もも・すねボーン。リグの親子チェーン
    /// （UpperLeg → LowerLeg → Foot → Toe）を名前で検証できた
    /// 場合のみ Some。検証できない足は IK 対象外になる。
    pub upper_leg: Option<Entity>,
    pub lower_leg: Option<Entity>,
}

/// 足 IK の接地フェーズ（デバッグ表示用）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FootIkPhase {
    /// 遊脚中：アニメーションの足位置に追従し、IK は高さ矯正のみ。
    Swing,
    /// 接地中：足首のワールド位置を固定して滑りを防ぐ。
    Planted,
}

/// 足ごとの IK 状態。Foot_L/Foot_R ボーンに付与する。
#[derive(Component)]
pub struct FootIkState {
    /// スタンス中に固定した足首のワールド座標（XZは固定、Yは接地面へ追従）。
    planted: Option<Vec3>,
    /// 接地面から足首関節までの高さ。接地開始時に実測して保持する。
    ankle_height: f32,
    /// IK の適用量（0.0..=1.0）。フレームごとに指数平滑で追従し、
    /// 接地/遊脚の切替や機能OFF時のポーズ飛びを防ぐ。
    weight: f32,
    /// デバッグ表示用：現在のフェーズ。
    pub debug_phase: FootIkPhase,
    /// デバッグ表示用：IKターゲットと補正前の足首位置の差分量。
    pub debug_delta: f32,
    /// ドリフト超過で解除した後、足が実際に持ち上がるまで
    /// 再プラントを待つフラグ。これがないと解除と同時に
    /// アニメーション位置へ即再プラントを繰り返し、
    /// 足が周期的にワープする（足の動きが異常に速く見える原因）。
    awaiting_liftoff: bool,
    /// `awaiting_liftoff` が立ってからの経過秒。
    /// 低い歩行アニメでは遊脚のクリアランスが `PLANT_EXIT_HEIGHT` を
    /// 超えないことがあり、タイムアウトがないと永久にIKが外れて
    /// 足が浮いたままになる。
    awaiting_liftoff_timer: f32,
    /// `update_foot_ik` が計算した適用待ちポーズ。
    /// `apply_foot_ik` が各フレーム消費してボーンのローカル回転へ書き込む。
    pending: Option<PendingFootIk>,
}

/// `update_foot_ik` → `apply_foot_ik` 間で受け渡すIK結果。
struct PendingFootIk {
    upper_local: Quat,
    lower_local: Quat,
    foot_local: Option<Quat>,
    weight: f32,
}

impl Default for FootIkState {
    fn default() -> Self {
        Self {
            planted: None,
            ankle_height: FOOT_IK_DEFAULT_ANKLE_HEIGHT,
            weight: 0.0,
            debug_phase: FootIkPhase::Swing,
            debug_delta: 0.0,
            awaiting_liftoff: false,
            awaiting_liftoff_timer: 0.0,
            pending: None,
        }
    }
}

#[derive(Component)]
pub struct PlayerVisualRoot;

/// 足ボーン識別が完了したプレイヤー。リスポーン時は新エンティティに
/// なるため再度識別される。
#[derive(Component)]
struct FootBonesIdentified;

#[derive(Component)]
struct PlayerArmatureRoot;

/// アーマチュアが属するプレイヤー。攻撃アニメーション中はクリップ側の
/// 構え・踏み込みの高さ変化を優先するため、Y 固定を外す判定に使う。
#[derive(Component)]
struct ArmaturePlayer(Entity);

fn identify_foot_bones(
    mut commands: Commands,
    player_query: Query<(Entity, &Children), (With<Player>, Without<FootBonesIdentified>)>,
    children_query: Query<&Children>,
    child_of_query: Query<&ChildOf>,
    name_query: Query<&Name, Without<FootBone>>,
    armature_roots: Query<(), With<PlayerArmatureRoot>>,
) {
    for (player_entity, children) in &player_query {
        let mut found_feet = false;
        for &child in children {
            found_feet |= mark_foot_bones_recursive(
                child,
                player_entity,
                &mut commands,
                &children_query,
                &child_of_query,
                &name_query,
                &armature_roots,
            );
        }
        // GLTFの子階層が非同期で揃うまで足が見つからないことがある。
        // 見つかった時点でのみ完了マーカーを付け、以降の走査を省く。
        if found_feet {
            commands.entity(player_entity).insert(FootBonesIdentified);
        }
    }
}

fn mark_foot_bones_recursive(
    entity: Entity,
    player: Entity,
    commands: &mut Commands,
    children_query: &Query<&Children>,
    child_of_query: &Query<&ChildOf>,
    name_query: &Query<&Name, Without<FootBone>>,
    armature_roots: &Query<(), With<PlayerArmatureRoot>>,
) -> bool {
    let mut found = false;
    if let Ok(name) = name_query.get(entity) {
        if name.as_str() == "Armature" && armature_roots.get(entity).is_err() {
            commands
                .entity(entity)
                .insert((PlayerArmatureRoot, ArmaturePlayer(player)));
        }

        let toe_name = match name.as_str() {
            "Foot_L" => Some("Toe_L"),
            "Foot_R" => Some("Toe_R"),
            _ => None,
        };

        if let Some(toe_name) = toe_name {
            if let Ok(children) = children_query.get(entity) {
                if let Some(toe) = children.iter().find(|child| {
                    name_query
                        .get(*child)
                        .is_ok_and(|child_name| child_name.as_str() == toe_name)
                }) {
                    let (upper_leg, lower_leg) =
                        resolve_leg_bones(entity, name.as_str(), child_of_query, name_query);
                    commands.entity(entity).insert((
                        FootBone {
                            player,
                            toe,
                            upper_leg,
                            lower_leg,
                        },
                        FootIkState::default(),
                    ));
                    found = true;
                }
            }
        }
    }

    if let Ok(children) = children_query.get(entity) {
        for &child in children {
            found |= mark_foot_bones_recursive(
                child,
                player,
                commands,
                children_query,
                child_of_query,
                name_query,
                armature_roots,
            );
        }
    }
    found
}

/// Foot_L/R から親をたどり、UpperLeg/LowerLeg を名前で検証して返す。
/// 親子チェーンが想定（UpperLeg → LowerLeg → Foot）と一致しない
/// 場合は IK を諦めて (None, None) を返す。
fn resolve_leg_bones(
    foot: Entity,
    foot_name: &str,
    child_of_query: &Query<&ChildOf>,
    name_query: &Query<&Name, Without<FootBone>>,
) -> (Option<Entity>, Option<Entity>) {
    let side = match foot_name {
        "Foot_L" => "L",
        "Foot_R" => "R",
        _ => return (None, None),
    };
    let expected_lower = if side == "L" {
        "LowerLeg_L"
    } else {
        "LowerLeg_R"
    };
    let expected_upper = if side == "L" {
        "UpperLeg_L"
    } else {
        "UpperLeg_R"
    };
    let Ok(lower) = child_of_query.get(foot).map(|child_of| child_of.parent()) else {
        return (None, None);
    };
    if !name_query
        .get(lower)
        .is_ok_and(|name| name.as_str() == expected_lower)
    {
        return (None, None);
    }
    let Ok(upper) = child_of_query.get(lower).map(|child_of| child_of.parent()) else {
        return (None, None);
    };
    if !name_query
        .get(upper)
        .is_ok_and(|name| name.as_str() == expected_upper)
    {
        return (None, None);
    }
    (Some(upper), Some(lower))
}

fn stabilize_armature_height(transform: &mut Transform) {
    let target_y = PLAYER_ARMATURE_BIND_TRANSLATION.y;
    // 毎フレーム同じ値を書き込むと Transform の change detection が立ち、
    // アーマチュア配下（ボーン数十個）の GlobalTransform 伝播が毎フレーム
    // 走ってしまう。値が既に正しければ書き込まない。
    if transform.translation.y != target_y {
        transform.translation.y = target_y;
    }
}

fn stabilize_player_armature_vertical_motion(
    mut armatures: Query<(&mut Transform, &ArmaturePlayer), With<PlayerArmatureRoot>>,
    characters: Query<&crate::gameplay::character::Character>,
) {
    for (mut transform, owner) in &mut armatures {
        // 変換済みクリップの Armature トラックにはルートモーション相当の
        // 並進が焼き込まれている（attack_jump は前方へ 2m 超、
        // jog_diagonal も約 1m ドリフト）。アーマチュアの XZ をバインド位置に
        // 固定し、メッシュがコライダーからズレて浮いて見えるのを防ぐ。
        // 実際の移動はエンティティ側の速度・リュージが担当する。
        let bind = PLAYER_ARMATURE_BIND_TRANSLATION;
        if transform.translation.x != bind.x {
            transform.translation.x = bind.x;
        }
        if transform.translation.z != bind.z {
            transform.translation.z = bind.z;
        }
        // スケールは全クリップで 1.0 のため常に固定する。
        if transform.scale != Vec3::ONE {
            transform.scale = Vec3::ONE;
        }
        // Y は通常バインド高に固定するが、攻撃アニメーション中はクリップが
        // 構え・踏み込みの高さを制御するため追従させる。固定したままだと
        // クリップが意図した低い構えに対してメッシュが浮いて見える。
        // rotation も同じ条件で解放する。normalized 済みクリップでは
        // Armature rotation の入口姿勢は全てバインドに揃っており、
        // 攻撃中の回転成分はスピン・回り込み等の意図したモーション。
        // 非攻撃時に固定することで、トラックを持たないクリップ
        // （idle/walk 等）への遷移時に前クリップの姿勢が残留するのを防ぐ。
        let attacking = characters.get(owner.0).is_ok_and(|character| {
            character.combat_state == crate::gameplay::combat::CombatState::Attacking
        });
        if !attacking {
            stabilize_armature_height(&mut transform);
            if transform.rotation != PLAYER_ARMATURE_BIND_ROTATION {
                transform.rotation = PLAYER_ARMATURE_BIND_ROTATION;
            }
        }
    }
}

pub fn update_ik_grounding(
    time: Res<Time>,
    mut query: Query<
        (
            Entity,
            &Transform,
            &mut IkState,
            Option<&super::scene::PlayerColliderInitialized>,
        ),
        With<Player>,
    >,
    spatial_query: SpatialQuery,
    ground_probe: Res<PlayerGroundProbe>,
) {
    let dt = time.delta_secs();
    for (entity, transform, mut ik_state, collider_info) in &mut query {
        let half_height = collider_info
            .map(|info| info.half_height)
            .unwrap_or(super::PLAYER_COLLIDER_HALF_HEIGHT);
        let ray_origin =
            transform.translation - Vec3::Y * (half_height - PLAYER_GROUND_PROBE_START);
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        let ground = if SHARED_GROUND_PROBE {
            ground_probe.hit_for(entity)
        } else {
            ray_debug::cast_ray(
                &spatial_query,
                ray_origin,
                Dir3::NEG_Y,
                PLAYER_GROUND_PROBE_DISTANCE,
                true,
                &filter,
            )
        };

        if let Some(hit) = ground.filter(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y) {
            let gap = hit.distance - PLAYER_GROUND_PROBE_START;
            ik_state.grounded = gap <= PLAYER_GROUND_PROBE_DISTANCE - PLAYER_GROUND_PROBE_START;
            ik_state.ground_normal = Some(hit.normal);
            ik_state.ground_distance = Some(gap.max(0.0));
        } else {
            ik_state.grounded = false;
            ik_state.ground_normal = None;
            ik_state.ground_distance = None;
        }
        ik_state.airborne_secs = if ik_state.grounded {
            0.0
        } else {
            ik_state.airborne_secs + dt
        };
    }
}

pub fn update_foot_grounding(
    pause_menu: Res<super::PauseMenuState>,
    time: Res<Time>,
    settings: Res<crate::menu::settings::GameSettings>,
    player_query: Query<
        (
            Entity,
            &Transform,
            &IkState,
            Option<&super::scene::PlayerColliderInitialized>,
        ),
        (With<Player>, Without<PlayerVisualRoot>),
    >,
    name_query: Query<&Name>,
    mut foot_queries: ParamSet<(
        Query<(Entity, &FootBone, &ChildOf, &FootIkState)>,
        Query<(Entity, &mut Transform), With<PlayerVisualRoot>>,
        TransformHelper,
    )>,
    spatial_query: SpatialQuery,
    mut debug_timer: Local<Option<Timer>>,
) {
    if pause_menu.open {
        return;
    }

    if player_query.is_empty() {
        return;
    }

    // このシステムの出力は IK Debug ログのみ。OFF の間は
    // 足ごとのレイキャストとトランスフォーム計算を丸ごと省く。
    if !settings.show_ik_debug {
        return;
    }

    let foot_bones: Vec<(Entity, Entity, Entity, FootIkPhase, f32)> = foot_queries
        .p0()
        .iter()
        .filter_map(|(foot_entity, foot, _, ik_state)| {
            player_query
                .get(foot.player)
                .is_ok()
                .then_some((
                    foot_entity,
                    foot.player,
                    foot.toe,
                    ik_state.debug_phase,
                    ik_state.debug_delta,
                ))
        })
        .collect();

    let mut foot_debug = Vec::new();

    for (foot_entity, player_entity, toe_entity, ik_phase, ik_delta) in foot_bones {
        let (foot_world, toe_world) = {
            let transform_helper = foot_queries.p2();
            let Ok(foot_world) = transform_helper.compute_global_transform(foot_entity) else {
                continue;
            };
            let Ok(toe_world) = transform_helper.compute_global_transform(toe_entity) else {
                continue;
            };
            (foot_world, toe_world)
        };

        let toe_position = toe_world.translation();
        let ray_origin = toe_position + Vec3::Y * FOOT_RAY_START;
        let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
        let hit = ray_debug::cast_ray(
            &spatial_query,
            ray_origin,
            Dir3::NEG_Y,
            FOOT_RAY_DISTANCE,
            true,
            &filter,
        )
        .filter(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y);
        let hit_details = hit.map(|hit| {
            (
                ray_origin.y - hit.distance,
                name_query
                    .get(hit.entity)
                    .map_or_else(|_| format!("{:?}", hit.entity), |name| name.to_string()),
            )
        });
        let ground_y = hit_details.as_ref().map(|(ground_y, _)| *ground_y);
        let correction = ground_y.map(|ground_y| ground_y - toe_position.y);

        foot_debug.push((
            player_entity,
            foot_entity,
            foot_world.translation(),
            toe_position,
            ground_y,
            correction,
            hit_details.map(|(_, collider)| collider),
            ik_phase,
            ik_delta,
        ));
    }

    let timer = debug_timer.get_or_insert_with(|| Timer::from_seconds(1.0, TimerMode::Repeating));
    timer.tick(time.delta());
    if timer.just_finished() && settings.show_ik_debug {
        for (player_entity, player_transform, ik_state, _) in &player_query {
            let feet = foot_debug
                .iter()
                .filter(|(entity, ..)| *entity == player_entity)
                .map(
                    |(_, foot, ankle, toe, ground, gap, collider, ik_phase, ik_delta)| {
                        format!(
                            "foot={foot:?} ankle=({:.2},{:.2},{:.2}) toe=({:.2},{:.2},{:.2}) collider={} ground_y={} ground_toe_gap={} ik={ik_phase:?} ik_delta={ik_delta:.3}",
                        ankle.x,
                        ankle.y,
                        ankle.z,
                        toe.x,
                        toe.y,
                        toe.z,
                        collider.as_deref().unwrap_or("MISS"),
                        ground.map_or_else(|| "MISS".to_string(), |y| format!("{y:.3}")),
                        gap.map_or_else(|| "MISS".to_string(), |gap| format!("{gap:.3}")),
                    )
                })
                .collect::<Vec<_>>()
                .join(" | ");
            let root_up = player_transform.rotation * Vec3::Y;
            let root_tilt = root_up.angle_between(Vec3::Y).to_degrees();
            let model_up = player_transform.rotation
                * upright_player_visual_transform().rotation
                * PLAYER_ARMATURE_BIND_ROTATION
                * Vec3::Y;
            let model_tilt = model_up.angle_between(Vec3::Y).to_degrees();
            info!(
                "[IK debug] player={player_entity:?} root=({:.2},{:.2},{:.2}) root_tilt={root_tilt:.2}deg model_tilt={model_tilt:.2}deg grounded={} ground_gap={} toe_target_gap={:.3} feet: {}",
                player_transform.translation.x,
                player_transform.translation.y,
                player_transform.translation.z,
                ik_state.grounded,
                ik_state
                    .ground_distance
                    .map_or_else(|| "MISS".to_string(), |gap| format!("{gap:.3}")),
                FOOT_CONTACT_TARGET_DEPTH,
                feet
            );
        }
    }

    // IK Ground Debug のプローブ/足の gizmo 描画は削除した。
    // コライダーワイヤーフレームと紛らわしい緑の線が
    // プレイヤーに追従して表示されるため。

    // 足のレイは診断専用。視覚ルート全体を平行移動してはいけない：
    // ごく小さなフレームごとの補正を積み重ねると、レイがアニメーションした
    // つま先位置を追従するため、モデルのドリフトと目に見える上下動が発生する。
    // そのため実際の補正は `apply_shared_foot_grounding` が両足一致の
    // 共有成分だけを平滑化して適用し、歩行中の交互接地では発動しない。
}

/// 両足が同じ量だけ床から浮いている時だけ、視覚ルートを平行移動して
/// つま先を床へ合わせる。`PLAYER_VISUAL_FOOT_GROUNDING` でON/OFF可能。
///
/// * `IkState.grounded` で接地中のみ、攻撃中はクリップの構え高さを
///   優先するため補正しない（オフセットは0へ減衰する）。
/// * 補正量は指数減衰で追従し、ドリフトを防ぐ。
pub fn apply_shared_foot_grounding(
    pause_menu: Res<super::PauseMenuState>,
    time: Res<Time>,
    player_query: Query<
        (
            Entity,
            &IkState,
            Option<&crate::gameplay::character::Character>,
        ),
        With<Player>,
    >,
    foot_query: Query<&FootBone>,
    mut visual_query: ParamSet<(
        Query<(&ChildOf, &mut Transform, &mut FootContactOffset), With<PlayerVisualRoot>>,
        TransformHelper,
    )>,
    spatial_query: SpatialQuery,
) {
    if pause_menu.open || !super::PLAYER_VISUAL_FOOT_GROUNDING {
        return;
    }

    // プレイヤー → 補正目標量。ParamSet の借用競合を避けるため、
    // レイキャスト計算を先に済ませてから視覚ルートへ適用する2パス構成。
    let transform_helper = visual_query.p1();
    let mut targets: Vec<(Entity, f32)> = Vec::new();
    for (entity, ik_state, character) in &player_query {
        let attacking = character.is_some_and(|character| {
            character.combat_state == crate::gameplay::combat::CombatState::Attacking
        });
        let mut target = 0.0;
        if ik_state.grounded && !attacking {
            let corrections: Vec<f32> = foot_query
                .iter()
                .filter(|foot| foot.player == entity)
                .filter_map(|foot| {
                    let toe_world = transform_helper.compute_global_transform(foot.toe).ok()?;
                    let toe_position = toe_world.translation();
                    let ray_origin = toe_position + Vec3::Y * FOOT_RAY_START;
                    let filter = SpatialQueryFilter::from_excluded_entities([entity]);
                    let hit = ray_debug::cast_ray(
                        &spatial_query,
                        ray_origin,
                        Dir3::NEG_Y,
                        FOOT_RAY_DISTANCE,
                        true,
                        &filter,
                    )
                    .filter(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)?;
                    Some(ray_origin.y - hit.distance - toe_position.y)
                })
                .collect();
            if let Some(correction) = shared_floating_offset(&corrections) {
                target = correction.clamp(
                    -FOOT_GROUNDING_MAX_CORRECTION,
                    FOOT_GROUNDING_MAX_CORRECTION,
                );
            }
        }
        targets.push((entity, target));
    }
    if targets.is_empty() {
        return;
    }

    let delta_secs = time.delta_secs();
    let damp = 1.0 - (-FOOT_GROUNDING_DAMP_SPEED * delta_secs).exp();

    for (child_of, mut transform, mut offset) in &mut visual_query.p0() {
        let player = child_of.parent();
        let Some(&(_, target)) = targets.iter().find(|(entity, _)| *entity == player) else {
            continue;
        };

        let new_offset = offset.0 + (target - offset.0) * damp;
        let applied = new_offset - offset.0;
        if applied != 0.0 {
            transform.translation.y += applied;
            offset.0 = new_offset;
        }
    }
}

/// 足レイの共有補正を視覚ルートへ適用した量。アニメーションの骨格変形で
/// 足が床から浮いて見えるのを、両足が同じ量だけ浮いている時だけ補正する。
/// 歩行中は左右の足が交互に接地するため共有成分がほぼ0になり、
/// ガード/構え等の静止ポーズでのみ効く。
#[derive(Component, Default)]
pub struct FootContactOffset(pub f32);

fn shared_floating_offset(corrections: &[f32]) -> Option<f32> {
    if corrections.len() != 2 || corrections.iter().any(|offset| !offset.is_finite()) {
        return None;
    }

    let difference = (corrections[0] - corrections[1]).abs();
    if difference > FLOATING_FEET_TOLERANCE {
        return None;
    }

    let average = (corrections[0] + corrections[1]) * 0.5;
    let correction = average - FOOT_CONTACT_TARGET_DEPTH;
    (correction.abs() > VISUAL_ROOT_CORRECTION_DEADZONE).then_some(correction)
}

// ============================================================================
// 足 IK 実装
// ============================================================================

/// 2ベクトル間の最短弧回転。退化ケースは None を返す。
fn rotation_between(from: Vec3, to: Vec3) -> Option<Quat> {
    let from = from.normalize_or_zero();
    let to = to.normalize_or_zero();
    if from.length_squared() < 0.5 || to.length_squared() < 0.5 {
        return None;
    }
    let dot = from.dot(to).clamp(-1.0, 1.0);
    if dot > 0.9999 {
        return Some(Quat::IDENTITY);
    }
    if dot < -0.9999 {
        let axis = from.any_orthonormal_vector();
        return Some(Quat::from_axis_angle(axis, std::f32::consts::PI));
    }
    let axis = from.cross(to);
    Some(Quat::from_axis_angle(axis.normalize(), dot.acos()))
}

/// 2ボーンIKの解析解。
///
/// 股関節 `hip` から目標足首 `target` へ届く膝位置と、クランプ後の
/// 目標足首位置を返す。`pole` は膝が曲がる方向（進行方向）を与える。
/// 戻り値: (膝位置, クランプ済み目標足首, 股関節→目標の単位方向)。
fn solve_two_bone(
    hip: Vec3,
    knee: Vec3,
    ankle: Vec3,
    target: Vec3,
    pole: Vec3,
) -> Option<(Vec3, Vec3, Vec3)> {
    let l1 = (knee - hip).length();
    let l2 = (ankle - knee).length();
    if l1 < 1e-4 || l2 < 1e-4 {
        return None;
    }

    let mut to_target = target - hip;
    let mut dist = to_target.length();
    if dist < 1e-4 {
        return None;
    }
    // 脚が完全に伸び切らないよう目標をクランプする。
    let max_reach = (l1 + l2) - FOOT_IK_REACH_MARGIN;
    if dist > max_reach {
        to_target *= max_reach / dist;
        dist = max_reach;
    }
    let dir_ht = to_target / dist;
    let clamped_target = hip + to_target;

    // 余弦定理で股関節における内角を求める。
    let cos_a = ((l1 * l1 + dist * dist - l2 * l2) / (2.0 * l1 * dist)).clamp(-1.0, 1.0);
    let sin_a = (1.0 - cos_a * cos_a).max(0.0).sqrt();

    // pole を股関節→目標の軸に垂直な面へ射影し、膝の曲がる方向にする。
    // 退化時（pole が軸と平行）は任意の垂直方向を使う。
    let pole_dir = pole - dir_ht * pole.dot(dir_ht);
    let pole_dir = if pole_dir.length_squared() > 1e-6 {
        pole_dir.normalize()
    } else {
        dir_ht.any_orthonormal_vector()
    };

    let knee_pos = hip + l1 * (dir_ht * cos_a + pole_dir * sin_a);
    Some((knee_pos, clamped_target, dir_ht))
}

/// IK ソルブ結果。各値はボーンの「新しいローカル回転」。
struct LegIkPose {
    upper_local: Quat,
    lower_local: Quat,
    /// 足首の接地面合わせ。遊脚中は None（祖先の回転に追従するだけ）。
    foot_local: Option<Quat>,
}

/// Two-bone IK：股関節→膝→足首の各ボーンのワールド回転から
/// 目標足首へ届くローカル回転を求める。
///
/// * `upper_parent_world_rot`: UpperLeg の親（Hips 等）のワールド回転
/// * `flatten_toe_dir`: 接地時に足先方向をこの方向へ寝かせる
///   （地面法線に垂直な成分のみ残した単位ベクトル）
#[allow(clippy::too_many_arguments)]
fn solve_leg_ik(
    hip: Vec3,
    knee: Vec3,
    ankle: Vec3,
    toe: Vec3,
    upper_parent_world_rot: Quat,
    upper_world_rot: Quat,
    lower_world_rot: Quat,
    foot_world_rot: Quat,
    target: Vec3,
    pole: Vec3,
    flatten_toe_dir: Option<Vec3>,
) -> Option<LegIkPose> {
    let (knee_pos, ankle_target, _) = solve_two_bone(hip, knee, ankle, target, pole)?;

    // 現在の各ボーンの向き（関節→子関節のワールド方向）。
    let d1_cur = (knee - hip).normalize_or_zero();
    let d2_cur = (ankle - knee).normalize_or_zero();
    // 目標の向き。
    let d1_des = (knee_pos - hip).normalize_or_zero();
    let d2_des = (ankle_target - knee_pos).normalize_or_zero();
    if d1_cur.length_squared() < 0.5
        || d2_cur.length_squared() < 0.5
        || d1_des.length_squared() < 0.5
        || d2_des.length_squared() < 0.5
    {
        return None;
    }

    // 上腿を目標方向へ回す補正 C1。下腿は親の回転をそのまま受けるため
    // C1 が伝播した後の向きに対して追加補正 C2 を掛ける。
    let c1 = rotation_between(d1_cur, d1_des)?;
    let w_upper_new = c1 * upper_world_rot;
    let d2_after_parent = c1 * d2_cur;
    let c2 = rotation_between(d2_after_parent, d2_des)?;
    let w_lower_new = c2 * c1 * lower_world_rot;

    // ローカル回転へ変換（親の新しいワールド回転で割り戻す）。
    let upper_local = upper_parent_world_rot.inverse() * w_upper_new;
    let lower_local = w_upper_new.inverse() * w_lower_new;

    // 足首：祖先の補正（c2*c1）に足首自身の回転が追従する。
    // 接地時のみ、つま先方向を地面に寝かせる追加回転を掛ける。
    let foot_local = flatten_toe_dir.and_then(|desired| {
        let toe_dir_cur = (toe - ankle).normalize_or_zero();
        if toe_dir_cur.length_squared() < 0.5 {
            return None;
        }
        let accumulated = c2 * c1;
        let toe_dir_after = accumulated * toe_dir_cur;
        // 補正は部分的に行う：アニメーション本来の足首角度を残しつつ
        // 地面へ寝かせる。角度が大きすぎる場合は不自然なねじれを避けて
        // 適用しない。
        if toe_dir_after.angle_between(desired) > FOOT_IK_MAX_ALIGN_ANGLE {
            return None;
        }
        let blended = toe_dir_after
            .slerp(desired, FOOT_IK_ALIGN_STRENGTH)
            .normalize_or_zero();
        if blended.length_squared() < 0.5 {
            return None;
        }
        let c_foot = rotation_between(toe_dir_after, blended)?;
        let w_foot_new = c_foot * accumulated * foot_world_rot;
        Some(w_lower_new.inverse() * w_foot_new)
    });

    Some(LegIkPose {
        upper_local,
        lower_local,
        foot_local,
    })
}

/// プレイヤーの戦闘状態から IK を適用してよいか判定する。
/// 攻撃・回避・詠唱・被弾・死亡・空中・ステップ登り中は
/// アニメーションを優先する。登り中にプラントを維持すると
/// 体だけが上がって脚が伸び切り、足が宙に浮いて見える。
fn foot_ik_allowed(
    combat_state: crate::gameplay::combat::CombatState,
    grounded: bool,
    hurt: bool,
    dying: bool,
    climbing: bool,
) -> bool {
    if !PLAYER_FOOT_IK || !grounded || hurt || dying || climbing {
        return false;
    }
    !matches!(
        combat_state,
        crate::gameplay::combat::CombatState::Attacking
            | crate::gameplay::combat::CombatState::Dodging
            | crate::gameplay::combat::CombatState::CastingSkillA
            | crate::gameplay::combat::CombatState::CastingSkillB
    )
}

/// 足 IK メインシステム。アニメーション評価後・Transform伝播前に実行し、
/// Foot_L/Foot_R の UpperLeg/LowerLeg/Foot ローカル回転を書き換える。
pub fn update_foot_ik(
    pause_menu: Res<super::PauseMenuState>,
    time: Res<Time>,
    player_query: Query<
        (
            &crate::gameplay::character::Character,
            &IkState,
            &Transform,
            Option<&crate::gameplay::character::damage::PlayerHurtReaction>,
            Has<crate::gameplay::character::damage::PlayerDeathReaction>,
            Has<super::PlayerStepClimb>,
        ),
        With<Player>,
    >,
    mut states: Query<(Entity, &FootBone, &mut FootIkState)>,
    child_of_query: Query<&ChildOf>,
    transform_helper: TransformHelper,
    spatial_query: SpatialQuery,
    names: Query<&Name>,
) {
    if pause_menu.open || !PLAYER_FOOT_IK {
        return;
    }
    let dt = time.delta_secs();
    let weight_blend = 1.0 - (-FOOT_IK_WEIGHT_SPEED * dt).exp();

    for (foot_entity, foot, mut state) in &mut states {
        // 前フレームの適用待ちをクリア（今回ソルブできた場合のみ再設定）。
        state.pending = None;
        let (Some(upper), Some(lower)) = (foot.upper_leg, foot.lower_leg) else {
            continue;
        };
            let Ok((character, ik_state, player_transform, hurt, dying, climbing)) =
                player_query.get(foot.player)
            else {
                continue;
            };
            // 段差の降り際は1段ごとに短時間だけ非接地になる。
            // 猶予期間内は足がまだ地面近くにあるためIKを維持し、
            // 降り段で足が浮いたり再プラントで飛んだりするのを防ぐ。
            let grounded = ik_state.grounded || ik_state.airborne_secs <= FOOT_IK_AIRBORNE_GRACE;
            let allowed = foot_ik_allowed(
                character.combat_state,
                grounded,
                hurt.is_some(),
                dying,
                climbing,
            );

            // 現在のボーンワールド姿勢（アニメーション評価直後のローカルから計算）。
            let (Ok(g_upper), Ok(g_lower), Ok(g_foot), Ok(g_toe)) = (
                transform_helper.compute_global_transform(upper),
                transform_helper.compute_global_transform(lower),
                transform_helper.compute_global_transform(foot_entity),
                transform_helper.compute_global_transform(foot.toe),
            ) else {
                continue;
            };
            let hip = g_upper.translation();
            let knee = g_lower.translation();
            let ankle = g_foot.translation();
            let toe = g_toe.translation();

            let l1 = (knee - hip).length();
            let l2 = (ankle - knee).length();
            if l1 < 1e-4 || l2 < 1e-4 {
                continue;
            }

            // ---- プランティング状態機械 ----
            // IK適用不可（戦闘・空中等）の間はレイキャスト自体を省く。
            let mut target: Option<Vec3> = None;
            let mut contact_normal: Option<Vec3> = None;
            let mut weight_target = 0.0f32;

            if allowed {
                // アニメーション足首の真下へレイを飛ばし、接地判定と
                // 遊脚時の高さ補正ターゲットを得る。
                // 段差の降り際など足首の真下が側面や崖で遮られて
                // レイが外れた場合は、つま先の真下へフォールバックする。
                // これがないと段差で遊脚の高さ補正が効かず足が浮く。
                let filter = SpatialQueryFilter::from_excluded_entities([foot.player]);
                let ground_ray = |origin: Vec3| {
                    ray_debug::cast_ray_predicate(
                        &spatial_query,
                        origin,
                        Dir3::NEG_Y,
                        FOOT_IK_RAY_DISTANCE,
                        true,
                        &filter,
                        &|collider| {
                            names.get(collider).is_ok_and(is_player_walkable_surface)
                        },
                    )
                    .filter(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)
                    .map(|hit| (origin.y - hit.distance, hit.normal))
                };
                let ankle_ray_origin = ankle + Vec3::Y * FOOT_IK_RAY_START;
                let ground_a = ground_ray(ankle_ray_origin).or_else(|| {
                    ground_ray(toe + Vec3::Y * FOOT_IK_RAY_START)
                });
                let ground_y_a = ground_a.map(|(ground_y, _)| ground_y);
                let ground_normal_a = ground_a.map(|(_, normal)| normal);
                let clearance_a = ground_y_a.map(|ground_y| ankle.y - ground_y);

                // プランティング中：固定位置の真下の地面へYを追従させる。
                if let Some(planted) = state.planted {
                    let origin_b = planted + Vec3::Y * FOOT_IK_RAY_START;
                    let hit_b = ray_debug::cast_ray_predicate(
                        &spatial_query,
                        origin_b,
                        Dir3::NEG_Y,
                        FOOT_IK_RAY_DISTANCE,
                        true,
                        &filter,
                        &|collider| {
                            names.get(collider).is_ok_and(is_player_walkable_surface)
                        },
                    )
                    .filter(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y);
                    if let Some(hit_b) = hit_b {
                        let ground_y_b = origin_b.y - hit_b.distance;
                        let desired_y = ground_y_b + state.ankle_height;
                        let y_damp = 1.0 - (-FOOT_IK_PLANTED_Y_DAMP * dt).exp();
                        state.planted = Some(Vec3::new(
                            planted.x,
                            planted.y + (desired_y - planted.y) * y_damp,
                            planted.z,
                        ));
                        contact_normal = Some(hit_b.normal);
                    } else {
                        // 固定位置の下に地面が無い（縁・崖）→ 解除。
                        state.planted = None;
                    }
                }

                if let Some(planted) = state.planted {
                    // 遊脚への遷移判定：アニメーションが足を十分に
                    // 持ち上げたら解除。ドリフト超過・脚のリーチ超過
                    // の場合は足がまだ地面近くにあるため、持ち上がるまで
                    // 再プラントをブロックする（解除→即再プラントの
                    // ワープ防止）。
                    let lifted = clearance_a.is_none_or(|c| c > FOOT_IK_PLANT_EXIT_HEIGHT);
                    let drift = Vec2::new(ankle.x - planted.x, ankle.z - planted.z).length()
                        > FOOT_IK_MAX_PLANT_DRIFT;
                    // 段差を上がった後など、体だけが先に上がって
                    // プラント位置へ脚が届かなくなった場合、IKは
                    // ターゲットをクランプするため足首が宙に浮く。
                    // ソルバが実際にクランプする境界と同じ条件で
                    // 早期に解除し、遊脚補正へ切り替える。
                    let overextended =
                        (planted - hip).length() > (l1 + l2) - FOOT_IK_REACH_MARGIN;
                    if lifted {
                        state.planted = None;
                        state.awaiting_liftoff = false;
                        state.awaiting_liftoff_timer = 0.0;
                    } else if drift || overextended {
                        state.planted = None;
                        state.awaiting_liftoff = true;
                        state.awaiting_liftoff_timer = 0.0;
                    } else {
                        target = Some(planted);
                        weight_target = 1.0;
                        if contact_normal.is_none() {
                            contact_normal = ground_normal_a;
                        }
                    }
                }

                // ドリフト解除後、アニメーションの足が実際に
                // 遊脚域まで持ち上がったら再プラント許可を出す。
                // 低い歩行アニメではクリアランスが EXIT_HEIGHT を
                // 超えないことがあり、タイムアウトで必ず解除する
                // （解除しないとIKが永久に外れて足が浮いたまま）。
                if state.awaiting_liftoff {
                    state.awaiting_liftoff_timer += dt;
                    if state.awaiting_liftoff_timer >= FOOT_IK_LIFTWAIT_TIMEOUT
                        || clearance_a.is_some_and(|c| c > FOOT_IK_PLANT_EXIT_HEIGHT)
                    {
                        state.awaiting_liftoff = false;
                        state.awaiting_liftoff_timer = 0.0;
                    }
                }

                if state.planted.is_none() {
                    if let (Some(clearance), Some(ground_y)) = (clearance_a, ground_y_a) {
                        // `awaiting_liftoff` がブロックするのは
                        // 「接地位置の記録」だけ。解除待ちの間も
                        // 遊脚の高さ補正は適用する。これがないと
                        // 解除から再プラントまでIKが完全に外れ、
                        // アニメーション本来の浮きが残る。
                        if !state.awaiting_liftoff && clearance < FOOT_IK_PLANT_ENTER_HEIGHT {
                            // 接地開始：足首高さをリグ形状から算出して
                            // 固定位置を記録する。
                            // アニメーションのクリアランスをそのまま使うと
                            // 「アニメが足を浮かせた分」まで保存されてしまい、
                            // 一方でクリアランス最小値の追跡はめり込みポーズを
                            // 拾って足を沈めすぎる。どちらも不正確なため、
                            // 「足首→つま先の高さ + つま先→足裏の隙間」という
                            // リグ固有の値で推定する（足裏接地面の補正）。
                            let rig_height =
                                (ankle.y - toe.y).max(0.0) + FOOT_IK_TOE_SOLE_GAP;
                            let measured =
                                rig_height.clamp(FOOT_IK_MIN_ANKLE_HEIGHT, FOOT_IK_MAX_ANKLE_HEIGHT);
                            // ポーズのピッチで値が揺れるため緩やかに追従させる。
                            state.ankle_height += (measured - state.ankle_height) * 0.6;
                            let planted = Vec3::new(
                                ankle.x,
                                ground_y + state.ankle_height,
                                ankle.z,
                            );
                            state.planted = Some(planted);
                            target = Some(planted);
                            weight_target = 1.0;
                            contact_normal = ground_normal_a;
                        } else if clearance < FOOT_IK_SWING_HEIGHT {
                            // 遊脚：XZはアニメーション追従、Yだけ接地面へ補正。
                            // 未計測（初回）の場合は既定値を使う。
                            let ankle_height = state.ankle_height;
                            target = Some(Vec3::new(
                                ankle.x,
                                ground_y + ankle_height,
                                ankle.z,
                            ));
                            weight_target = FOOT_IK_SWING_WEIGHT;
                            contact_normal = ground_normal_a;
                        }
                    }
                }
            } else {
                state.planted = None;
                state.awaiting_liftoff = false;
                state.awaiting_liftoff_timer = 0.0;
            }

            // ---- IK ウェイト平滑化 ----
            state.weight += (weight_target - state.weight) * weight_blend;
            state.debug_phase = if state.planted.is_some() {
                FootIkPhase::Planted
            } else {
                FootIkPhase::Swing
            };

            let Some(mut ik_target) = target else {
                state.debug_delta = 0.0;
                continue;
            };
            if state.weight < 0.001 {
                state.debug_delta = 0.0;
                continue;
            }

            // 補正量の制限：目標がアニメーション足首から離れすぎる場合は
            // 足首方向へ引き戻す。
            let to_target = ik_target - ankle;
            if to_target.length() > FOOT_IK_MAX_TARGET_OFFSET {
                ik_target = ankle + to_target.normalize() * FOOT_IK_MAX_TARGET_OFFSET;
            }
            state.debug_delta = (ik_target - ankle).length();

            // 膝の向き：プレイヤーの進行方向（水平方け前方）。
            let pole = (player_transform.rotation * Vec3::NEG_Z)
                .with_y(0.0)
                .normalize_or_zero();
            let pole = if pole.length_squared() > 0.5 {
                pole
            } else {
                Vec3::Z
            };

            // UpperLeg の親のワールド回転（ローカル変換に必要）。
            let Ok(upper_parent) =
                child_of_query.get(upper).map(|child_of| child_of.parent())
            else {
                continue;
            };
            let Ok(g_upper_parent) = transform_helper.compute_global_transform(upper_parent)
            else {
                continue;
            };

            // 接地中のみ足首を地面へ寝かせる。つま先方向を地面法線に
            // 垂直な面へ射影したものを目標にする。
            let flatten_toe_dir = if state.planted.is_some() {
                contact_normal.and_then(|normal| {
                    let toe_dir = (toe - ankle).normalize_or_zero();
                    if toe_dir.length_squared() < 0.5 {
                        return None;
                    }
                    let flat = toe_dir - normal * toe_dir.dot(normal);
                    (flat.length() > 0.25).then(|| flat.normalize())
                })
            } else {
                None
            };

            let Some(pose) = solve_leg_ik(
                hip,
                knee,
                ankle,
                toe,
                g_upper_parent.rotation(),
                g_upper.rotation(),
                g_lower.rotation(),
                g_foot.rotation(),
                ik_target,
                pole,
                flatten_toe_dir,
            ) else {
                continue;
            };

            state.pending = Some(PendingFootIk {
                upper_local: pose.upper_local,
                lower_local: pose.lower_local,
                foot_local: pose.foot_local,
                weight: state.weight,
            });
        }
}

/// `update_foot_ik` が FootIkState に積んだIK結果を、
/// UpperLeg/LowerLeg/Foot のローカル回転へ slerp で適用する。
/// `Query<&mut Transform>` と TransformHelper の競合を避けるため
/// ソルブとは別システムに分けている。
pub fn apply_foot_ik(
    pause_menu: Res<super::PauseMenuState>,
    mut states: Query<(Entity, &FootBone, &mut FootIkState)>,
    mut transforms: Query<&mut Transform>,
) {
    if pause_menu.open || !PLAYER_FOOT_IK {
        return;
    }
    for (foot_entity, foot, mut state) in &mut states {
        let Some(pending) = state.pending.take() else {
            continue;
        };
        let (Some(upper), Some(lower)) = (foot.upper_leg, foot.lower_leg) else {
            continue;
        };
        if let Ok(mut transform) = transforms.get_mut(upper) {
            transform.rotation =
                transform.rotation.slerp(pending.upper_local, pending.weight);
        }
        if let Ok(mut transform) = transforms.get_mut(lower) {
            transform.rotation =
                transform.rotation.slerp(pending.lower_local, pending.weight);
        }
        if let (Some(foot_local), Ok(mut transform)) =
            (pending.foot_local, transforms.get_mut(foot_entity))
        {
            transform.rotation = transform.rotation.slerp(foot_local, pending.weight);
        }
    }
}

pub struct IkPlugin;

impl Plugin for IkPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (identify_foot_bones, update_ik_grounding)
                .chain()
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            PostUpdate,
            (
                stabilize_player_armature_vertical_motion,
                update_foot_grounding,
                apply_shared_foot_grounding,
                update_foot_ik,
                apply_foot_ik,
                super::player::walking_bob_test::measure_walking_bob,
            )
                .chain()
                .run_if(in_state(AppState::InGame))
                .after(AnimationSystems)
                .before(TransformSystems::Propagate),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_offset_adjusts_model_without_repositioning_foot_bones() {
        assert_eq!(shared_floating_offset(&[-0.3, -0.32]), Some(-0.32));
    }

    #[test]
    fn shared_offset_does_not_move_the_model_when_only_one_foot_is_raised() {
        assert_eq!(shared_floating_offset(&[0.0, -0.3]), None);
    }

    #[test]
    fn shared_offset_corrects_small_model_floating() {
        assert_eq!(shared_floating_offset(&[-0.05, -0.06]), Some(-0.065));
    }

    #[test]
    fn shared_offset_corrects_a_few_millimeters_of_foot_floating() {
        let correction = shared_floating_offset(&[-0.006, -0.006]).unwrap();
        assert!((correction - -0.016).abs() < 0.000001);
    }

    #[test]
    fn shared_offset_stops_when_the_contact_target_is_reached() {
        assert_eq!(shared_floating_offset(&[0.01, 0.01]), None);
    }

    #[test]
    fn shared_offset_rejects_feet_on_different_step_heights() {
        assert_eq!(shared_floating_offset(&[-0.02, -0.08]), None);
    }

    #[test]
    fn player_visual_transform_compensates_armature_tilt_without_model_height_offset() {
        let transform = upright_player_visual_transform();
        let model_up = transform.rotation * PLAYER_ARMATURE_BIND_ROTATION * Vec3::Y;

        assert!(model_up.angle_between(Vec3::Y) < 0.001);
        let original_origin =
            Quat::from_rotation_y(std::f32::consts::PI) * PLAYER_ARMATURE_BIND_TRANSLATION;
        let corrected_origin =
            transform.translation + transform.rotation * PLAYER_ARMATURE_BIND_TRANSLATION;
        // 意図的な高さオフセットを除けば、傾き補正はアーマチュア原点を
        // 水平方向に動かさない（"fix home" で導入した下方向シフトのみ許容）。
        let unexpected_drift =
            corrected_origin - original_origin + Vec3::Y * PLAYER_VISUAL_CENTER_OFFSET_Y;
        assert!(unexpected_drift.length() < 0.0001);
        assert!(transform.translation.x.abs() < 0.1);
        assert!(transform.translation.z.abs() < 0.1);
    }

    #[test]
    fn two_bone_solver_preserves_bone_lengths() {
        let hip = Vec3::new(0.0, 1.0, 0.0);
        let knee = Vec3::new(0.2, 0.5, 0.2);
        let ankle = Vec3::new(0.3, 0.15, 0.35);
        let target = Vec3::new(0.2, 0.15, 0.35);
        let l1 = (knee - hip).length();
        let l2 = (ankle - knee).length();

        let (knee_pos, clamped_target, _) =
            solve_two_bone(hip, knee, ankle, target, Vec3::Z).unwrap();

        assert!((knee_pos - hip).length() - l1 < 0.0001);
        assert!((clamped_target - knee_pos).length() - l2 < 0.0001);
        assert!((clamped_target - target).length() < 0.0001);
    }

    #[test]
    fn two_bone_solver_clamps_unreachable_target() {
        let hip = Vec3::new(0.0, 1.0, 0.0);
        let knee = Vec3::new(0.0, 0.55, 0.0);
        let ankle = Vec3::new(0.0, 0.12, 0.10);
        let l1 = (knee - hip).length();
        let l2 = (ankle - knee).length();
        let max_reach = l1 + l2 - FOOT_IK_REACH_MARGIN;
        // 脚の届かない遠くの目標。
        let target = Vec3::new(0.0, -5.0, 5.0);

        let (knee_pos, clamped_target, _) =
            solve_two_bone(hip, knee, ankle, target, Vec3::Z).unwrap();

        assert!((knee_pos - hip).length() - l1 < 0.0001);
        assert!((clamped_target - knee_pos).length() - l2 < 0.0001);
        assert!((clamped_target - hip).length() - max_reach < 0.001);
    }

    #[test]
    fn two_bone_solver_returns_none_for_degenerate_leg() {
        let hip = Vec3::ZERO;
        let knee = Vec3::ZERO;
        let ankle = Vec3::new(0.0, 0.1, 0.0);
        assert!(solve_two_bone(hip, knee, ankle, Vec3::new(0.0, 0.0, 0.3), Vec3::Z).is_none());
    }

    #[test]
    fn leg_ik_produces_unit_quaternions() {
        let hip = Vec3::new(0.0, 1.0, 0.0);
        let knee = Vec3::new(0.02, 0.55, 0.03);
        let ankle = Vec3::new(0.05, 0.12, 0.14);
        let toe = Vec3::new(0.06, 0.03, 0.26);
        let target = Vec3::new(0.08, 0.10, 0.24);
        let identity = Quat::IDENTITY;

        let pose = solve_leg_ik(
            hip, knee, ankle, toe, identity, identity, identity, identity, target, Vec3::Z,
            None,
        )
        .expect("leg ik should solve for a reachable target");

        for quat in [pose.upper_local, pose.lower_local]
            .into_iter()
            .chain(pose.foot_local)
        {
            assert!((quat.length() - 1.0).abs() < 0.001);
        }
    }

    #[test]
    fn foot_ik_is_blocked_during_combat_and_airborne() {
        use crate::gameplay::combat::CombatState;
        assert!(foot_ik_allowed(CombatState::Idle, true, false, false, false));
        assert!(!foot_ik_allowed(CombatState::Idle, false, false, false, false));
        assert!(!foot_ik_allowed(CombatState::Idle, true, true, false, false));
        assert!(!foot_ik_allowed(CombatState::Idle, true, false, true, false));
        assert!(!foot_ik_allowed(CombatState::Idle, true, false, false, true));
        assert!(!foot_ik_allowed(CombatState::Attacking, true, false, false, false));
        assert!(!foot_ik_allowed(CombatState::Dodging, true, false, false, false));
        assert!(!foot_ik_allowed(
            CombatState::CastingSkillA,
            true,
            false,
            false,
            false
        ));
        assert!(!foot_ik_allowed(
            CombatState::CastingSkillB,
            true,
            false,
            false,
            false
        ));
    }

    #[test]
    fn armature_vertical_stabilization_keeps_horizontal_root_motion() {
        let mut transform = Transform::from_xyz(0.4, 0.2, -0.7);

        stabilize_armature_height(&mut transform);

        assert_eq!(transform.translation.x, 0.4);
        assert_eq!(transform.translation.z, -0.7);
        assert_eq!(transform.translation.y, PLAYER_ARMATURE_BIND_TRANSLATION.y);
    }
}
