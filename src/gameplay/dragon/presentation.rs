use super::attack::{DragonLunge, DragonSwoop, probe_ground_y};
use super::{
    DragonActCues, DragonBehavior, DragonBehaviorState, DragonSpawnIntro, DragonSteerPlan,
};
use crate::gameplay::sound::{SoundAssets, SoundSettings, play_dragon_roar};
use crate::gameplay::{Dragon, PauseMenuState, Player};
use avian3d::prelude::{Position, SpatialQuery};
use bevy::math::Affine3A;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;
use rand::Rng;

/// アイドル時の咆哮（ambient roar）の間隔タイマー。
/// 戦闘中は鳴らさず、Idle に戻ってからランダム間隔で鳴らす。
#[derive(Component)]
pub struct DragonAmbience {
    pub roar_timer: Timer,
}

impl Default for DragonAmbience {
    fn default() -> Self {
        Self {
            // 出現直後ではなく、少し落ち着いてから最初の咆哮を鳴らす。
            roar_timer: Timer::from_seconds(6.0, TimerMode::Once),
        }
    }
}

#[derive(Component)]
pub struct PlaceholderAnimator {
    pub current_act: Option<super::DragonAct>,
    pub flash_timer: f32,
    pub scale_pulse_timer: f32,
}

impl Default for PlaceholderAnimator {
    fn default() -> Self {
        Self {
            current_act: None,
            flash_timer: 0.0,
            scale_pulse_timer: 0.0,
        }
    }
}

pub fn update_placeholder_animator(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut dragon_query: Query<
        (&mut PlaceholderAnimator, &DragonBehavior, &mut Transform),
        With<Dragon>,
    >,
) {
    if pause_menu.open {
        return;
    }

    for (mut animator, behavior, mut transform) in dragon_query.iter_mut() {
        let dt = time.delta_secs();

        match behavior.state {
            DragonBehaviorState::Telegraph(act) => {
                if animator.current_act != Some(act) {
                    animator.current_act = Some(act);
                    animator.flash_timer = 0.5;
                    animator.scale_pulse_timer = behavior.state_timer;
                }
            }
            DragonBehaviorState::Attack(_) => {
                animator.current_act = None;
            }
            _ => {
                animator.current_act = None;
            }
        }

        // パルスなしの基準スケールは 0.5。フラッシュ/脈動があれば上書きする。
        let mut uniform_scale = 0.5f32;
        if animator.flash_timer > 0.0 {
            animator.flash_timer -= dt;
            let flash_intensity = (animator.flash_timer / 0.5).sin().abs();
            uniform_scale = 0.5 * (1.0 + flash_intensity * 0.1);
        }
        if animator.current_act.is_some() && animator.scale_pulse_timer > 0.0 {
            animator.scale_pulse_timer -= dt;
            uniform_scale = 0.5 * (1.0 + (animator.scale_pulse_timer * 3.0).sin() * 0.05);
        }

        // 毎フレーム同じスケールを書き込むと change detection が立ち、
        // ドラゴンのボーン配下（約100エンティティ）の GlobalTransform 伝播が
        // 毎フレーム走る。値が変わる時だけ書き込む。
        let target_scale = Vec3::splat(uniform_scale);
        if transform.scale != target_scale {
            transform.scale = target_scale;
        }
    }
}

/// アイドル中のドラゴンが時折咆哮する（存在感の演出）。
/// 戦闘行動中は鳴らさず、タイマーだけ進めて Idle 復帰後に鳴らす。
/// サウンド系リソースはテスト環境でも動くよう Option で受け取る。
pub fn update_dragon_idle_roars(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut dragon_query: Query<(&DragonBehavior, &mut DragonAmbience), With<Dragon>>,
    sound_assets: Option<Res<SoundAssets>>,
    sound_settings: Option<Res<SoundSettings>>,
    audio: Option<Res<bevy_kira_audio::Audio>>,
) {
    if pause_menu.open {
        return;
    }
    let (Some(assets), Some(settings), Some(audio)) = (
        sound_assets.as_ref(),
        sound_settings.as_ref(),
        audio.as_ref(),
    ) else {
        return;
    };

    let mut rng = rand::thread_rng();
    for (behavior, mut ambience) in dragon_query.iter_mut() {
        ambience.roar_timer.tick(time.delta());
        if !ambience.roar_timer.is_finished() {
            continue;
        }
        if behavior.state == DragonBehaviorState::Idle {
            play_dragon_roar(assets, settings, audio);
        }
        // 次の咆哮までの間隔は 7〜14 秒のランダム。
        ambience
            .roar_timer
            .set_duration(std::time::Duration::from_secs_f32(rng.gen_range(7.0..14.0)));
        ambience.roar_timer.reset();
    }
}

/// スキン変形後の全メッシュ境界が地面より上にあるための余白。
const DRAGON_GROUND_MARGIN: f32 = 0.05;

fn required_dragon_ground_lift(
    bounds_min_y: f32,
    ground_y: f32,
    applied: f32,
    previous_target: f32,
) -> f32 {
    let unlifted_min_y = bounds_min_y - applied;
    previous_target.max((ground_y + DRAGON_GROUND_MARGIN - unlifted_min_y).max(0.0))
}

#[derive(Component, Default)]
pub struct DragonGroundLift {
    applied: f32,
    target: f32,
}

#[derive(Component)]
pub(crate) struct DragonSkinnedBoundsReady;

/// GLTF既定のbind-pose boundsを、アニメーション中の全頂点を囲むboundsへ変換する。
pub(crate) fn ensure_dragon_skinned_mesh_bounds(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    dragons: Query<(Entity, &Children, Option<&DragonGroundLift>), With<Dragon>>,
    children_query: Query<&Children>,
    skinned_meshes: Query<
        (Entity, &Mesh3d),
        (With<SkinnedMesh>, Without<DragonSkinnedBoundsReady>),
    >,
) {
    // 初期化済みなら階層走査自体をスキップする（毎フレームの無駄な
    // Vec確保とChildren走査を避ける）。
    if skinned_meshes.is_empty() {
        return;
    }
    for (dragon, children, lift) in &dragons {
        if lift.is_none() {
            commands.entity(dragon).insert(DragonGroundLift::default());
        }

        let mut stack: Vec<Entity> = children.iter().collect();
        while let Some(entity) = stack.pop() {
            if let Ok(children) = children_query.get(entity) {
                stack.extend(children.iter());
            }
            let Ok((mesh_entity, mesh_handle)) = skinned_meshes.get(entity) else {
                continue;
            };
            let Some(mut mesh) = meshes.get_mut(&mesh_handle.0) else {
                continue;
            };
            if let Err(error) = mesh.generate_skinned_mesh_bounds() {
                warn!("[DragonGroundClearance] Failed to create skinned bounds: {error}");
            }
            commands
                .entity(mesh_entity)
                .insert(DragonSkinnedBoundsReady);
        }
    }
}

/// アニメーション評価後のスキンメッシュ全体を囲うboundsから、必要な持ち上げ量を求める。
pub(crate) fn probe_dragon_skinned_mesh_clearance(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    inverse_bindposes_assets: Res<Assets<SkinnedMeshInverseBindposes>>,
    meshes: Res<Assets<Mesh>>,
    transforms: TransformHelper,
    anchors: Query<Entity, Or<(With<Dragon>, With<Player>)>>,
    children_query: Query<&Children>,
    skinned_meshes: Query<(&Mesh3d, &SkinnedMesh), With<DragonSkinnedBoundsReady>>,
    mut dragons: Query<
        (&Children, &mut DragonGroundLift),
        (With<Dragon>, Without<DragonSpawnIntro>),
    >,
    mut probe_timer: Local<Option<Timer>>,
) {
    if pause_menu.open {
        return;
    }

    // このプローブは全ジョイント×8コーナーのグローバルトランスフォーム計算と
    // 9本の地面レイを毎フレーム行うため重い。リフトは一方向（単調増加）で
    // 姿勢変化も滑らかなので、毎フレームではなく 10Hz で十分。
    // 適用側 (`apply_dragon_skinned_mesh_clearance`) は毎フレーム動く。
    let probe_timer = probe_timer.get_or_insert_with(|| {
        Timer::from_seconds(0.1, TimerMode::Repeating)
    });
    probe_timer.tick(time.delta());
    if !probe_timer.just_finished() {
        return;
    }

    let excluded_anchors: Vec<Entity> = anchors.iter().collect();
    for (children, mut lift) in &mut dragons {
        let mut excluded = excluded_anchors.clone();
        let mut stack: Vec<Entity> = children.iter().collect();
        let mut mesh_entities = Vec::new();
        while let Some(entity) = stack.pop() {
            excluded.push(entity);
            if let Ok(children) = children_query.get(entity) {
                stack.extend(children.iter());
            }
            if skinned_meshes.contains(entity) {
                mesh_entities.push(entity);
            }
        }

        let mut bounds_min = Vec3::splat(f32::INFINITY);
        let mut bounds_max = Vec3::splat(f32::NEG_INFINITY);
        for entity in mesh_entities {
            let Ok((mesh_handle, skin)) = skinned_meshes.get(entity) else {
                continue;
            };
            let Some(mesh) = meshes.get(&mesh_handle.0) else {
                continue;
            };
            let Some(bounds) = mesh.skinned_mesh_bounds() else {
                continue;
            };
            let Some(inverse_bindposes) = inverse_bindposes_assets.get(&skin.inverse_bindposes)
            else {
                continue;
            };

            for (&joint_index, joint_bounds) in bounds.iter() {
                let index = joint_index.0 as usize;
                let (Some(&joint), Some(&inverse_bindpose)) =
                    (skin.joints.get(index), inverse_bindposes.get(index))
                else {
                    continue;
                };
                let Ok(joint_transform) = transforms.compute_global_transform(joint) else {
                    continue;
                };
                let world_from_model =
                    joint_transform.affine() * Affine3A::from_mat4(inverse_bindpose);
                for x in [-1.0, 1.0] {
                    for y in [-1.0, 1.0] {
                        for z in [-1.0, 1.0] {
                            let corner =
                                joint_bounds.center + joint_bounds.half_size * Vec3::new(x, y, z);
                            let world = world_from_model.transform_point3(corner);
                            bounds_min = bounds_min.min(world);
                            bounds_max = bounds_max.max(world);
                        }
                    }
                }
            }
        }
        if !bounds_min.is_finite() || !bounds_max.is_finite() {
            continue;
        }

        // AABBの四隅と中心の地面高を調べ、斜面や段差にも対応する。
        let center = (bounds_min + bounds_max) * 0.5;
        let ground_samples = [
            Vec2::new(bounds_min.x, bounds_min.z),
            Vec2::new(bounds_min.x, bounds_max.z),
            Vec2::new(bounds_max.x, bounds_min.z),
            Vec2::new(bounds_max.x, bounds_max.z),
            Vec2::new(center.x, bounds_min.z),
            Vec2::new(center.x, bounds_max.z),
            Vec2::new(bounds_min.x, center.z),
            Vec2::new(bounds_max.x, center.z),
            Vec2::new(center.x, center.z),
        ];
        let ground_y = ground_samples
            .into_iter()
            .filter_map(|point| {
                probe_ground_y(&spatial_query, &excluded, point.x, point.y, bounds_min.y)
            })
            .reduce(f32::max);
        let Some(ground_y) = ground_y else {
            continue;
        };

        // 持ち上げは一方向にのみ適用し、後続フレームで姿勢が変わっても
        // いったん確保した地面クリアランスを失わないようにする。
        lift.target =
            required_dragon_ground_lift(bounds_min.y, ground_y, lift.applied, lift.target);
    }
}

/// 求めたクリアランスをTransformとAvianのPositionへ反映し、描画前に階層へ伝播させる。
pub(crate) fn apply_dragon_skinned_mesh_clearance(
    pause_menu: Res<PauseMenuState>,
    mut dragons: Query<
        (&mut DragonGroundLift, &mut Transform, &mut Position),
        (With<Dragon>, Without<DragonSpawnIntro>),
    >,
) {
    if pause_menu.open {
        return;
    }
    for (mut lift, mut transform, mut position) in &mut dragons {
        let delta = lift.target - lift.applied;
        if delta <= 0.0 {
            continue;
        }
        transform.translation.y += delta;
        position.0.y += delta;
        lift.applied = lift.target;
    }
}

/// ドラゴンモデルの正面が +Z を向いている前提のヨー補正。
/// モデルが逆を向いている場合は `PI` にする。
const DRAGON_MODEL_YAW_OFFSET: f32 = 0.0;

/// ドラゴンの正面（yaw）を状況に応じたターゲットへ滑らかに向ける。
///
/// アニメーション無しでも「実際と同じ向きの変化」をさせるための
/// プレゼンテーション層。移動は `update_dragon_lunge`（突進）が担当し、
/// ここでは rotation のみを書く（scale は PlaceholderAnimator が担当）。
///
/// * 突進中        : 突進方向
/// * ブレス        : テレグラフで固定した着弾地点
/// * 移動中        : ステアリングの移動方向
/// * 停止中        : ロック地点またはプレイヤー
pub fn update_dragon_facing(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    player_query: Query<&GlobalTransform, (With<Player>, Without<Dragon>)>,
    mut dragon_query: Query<
        (
            &DragonActCues,
            &DragonBehavior,
            Option<&DragonLunge>,
            Option<&DragonSwoop>,
            Option<&DragonSteerPlan>,
            &mut Transform,
        ),
        With<Dragon>,
    >,
) {
    if pause_menu.open {
        return;
    }

    let dt = time.delta_secs();
    let player_position = player_query.single().ok().map(|t| t.translation());

    for (cues, behavior, lunge, swoop, steer_plan, mut transform) in dragon_query.iter_mut() {
        // 急降下中は update_dragon_swoop がヨー＋ピッチを直接制御する。
        // ここで yaw のみへ slerp するとピッチが消えるためスキップする。
        if swoop.is_some() {
            continue;
        }
        let origin = transform.translation;

        // テレグラフで固定した地点があればそちらを向く
        // （攻撃がどこに出るかをドラゴンの姿勢で予告する）。
        // 突進中は進行方向を向く。
        let target = if let Some(lunge) = lunge {
            Some(origin + lunge.direction)
        } else if let Some(direction) = steer_plan.and_then(DragonSteerPlan::movement_direction) {
            Some(origin + direction)
        } else {
            cues.locked_target.or(player_position)
        };

        let Some(target) = target else {
            continue;
        };

        let to_target = Vec3::new(target.x - origin.x, 0.0, target.z - origin.z);
        if to_target.length_squared() < f32::EPSILON {
            continue;
        }
        let direction = to_target.normalize();

        // +Z を direction に向けるヨー角。
        let target_yaw = direction.x.atan2(direction.z) + DRAGON_MODEL_YAW_OFFSET;
        let target_rotation = Quat::from_rotation_y(target_yaw);

        // 既に目標へ十分近い場合は書き込まない。slerp は収束後も微小な
        // 回転を書き続け、Transform の change detection 経由でボーン配下へ
        // 伝播コストが毎フレーム発生するのを防ぐ。
        let angle_diff = transform.rotation.angle_between(target_rotation);
        if angle_diff < 0.001 {
            continue;
        }

        // 状態別旋回速度（M-1 修正）。
        // Idle/移動中は緩やかに、テレグラフ/攻撃中は素早く照準、
        // Stagger/Recover は不要な急旋転を避ける。
        let turn_speed = match behavior.state {
            DragonBehaviorState::Telegraph(_) | DragonBehaviorState::Attack(_) => {
                behavior.profile.turn_speed_combat
            }
            DragonBehaviorState::Stagger | DragonBehaviorState::Recover => {
                behavior.profile.turn_speed_recover
            }
            _ => behavior.profile.turn_speed,
        };

        let t = (dt * turn_speed / angle_diff).clamp(0.0, 1.0);
        transform.rotation = transform.rotation.slerp(target_rotation, t);
    }
}

#[cfg(test)]
mod ground_clearance_tests {
    use super::*;

    #[test]
    fn animated_mesh_bounds_are_lifted_above_the_floor_and_never_lowered() {
        let first_target = required_dragon_ground_lift(-0.2, 0.0, 0.0, 0.0);
        assert!((-0.2 + first_target - DRAGON_GROUND_MARGIN).abs() < 1e-5);

        let recovered_target =
            required_dragon_ground_lift(DRAGON_GROUND_MARGIN, 0.0, first_target, first_target);
        assert_eq!(recovered_target, first_target);
    }
}
