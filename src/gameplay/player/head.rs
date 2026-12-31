//! 頭部(head.glb)の装着・自動位置合わせ・髪の揺れ
//!
//! head.glb は Blender のワールド座標を持つフラットなノード群として
//! エクスポートされているため、Head ボーンへそのまま取り付けると
//! 首から大きく浮いて見える。`align_attached_head` が読み込み完了後に
//! 髪を除くメッシュの中で最も下にあるメッシュ（＝首）の AABB 下面を
//! 「首の付け根」とみなし、panime.glb の Neck ボーン位置へ合わせる。
//! Neck ボーンが見つからない場合は頭ボーン基準の従来位置へ退避する。
//!
//! 髪・ポニテ（ノード名が `NURBSパス` で始まるメッシュオブジェクト）は
//! `update_head_sway` が「親空間での回転ばね」として駆動する。
//! 駆動源はプレイヤーの移動加速度と頭ボーンの角速度で、
//! 加速方向と逆へ・首の回転に遅れて追従する二次モーションになる。

use bevy::camera::primitives::Aabb;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use avian3d::prelude::LinearVelocity;

use crate::gameplay::constants::PLAYER_HAIR_SWAY;
use crate::gameplay::{GameplayEntity, PauseMenuState, Player, WorldAssetRoot};

const HEAD_GLB: &str = "3d/player/head.glb";
const HEAD_BONE_NAME: &str = "Head";
const NECK_BONE_NAME: &str = "Neck";

/// Neck ボーンが見つからない場合のフォールバック:
/// head.glb コンテンツ中心を頭ボーンから上へ置く量 [m]。
const HEAD_ATTACH_CENTER_LIFT: f32 = 0.10;
/// フォールバック時にコンテンツ中心を進行方向へ出す量 [m]。
const HEAD_ATTACH_CENTER_FORWARD: f32 = 0.02;
/// 首合わせ時の微調整: Neck ボーンからの上方向オフセット [m]。
const HEAD_NECK_ALIGN_UP: f32 = 0.0;
/// 首合わせ時の微調整: Neck ボーンからの進行方向オフセット [m]。
const HEAD_NECK_ALIGN_FORWARD: f32 = 0.0;
/// AABB が現れない場合に位置合わせを諦めるまでのフレーム数。
const HEAD_ALIGN_MAX_TRIES: u32 = 600;

// ---- 髪の揺れパラメータ ----
/// 移動速度 [m/s] あたりの定常トレイル角ゲイン [rad/(m/s)]。
/// 等速移動中も髪が進行方向と逆へ流れ続けるための項。
const HAIR_VEL_GAIN: f32 = 0.055;
/// 移動加速度 [m/s^2] あたりの傾き角ゲイン [rad/(m/s^2)]。
/// 加速・旋回の瞬間に髪が遅れて振れるための項。
const HAIR_ACCEL_GAIN: f32 = 0.06;
/// 傾き角の上限 [rad]（約23度）。
const HAIR_MAX_TILT_RAD: f32 = 0.40;
/// 待機時の微振動（なびき）の角度振幅 [rad]。
const HAIR_FLUTTER_AMP: f32 = 0.018;
/// 頭ボーン角速度 [rad/s] を揺れ角へ換算する遅れ時間 [s]。
/// 大きいほど首の回転に対して髪が遅れて残る。
const HAIR_HEAD_LAG_SECS: f32 = 0.14;
/// ばねの剛性（個体差ジッターを乗算）。
const HAIR_STIFFNESS: f32 = 16.0;
/// ばねの減衰。
const HAIR_DAMPING: f32 = 5.0;
/// ばね定数が発散しないための dt 上限 [s]。
const HAIR_MAX_DT: f32 = 0.05;
/// 速度平滑化の時定数 [s]。LinearVelocity が物理ステップ(50Hz)で
/// 階段状に更新されるため、EMA で連続化してから加速度を取る。
const HAIR_VEL_SMOOTH_SECS: f32 = 0.08;

#[derive(Component)]
pub struct AttachedHead;

/// 位置合わせ済みマーカー。付いたら二度と触らない。
#[derive(Component)]
pub struct HeadAligned;

/// 位置合わせの試行回数。Aabb 計算を諦めるタイムアウト用。
#[derive(Component, Default)]
pub struct HeadAlignTries(pub u32);

#[derive(Component)]
pub struct HeadSway {
    pub rest_rotation: Quat,
    pub initialized: bool,
    /// 親空間での現在の揺れ回転ベクトル（ラジアン）。
    pub offset: Vec3,
    pub velocity: Vec3,
    /// 個体差を出す係数（0.75〜1.25）。名前ハッシュ由来で固定。
    pub jitter: f32,
    /// 微振動の位相 [rad]。ノードごとにずらして同位相の揺れを防ぐ。
    pub phase: f32,
}

/// フレーム間の速度・頭ボーン姿勢を保持するシングルトン状態。
#[derive(Resource, Default)]
pub struct HairSwayMemory {
    prev_player: Option<Entity>,
    /// EMA 平滑化したプレイヤー速度（ワールド空間）。
    smooth_vel: Option<Vec3>,
    /// 前フレームの平滑化速度。加速度推定に使う。
    prev_smooth_vel: Option<Vec3>,
    prev_bone_rot: Option<Quat>,
}

/// 髪・ポニテ判定: Blender で箱の配下にあったオブジェクトは GLB では
/// `NURBSパス` プレフィックスのフラットなルートノードに展開されている。
fn is_hair_node_name(name: &str) -> bool {
    name.starts_with("NURBSパス")
}

fn find_named_descendants(
    roots: &[Entity],
    wanted_name: &str,
    children_query: &Query<&Children>,
    name_query: &Query<&Name>,
) -> Vec<Entity> {
    let mut stack = roots.to_vec();
    let mut matches = Vec::new();
    while let Some(entity) = stack.pop() {
        if let Ok(name) = name_query.get(entity) {
            if name.as_str() == wanted_name {
                matches.push(entity);
            }
        }
        if let Ok(children) = children_query.get(entity) {
            for child in children.iter() {
                stack.push(child);
            }
        }
    }
    matches
}

fn collect_descendants(entity: Entity, children_query: &Query<&Children>, out: &mut Vec<Entity>) {
    let Ok(children) = children_query.get(entity) else { return; };
    for child in children.iter() {
        out.push(child);
        collect_descendants(child, children_query, out);
    }
}

/// panime.glb の Head ボーンへ head.glb を取り付ける。
pub fn attach_head_to_player(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    players: Query<(Entity, &Children), With<Player>>,
    children_query: Query<&Children>,
    name_query: Query<&Name>,
    attached: Query<(), With<AttachedHead>>,
) {
    for (player, player_children) in &players {
        let roots: Vec<Entity> = player_children.iter().collect();
        let heads = find_named_descendants(&roots, HEAD_BONE_NAME, &children_query, &name_query);
        let [head_bone] = heads.as_slice() else {
            continue;
        };
        if attached.get(*head_bone).is_ok() {
            continue;
        }
        // すでに head.glb が付いているか確認
        let mut already = false;
        if let Ok(children) = children_query.get(*head_bone) {
            for child in children.iter() {
                if attached.get(child).is_ok() { already = true; break; }
            }
        }
        if already { continue; }

        commands.entity(*head_bone).with_children(|parent| {
            parent.spawn((
                GameplayEntity,
                AttachedHead,
                HeadAlignTries::default(),
                Name::new("AttachedHead"),
                Transform::default(),
                Visibility::default(),
                WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(HEAD_GLB))),
            ));
        });
        info!("[Head] attached head.glb to player {:?} head bone {:?}", player, head_bone);
    }
}

/// AttachedHead ローカル空間でのコンテンツ AABB を返す。
/// Aabb はメッシュローカル、GlobalTransform はワールドなので、
/// AttachedHead の逆変換で「取り付け直後のローカル空間」に写す。
fn attached_space_bounds(
    attached_global: &GlobalTransform,
    descendants: &[Entity],
    aabb_query: &Query<&Aabb>,
    global_query: &Query<&GlobalTransform>,
) -> Option<(Vec3, Vec3)> {
    let inv = attached_global.affine().inverse();
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    let mut found = false;
    for &entity in descendants {
        let (Ok(aabb), Ok(global)) = (aabb_query.get(entity), global_query.get(entity)) else {
            continue;
        };
        let rel = inv * global.affine();
        let center = Vec3::from(rel.transform_point3a(aabb.center));
        let half = Vec3::from(rel.matrix3.abs() * aabb.half_extents);
        min = min.min(center - half);
        max = max.max(center + half);
        found = true;
    }
    found.then_some((min, max))
}

/// AttachedHead ローカル空間での「首の付け根」候補を返す。
/// 髪を除くメッシュのうちワールドで最も下にあるものの AABB 下面中心を
/// 首の付け根とみなす（head.glb ではメッシュ.007 の下端が首に相当）。
fn neck_anchor_local(
    attached_global: &GlobalTransform,
    descendants: &[Entity],
    aabb_query: &Query<&Aabb>,
    global_query: &Query<&GlobalTransform>,
) -> Option<Vec3> {
    let inv = attached_global.affine().inverse();
    let mut best: Option<(f32, Vec3)> = None;
    for &entity in descendants {
        let (Ok(aabb), Ok(global)) = (aabb_query.get(entity), global_query.get(entity)) else {
            continue;
        };
        // ワールド空間での AABB 中心と半高から下面中心を推定する。
        let center_w = Vec3::from(global.affine().transform_point3a(aabb.center));
        let half_y_w = (global.affine().matrix3.abs() * aabb.half_extents).y;
        let bottom_y_w = center_w.y - half_y_w;
        let bottom_w = Vec3::new(center_w.x, bottom_y_w, center_w.z);
        let local = Vec3::from(inv.transform_point3a(Vec3A::from(bottom_w)));
        if best.is_none_or(|(y, _)| bottom_y_w < y) {
            best = Some((bottom_y_w, local));
        }
    }
    best.map(|(_, p)| p)
}

/// head.glb の首を panime.glb の Neck ボーンへ一度だけ合わせる。
/// GLB のノード translation は Blender ワールド座標のままなので、
/// この補正が無いと頭が首から浮く。
pub fn align_attached_head(
    mut commands: Commands,
    players: Query<(Entity, &Children, &GlobalTransform), With<Player>>,
    mut attached: Query<
        (Entity, &ChildOf, &GlobalTransform, &mut HeadAlignTries),
        (With<AttachedHead>, Without<HeadAligned>),
    >,
    children_query: Query<&Children>,
    name_query: Query<&Name>,
    aabb_query: Query<&Aabb>,
    global_query: Query<&GlobalTransform>,
    mut transforms: Query<&mut Transform>,
) {
    let Ok((_, player_children, player_global)) = players.single() else {
        return;
    };
    let player_rot = player_global.rotation();
    // キャラクターの正面（-Z 基準、水平成分のみ）。
    let forward = player_rot * Vec3::NEG_Z;
    let forward = Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();

    // panime.glb の Neck ボーン（首の付け根）のワールド位置。
    let roots: Vec<Entity> = player_children.iter().collect();
    let neck_pos = find_named_descendants(&roots, NECK_BONE_NAME, &children_query, &name_query)
        .first()
        .and_then(|&e| global_query.get(e).ok())
        .map(|g| g.translation());

    for (entity, child_of, attached_global, mut tries) in attached.iter_mut() {
        tries.0 += 1;
        if tries.0 > HEAD_ALIGN_MAX_TRIES {
            warn!("[Head] align timeout: Aabb not ready for {:?}", entity);
            commands.entity(entity).insert(HeadAligned);
            continue;
        }
        let mut descendants = Vec::new();
        collect_descendants(entity, &children_query, &mut descendants);
        // 髪（揺れ対象）は頭の位置決めに含めない。
        let head_descendants: Vec<Entity> = descendants
            .into_iter()
            .filter(|&e| {
                name_query
                    .get(e)
                    .is_ok_and(|n| !is_hair_node_name(n.as_str()))
            })
            .collect();
        let Some((min, max)) =
            attached_space_bounds(attached_global, &head_descendants, &aabb_query, &global_query)
        else {
            continue;
        };
        let content_center = (min + max) * 0.5;
        let anchor = neck_anchor_local(
            attached_global,
            &head_descendants,
            &aabb_query,
            &global_query,
        )
        .unwrap_or(content_center);

        // 頭ボーン（AttachedHead の親）のワールド姿勢。
        let bone_entity = child_of.parent();
        let Ok(bone_global) = global_query.get(bone_entity) else {
            continue;
        };
        let bone_pos = bone_global.translation();
        // 目標点: Neck ボーンがあればそこへ首の付け根を合わせ、
        // 無ければ頭ボーン基準の従来位置へコンテンツ中心を合わせる。
        let desired_world = match neck_pos {
            Some(neck) => {
                neck + Vec3::Y * HEAD_NECK_ALIGN_UP + forward * HEAD_NECK_ALIGN_FORWARD
            }
            None => {
                bone_pos
                    + Vec3::Y * HEAD_ATTACH_CENTER_LIFT
                    + forward * HEAD_ATTACH_CENTER_FORWARD
            }
        };
        // 目標点を頭ボーンのローカル空間へ戻す。
        // AttachedHead のローカル空間は（回転IDENTITYのままなら）
        // 頭ボーン空間と一致する。
        let desired_local = Vec3::from(
            bone_global
                .affine()
                .inverse()
                .transform_point3a(Vec3A::from(desired_world)),
        );
        let Ok(mut tf) = transforms.get_mut(entity) else {
            continue;
        };
        tf.translation = desired_local - anchor;
        commands.entity(entity).insert(HeadAligned);
        info!(
            "[Head] aligned head.glb: anchor={:?} -> local_t={:?} (neck={:?})",
            anchor, tf.translation, neck_pos
        );
    }
}

#[derive(Component)]
pub struct HeadSwayConfigured;

/// head.glb 配下の髪・ポニテ（NURBSパス系メッシュ）へ揺れを設定する。
/// Blender で箱の配下にあったオブジェクトは GLB ではフラットな
/// ルートノードに展開されているため、名前のプレフィックスで判定する。
pub fn setup_head_sway_nodes(
    mut commands: Commands,
    head_roots: Query<Entity, With<AttachedHead>>,
    children_query: Query<&Children>,
    name_query: Query<&Name>,
    mesh_query: Query<(), With<Mesh3d>>,
    configured: Query<(), With<HeadSwayConfigured>>,
) {
    for root in &head_roots {
        let mut descendants = Vec::new();
        collect_descendants(root, &children_query, &mut descendants);
        for entity in descendants {
            if configured.get(entity).is_ok() { continue; }
            // メッシュを持たない空ノード（NURBSパス.004 など）は対象外。
            if mesh_query.get(entity).is_err() { continue; }
            let Ok(name) = name_query.get(entity) else { continue; };
            let name = name.as_str();
            if !is_hair_node_name(name) { continue; }
            // 名前ハッシュで個体差を持たせる（0.75〜1.25）。
            let hash: u32 = name.bytes().fold(0, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
            let jitter = 0.75 + (hash % 1000) as f32 / 1000.0 * 0.5;
            let phase = (hash % 6283) as f32 / 1000.0;
            commands.entity(entity).insert((
                HeadSway {
                    rest_rotation: Quat::IDENTITY,
                    initialized: false,
                    offset: Vec3::ZERO,
                    velocity: Vec3::ZERO,
                    jitter,
                    phase,
                },
                HeadSwayConfigured,
            ));
            debug!("[Head] sway node configured: {}", name);
        }
    }
}

/// 髪の揺れを更新する。
///
/// 各ノードの親空間で「移動加速度と逆方向への傾き + 頭ボーン角速度への
/// 遅れ」を目標回転ベクトルとし、剛性・減衰付きのばねで追従させる。
/// 回転は `offset * rest_rotation` の順で掛けるため、
/// 揺れ軸は親（頭ボーン）空間の軸として解釈される。
pub fn update_head_sway(
    time: Res<Time>,
    pause: Res<PauseMenuState>,
    mut memory: ResMut<HairSwayMemory>,
    players: Query<(Entity, &LinearVelocity), With<Player>>,
    attached: Query<&ChildOf, With<AttachedHead>>,
    global_query: Query<&GlobalTransform>,
    mut nodes: Query<(&mut Transform, &mut HeadSway, &ChildOf)>,
) {
    if pause.open || !PLAYER_HAIR_SWAY {
        return;
    }
    let dt = time.delta_secs().min(HAIR_MAX_DT);
    if dt <= 0.0 {
        return;
    }
    let Some((player_entity, vel)) = players.iter().next() else { return; };

    // プレイヤーが変わったら履歴をリセット。
    if memory.prev_player != Some(player_entity) {
        *memory = HairSwayMemory {
            prev_player: Some(player_entity),
            ..default()
        };
    }

    // LinearVelocity は物理ステップ(50Hz)で階段状に更新されるため、
    // EMA で平滑化してから加速度を推定する（生の差分だと
    // 加速度がスパイク状になり揺れがガタつく）。
    let vel_now = vel.0;
    let smooth_k = (dt / HAIR_VEL_SMOOTH_SECS).min(1.0);
    let smooth_vel = memory
        .smooth_vel
        .map(|sv| sv + (vel_now - sv) * smooth_k)
        .unwrap_or(vel_now);
    memory.smooth_vel = Some(smooth_vel);
    // 移動加速度（ワールド空間）。
    let accel = match memory.prev_smooth_vel {
        Some(prev) => (smooth_vel - prev) / dt,
        None => Vec3::ZERO,
    };
    memory.prev_smooth_vel = Some(smooth_vel);

    // 頭ボーン（AttachedHead の親）の角速度（ワールド空間の回転ベクトル/秒）。
    let mut bone_angvel = Vec3::ZERO;
    if let Some(child_of) = attached.iter().next() {
        let bone_entity = child_of.parent();
        if let Ok(bone_global) = global_query.get(bone_entity) {
            let rot = bone_global.rotation();
            if let Some(prev) = memory.prev_bone_rot {
                let delta = rot * prev.inverse();
                bone_angvel = delta.to_scaled_axis() / dt;
            }
            memory.prev_bone_rot = Some(rot);
        }
    }

    for (mut tf, mut sway, child_of) in &mut nodes {
        if !sway.initialized {
            sway.rest_rotation = tf.rotation;
            sway.initialized = true;
            continue;
        }
        let Ok(parent_global) = global_query.get(child_of.parent()) else {
            continue;
        };
        // ワールドの速度・加速度・角速度を親空間へ変換。
        let inv_rot = parent_global.rotation().inverse();
        let up = inv_rot * Vec3::Y;
        let vel_local = inv_rot * smooth_vel;
        let accel_local = inv_rot * accel;
        let angvel_local = inv_rot * bone_angvel;

        // 水平成分（親空間の "up" 直交面への射影）。
        let vel_tangent = vel_local - up * vel_local.dot(up);
        let accel_tangent = accel_local - up * accel_local.dot(up);
        let vel_len = vel_tangent.length();
        let accel_len = accel_tangent.length();

        // 目標回転ベクトル:
        // - 速度と同方向の軸で逆側へ倒す定常トレイル（等速でも流れる）
        // - 加速度と逆方向への傾き（加速・旋回で遅れて振れる）
        // - 頭ボーン角速度の遅れ分（首が回っても髪は慣性で残る）
        // - ノード別位相の微振動（待機中の自然な揺らぎ）
        let mut target = -angvel_local * HAIR_HEAD_LAG_SECS;
        if vel_len > 1e-4 {
            let axis = up.cross(vel_tangent / vel_len);
            target += axis * (vel_len * HAIR_VEL_GAIN).min(HAIR_MAX_TILT_RAD);
        }
        if accel_len > 1e-4 {
            let axis = up.cross(accel_tangent / accel_len);
            target += axis * (accel_len * HAIR_ACCEL_GAIN).min(HAIR_MAX_TILT_RAD);
        }
        let t = time.elapsed_secs();
        target += Vec3::new(
            (t * 1.9 + sway.phase).sin(),
            (t * 2.3 + sway.phase * 1.7).sin() * 0.6,
            (t * 1.4 + sway.phase * 2.3).cos(),
        ) * HAIR_FLUTTER_AMP;

        // ばね積分（semi-implicit Euler）。
        let stiffness = HAIR_STIFFNESS * sway.jitter;
        let spring_acc = (target - sway.offset) * stiffness - sway.velocity * HAIR_DAMPING;
        sway.velocity += spring_acc * dt;
        let sway_vel = sway.velocity;
        sway.offset += sway_vel * dt;

        // 角度クランプ。
        let max_angle = HAIR_MAX_TILT_RAD * sway.jitter;
        let mag = sway.offset.length();
        if mag > max_angle {
            sway.offset *= max_angle / mag;
        }

        tf.rotation = Quat::from_scaled_axis(sway.offset) * sway.rest_rotation;
    }
}
