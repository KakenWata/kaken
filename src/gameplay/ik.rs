use crate::AppState;
use avian3d::prelude::*;
use bevy::app::AnimationSystems;
use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;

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
}

#[derive(Component)]
pub struct FootBone {
    pub player: Entity,
    pub toe: Entity,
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
                    commands.entity(entity).insert(FootBone { player, toe });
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
                name_query,
                armature_roots,
            );
        }
    }
    found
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
        Query<(Entity, &FootBone, &ChildOf)>,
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

    let foot_bones: Vec<(Entity, Entity, Entity)> = foot_queries
        .p0()
        .iter()
        .filter_map(|(foot_entity, foot, _)| {
            player_query
                .get(foot.player)
                .is_ok()
                .then_some((foot_entity, foot.player, foot.toe))
        })
        .collect();

    let mut foot_debug = Vec::new();

    for (foot_entity, player_entity, toe_entity) in foot_bones {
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
        ));
    }

    let timer = debug_timer.get_or_insert_with(|| Timer::from_seconds(1.0, TimerMode::Repeating));
    timer.tick(time.delta());
    if timer.just_finished() && settings.show_ik_debug {
        for (player_entity, player_transform, ik_state, _) in &player_query {
            let feet = foot_debug
                .iter()
                .filter(|(entity, ..)| *entity == player_entity)
                .map(|(_, foot, ankle, toe, ground, gap, collider)| {
                    format!(
                        "foot={foot:?} ankle=({:.2},{:.2},{:.2}) toe=({:.2},{:.2},{:.2}) collider={} ground_y={} ground_toe_gap={}",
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
    fn armature_vertical_stabilization_keeps_horizontal_root_motion() {
        let mut transform = Transform::from_xyz(0.4, 0.2, -0.7);

        stabilize_armature_height(&mut transform);

        assert_eq!(transform.translation.x, 0.4);
        assert_eq!(transform.translation.z, -0.7);
        assert_eq!(transform.translation.y, PLAYER_ARMATURE_BIND_TRANSLATION.y);
    }
}
