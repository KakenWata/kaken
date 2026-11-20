use super::super::*;

use crate::gameplay::PauseMenuState;
use crate::gameplay::constants::{
    MIN_GROUND_NORMAL_Y, PLAYER_COLLIDER_HALF_HEIGHT, PLAYER_GROUND_PROBE_DISTANCE,
};

use super::ground_stick::{
    PLAYER_GROUND_STICK_MAX_VERTICAL_SPEED, is_player_walkable_surface,
    player_ground_ray_origin_with_height, step_up_debug_enabled,
};

// ステップアップ調整用定数。
const PLAYER_STEP_UP_MAX_HEIGHT: f32 = 12.0;
const PLAYER_STEP_UP_MIN_HEIGHT: f32 = 0.01;
const PLAYER_STEP_PROBE_FORWARD: f32 = 0.40;

// 前方壁検出レイの足元からの高さ。低くしすぎると地面の凹凸を
// 壁と誤検出するため、足首〜膝の間あたりに置く。1.4mのような
// 胸の高さだと小さな段差の上をレイが通り過ぎて検出できない。
const PLAYER_STEP_WALL_PROBE_HEIGHT: f32 = 0.30;
// 前方壁検出レイの射程（鉛直プローブより少し先まで）。
const PLAYER_STEP_WALL_PROBE_DISTANCE: f32 = PLAYER_STEP_PROBE_FORWARD + 0.3;
// 鉛直プローブのヒット距離がほぼゼロのものは無視する：
// プローブ原点がすでに固体に埋まっている（例：高い壁に押し込まれた）ため、
// 登れるステップの天面の手前に立っているわけではない。
const PLAYER_STEP_PROBE_MIN_HIT_DISTANCE: f32 = 0.001;
// ステップアップのプローブが失敗した場合（面なし・急すぎ・壁に埋まり）、
// この時間だけプローブを休止する。物理/位置スナップの争いが
// 毎固定フレーム走ってFPSを悪化させるのを防ぐ。
const PLAYER_STEP_UP_FAIL_COOLDOWN_SEC: f32 = 0.3;

// ステップ登りの速度時定数：プレイヤーが目標ステップ高へ
// 鉛直速度で到達するまでの時間（秒）。大きいほど遅く滑らかな登り。
const STEP_CLIMB_TIME_CONSTANT: f32 = 0.15;
// プレイヤーが目標ステップ高との差がこの高さ以内になったら、
// 登りは完了とみなし安定化を開始する。
const STEP_CLIMB_HEIGHT_TOLERANCE: f32 = 10.0; //0.02;

fn step_up_target_y(feet_y: f32, surface_y: f32, half_height: f32) -> Option<f32> {
    let rise = surface_y - feet_y;
    (PLAYER_STEP_UP_MIN_HEIGHT..=PLAYER_STEP_UP_MAX_HEIGHT)
        .contains(&rise)
        .then_some(surface_y + half_height)
}

pub(in crate::gameplay) fn step_up_small_obstacles(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut players: ParamSet<(
        Query<
            (
                Entity,
                &mut Position,
                &mut Transform,
                &mut LinearVelocity,
                Option<&crate::gameplay::scene::PlayerColliderInitialized>,
                Option<&PlayerMoveIntent>,
            ),
            With<Player>,
        >,
        SpatialQuery,
    )>,
    names: Query<&Name>,
    // 全プレイヤーで共有（プレイヤーは1人のみ）。登れない壁に
    // 押し付けられ続けた時にステップアップのプローブを休止する
    // クールダウン。毎固定フレームでレイキャストと位置スナップを
    // 繰り返さないようにする。
    mut step_up_fail_cooldown: Local<f32>,
) {
    if pause_menu.open {
        return;
    }

    let delta_secs = time.delta_secs();

    // 登れるステップが見つからないまま失敗し続ける間（例：高い壁に
    // 向かって歩いている）はプローブを休止する。何も変わらないのに
    // 毎固定フレームでプローブするのは無駄であり、壁の中へ
    // スナップすると物理エンジンが押し返し、FPS悪化の原因になった。
    if *step_up_fail_cooldown > 0.0 {
        *step_up_fail_cooldown = (*step_up_fail_cooldown - delta_secs).max(0.0);
        if step_up_debug_enabled() {
            info!(
                "[StepUp] cooldown active, remaining={:.3}s",
                *step_up_fail_cooldown
            );
        }
        return;
    }

    let player_states = players
        .p0()
        .iter()
        .map(
            |(entity, position, _, velocity, collider_info, move_intent)| {
                (
                    entity,
                    position.0,
                    Vec2::new(velocity.x, velocity.z),
                    velocity.y,
                    collider_info.map(|info| info.half_height),
                    move_intent.map(|intent| intent.0),
                )
            },
        )
        .collect::<Vec<_>>();
    let mut step_ups = Vec::new();

    for (
        entity,
        player_position,
        horizontal_velocity,
        vertical_velocity,
        collider_half_height,
        move_intent,
    ) in player_states
    {
        if vertical_velocity > 0.1 || vertical_velocity < -PLAYER_GROUND_STICK_MAX_VERTICAL_SPEED {
            continue;
        }

        // 移動方向は「意図した」入力由来の速度から取る。
        // 壁に押し付けられると物理ソルバーが LinearVelocity を殺すため、
        // 衝突後の速度からは進行方向を復元できず、ステップアップが
        // 永遠に発動しない。
        let intent_direction = move_intent
            .map(|intent| Vec3::new(intent.x, 0.0, intent.y))
            .filter(|v| v.length_squared() > 1e-6);
        let Some(direction) = intent_direction
            .and_then(|v| Dir3::new(v).ok())
            .or_else(|| {
                Dir3::new(Vec3::new(
                    horizontal_velocity.x,
                    0.0,
                    horizontal_velocity.y,
                ))
                .ok()
            })
        else {
            if step_up_debug_enabled() {
                info!(
                    "[StepUp] skip: no movement direction intent={:?} velocity={:?}",
                    move_intent, horizontal_velocity
                );
            }
            continue;
        };

        let half_height = collider_half_height.unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let feet_y = player_position.y - half_height;
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        let ground_origin = player_ground_ray_origin_with_height(player_position, half_height);
        let grounded = ray_debug::cast_ray_predicate(
            &players.p1(),
            ground_origin,
            Dir3::NEG_Y,
            PLAYER_GROUND_PROBE_DISTANCE,
            true,
            &filter,
            &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
        )
        .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y);
        if !grounded {
            continue;
        }

        // 実際に障害物へ水平移動している時だけステップアップする。
        // 静止中に毎フレーム物理エンジンと争うのを防ぐ（FPS悪化の原因だった）。
        // ステップ検出は常に有効 - 速度チェックなし
        // （FPS対策はクールダウンシステムが担当）

        // 1. 胸の高さで前方の壁/段を検出する。
        let chest_y = feet_y + PLAYER_STEP_WALL_PROBE_HEIGHT;
        let chest_origin = Vec3::new(player_position.x, chest_y, player_position.z);
        if step_up_debug_enabled() {
            info!(
                "[StepUp] wall-probe origin=({:.2},{:.2},{:.2}) dir=({:.2},{:.2}) feet_y={:.2}",
                chest_origin.x,
                chest_origin.y,
                chest_origin.z,
                direction.as_vec3().x,
                direction.as_vec3().z,
                feet_y
            );
        }
        let Some(wall_hit) = ray_debug::cast_ray_predicate(
            &players.p1(),
            chest_origin,
            direction,
            PLAYER_STEP_WALL_PROBE_DISTANCE,
            true,
            &filter,
            &|_| true, // 任意のコライダー：壁または段の側面
        ) else {
            if step_up_debug_enabled() {
                info!(
                    "[StepUp] wall-probe: no obstacle ahead within range={:.2}",
                    PLAYER_STEP_WALL_PROBE_DISTANCE
                );
            }
            *step_up_fail_cooldown = PLAYER_STEP_UP_FAIL_COOLDOWN_SEC;
            continue;
        };

        if step_up_debug_enabled() {
            info!(
                "[StepUp] wall-probe hit: distance={:.4} wall_point=({:.2},{:.2},{:.2})",
                wall_hit.distance,
                chest_origin.x + direction.as_vec3().x * wall_hit.distance,
                chest_origin.y,
                chest_origin.z + direction.as_vec3().z * wall_hit.distance,
            );
        }

        // 2. ヒット地点から上向きにレイを飛ばし、乗れるステップの天面を探す。
        let wall_point = chest_origin + direction.as_vec3() * wall_hit.distance;
        let ceiling_origin = wall_point + Vec3::Y * 0.05;
        let Some(ceiling_hit) = ray_debug::cast_ray_predicate(
            &players.p1(),
            ceiling_origin,
            Dir3::Y,
            PLAYER_STEP_UP_MAX_HEIGHT + 0.5,
            true,
            &filter,
            &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
        ) else {
            if step_up_debug_enabled() {
                info!(
                    "[StepUp] ceiling-probe: no walkable surface above wall hit within range={:.2}",
                    PLAYER_STEP_UP_MAX_HEIGHT + 0.5
                );
            }
            *step_up_fail_cooldown = PLAYER_STEP_UP_FAIL_COOLDOWN_SEC;
            continue;
        };

        if step_up_debug_enabled() {
            info!(
                "[StepUp] ceiling-probe hit: distance={:.4} surface_y={:.2}",
                ceiling_hit.distance,
                ceiling_origin.y + ceiling_hit.distance
            );
        }

        // 3. ステップの高さを検証し、受理/拒否する。
        let surface_y = ceiling_origin.y + ceiling_hit.distance;
        let rise = surface_y - feet_y;
        if step_up_debug_enabled() {
            info!(
                "[StepUp] surface_y={:.2} feet_y={:.2} rise={:.3} range=[{:.2},{:.2}]",
                surface_y, feet_y, rise, PLAYER_STEP_UP_MIN_HEIGHT, PLAYER_STEP_UP_MAX_HEIGHT
            );
        }
        if let Some(target_y) = step_up_target_y(feet_y, surface_y, half_height) {
            if step_up_debug_enabled() {
                info!(
                    "[StepUp] ACCEPT step_up target_y={:.2} current_y={:.2}",
                    target_y, player_position.y
                );
            }
            step_ups.push((entity, target_y));
            *step_up_fail_cooldown = 0.0;
        } else {
            if step_up_debug_enabled() {
                info!("[StepUp] reject: rise={:.3} out of range", rise);
            }
            *step_up_fail_cooldown = PLAYER_STEP_UP_FAIL_COOLDOWN_SEC;
        }
    }

    for (entity, target_y) in step_ups {
        if let Ok((
            _,
            mut position,
            mut transform,
            mut velocity,
            _,
            _,
        )) = players.p0().get_mut(entity)
        {
            let delta_y = (target_y - position.0.y).max(0.0);
            if delta_y <= STEP_CLIMB_HEIGHT_TOLERANCE {
                position.0.y = target_y;
                transform.translation.y = target_y;
                velocity.y = 0.0;
            } else {
                let climb_vel = delta_y / STEP_CLIMB_TIME_CONSTANT;
                let max_vel = STEP_CLIMB_HEIGHT_TOLERANCE / STEP_CLIMB_TIME_CONSTANT * 2.0;
                velocity.y = climb_vel.clamp(-max_vel, max_vel);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_up_system_initializes_without_spatial_query_component_conflicts() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            PhysicsPlugins::default(),
        ))
        .init_asset::<Mesh>()
        .init_resource::<PauseMenuState>()
        .add_systems(Update, step_up_small_obstacles);
        app.world_mut().spawn((
            Player,
            Position::default(),
            Transform::default(),
            LinearVelocity::ZERO,
        ));

        app.update();
    }

    #[test]
    fn step_up_accepts_only_small_positive_walkable_rises() {
        assert_eq!(step_up_target_y(0.0, 0.0, 0.5), None);
        assert_eq!(step_up_target_y(0.0, -0.02, 0.5), None);
        assert_eq!(step_up_target_y(0.0, 0.1, 0.5), Some(0.6));
        assert_eq!(
            step_up_target_y(0.0, PLAYER_STEP_UP_MAX_HEIGHT + 0.01, 0.5),
            None
        );
    }

    #[test]
    fn step_up_boundary_rises_are_handled_strictly() {
        // 最小高さちょうど -> 受理
        assert_eq!(
            step_up_target_y(0.0, PLAYER_STEP_UP_MIN_HEIGHT, 0.5),
            Some(0.5 + PLAYER_STEP_UP_MIN_HEIGHT)
        );
        // 最大高さちょうど -> 受理
        assert_eq!(
            step_up_target_y(0.0, PLAYER_STEP_UP_MAX_HEIGHT, 0.5),
            Some(0.5 + PLAYER_STEP_UP_MAX_HEIGHT)
        );
        // 最小をわずかに下回る -> 拒否
        assert_eq!(step_up_target_y(0.0, 0.005, 0.5), None);
        // 最大をわずかに超える -> 拒否
        assert_eq!(
            step_up_target_y(0.0, PLAYER_STEP_UP_MAX_HEIGHT + 0.001, 0.5),
            None
        );
        // 負の上昇 -> 拒否
        assert_eq!(step_up_target_y(0.0, -0.1, 0.5), None);
        // 上昇ゼロ -> 拒否
        assert_eq!(step_up_target_y(0.0, 0.0, 0.5), None);
    }

    #[test]
    fn step_up_probe_math_examples() {
        let feet_y = -8.805;
        let half_height = 0.546;

        // 2.0mのステップ上昇：面は-6.805、プローブは足元+最大高さ
        let probe_origin_y = feet_y + PLAYER_STEP_UP_MAX_HEIGHT; // -6.305
        let surface_y = -6.805;
        let hit_distance = probe_origin_y - surface_y; // 0.5
        let computed_surface = probe_origin_y - hit_distance;
        assert!((computed_surface - surface_y).abs() < 0.0001);

        let rise = computed_surface - feet_y; // 2.0
        assert!((rise - 2.0).abs() < 0.0001);
        assert!(step_up_target_y(feet_y, computed_surface, half_height).is_some());

        // 2.5mのステップ上昇（最大）：受理されるはず
        let surface_y_max = feet_y + PLAYER_STEP_UP_MAX_HEIGHT; // -6.305
        let hit_distance_max = probe_origin_y - surface_y_max; // 0.0
        // hit_distance が ~0.0 でも現在は許可される（最小ヒット距離 = 0.001）
        assert!(
            hit_distance_max < PLAYER_STEP_PROBE_MIN_HIT_DISTANCE
                || hit_distance_max.abs() < f32::EPSILON
        );
        let computed_surface_max = probe_origin_y - hit_distance_max;
        assert!(step_up_target_y(feet_y, computed_surface_max, half_height).is_some());

        // 2.6mのステップ上昇（最大超過）：拒否される
        let surface_y_over = feet_y + PLAYER_STEP_UP_MAX_HEIGHT + 0.1;
        assert!(step_up_target_y(feet_y, surface_y_over, half_height).is_none());
    }
}
