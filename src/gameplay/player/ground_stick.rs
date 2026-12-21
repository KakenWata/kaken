use super::super::*;

use crate::gameplay::PauseMenuState;
use crate::gameplay::constants::{
    MIN_GROUND_NORMAL_Y, PLAYER_COLLIDER_HALF_HEIGHT, PLAYER_GROUND_PROBE_DISTANCE,
    PLAYER_GROUND_PROBE_START,
};
use crate::gameplay::map::is_floor;

use super::walking_bob_test::WalkingBobTest;

// 接地維持の調整用定数。
const PLAYER_GROUND_STICK_RAY_START: f32 = 0.1;
const PLAYER_GROUND_STICK_MAX_GAP: f32 = 0.3;
const PLAYER_GROUND_STICK_MAX_PENETRATION: f32 = 0.02;
pub(crate) const PLAYER_GROUND_STICK_MAX_VERTICAL_SPEED: f32 = 1.5;
const PLAYER_GROUND_STICK_MIN_NORMAL_Y: f32 = 0.995;
const PLAYER_GROUND_STICK_TARGET_CLEARANCE: f32 = 0.0;
const PLAYER_GROUND_HEIGHT_CORRECTION_DEADZONE: f32 = 0.01;
/// スナップ補正の上限。これを超える差分はダッシュ中の足元ノイズ等の
/// 大きな段差とみなし、接地スナップではなく落下・段差処理に任せる。
const PLAYER_GROUND_HEIGHT_CORRECTION_MAX: f32 = 0.3;
const PLAYER_GROUND_STABILIZE_FAIL_COOLDOWN_SEC: f32 = 0.3;
const PLAYER_FALL_RECOVERY_DISTANCE: f32 = 6.0;
const PLAYER_CHECKPOINT_MAX_DROP: f32 = 2.0;

/// 浮島（闘技場・マップの島々）の最下面Y座標。
/// マップの床メッシュから `map::proximity` が集計し、
/// ドラゴン出現時にアリーナboundsで上書きされる
/// （`scene::spawn_dragon_after_elevator_arrival`）。
/// `Some(y)` のとき、プレイヤーがこのYを下回ったら落下とみなし即リカバリする
/// （島の端から落ちた場合に島の下まで落下するのを防ぐkill plane）。
/// 未設定（テストアリーナ・フォールバック地点・マップ未読込）では None。
#[derive(Resource, Debug, Default, Clone, Copy)]
pub(crate) struct IslandKillPlane(pub(crate) Option<f32>);

#[derive(Component)]
pub(crate) struct PlayerRecoveryCheckpoint {
    pub(crate) position: Vec3,
}

pub(crate) fn is_player_walkable_surface(name: &Name) -> bool {
    let n = name.as_str();
    // 明示的に乗れない床（決して上に乗るべきでないもの）。
    if n == "goal" || n.contains("grass_card") || n == "elevator_wall" || n.contains("elevator") {
        return false;
    }
    // マップの床とエレベーターの移動床は乗れる。
    if is_floor(name) || n == "ElevatorTransport" {
        return true;
    }
    // それ以外はすべて、ステップアップのために乗れる床として扱う：
    // 柱・ブロック・土・石・不明な形状。乗れない面は
    // 衝突時に物理エンジンが拒否する。
    true
}

pub(crate) fn player_ground_ray_origin_with_height(position: Vec3, half_height: f32) -> Vec3 {
    position - Vec3::Y * (half_height - PLAYER_GROUND_PROBE_START)
}

fn should_snap_player_height(current_y: f32, target_y: f32) -> bool {
    let diff = (target_y - current_y).abs();
    (PLAYER_GROUND_HEIGHT_CORRECTION_DEADZONE..=PLAYER_GROUND_HEIGHT_CORRECTION_MAX)
        .contains(&diff)
}

fn should_stabilize_grounded_vertical_velocity(
    vertical_velocity: f32,
    ground_gap: f32,
    ground_normal_y: f32,
) -> bool {
    vertical_velocity.abs() <= PLAYER_GROUND_STICK_MAX_VERTICAL_SPEED
        && (-PLAYER_GROUND_STICK_MAX_PENETRATION..=PLAYER_GROUND_STICK_MAX_GAP)
            .contains(&ground_gap)
        && ground_normal_y >= PLAYER_GROUND_STICK_MIN_NORMAL_Y
}

pub(crate) fn step_up_debug_enabled() -> bool {
    crate::gameplay::debug_flags::step_up_log_enabled()
}

pub(in crate::gameplay) fn stabilize_grounded_vertical_motion(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut walking_test: Option<ResMut<WalkingBobTest>>,
    mut players: ParamSet<(
        Query<
            (
                Entity,
                &mut Position,
                &mut Transform,
                &mut LinearVelocity,
                Option<&crate::gameplay::scene::PlayerColliderInitialized>,
                Option<&PlayerStepClimb>,
            ),
            With<Player>,
        >,
        SpatialQuery,
    )>,
    names: Query<&Name>,
    // 有効な床が見つからない場合（壁に押し込まれた等）のクールダウン。
    // 物理エンジンとの位置スナップの奪い合いが毎フレーム起きるのを防ぐ。
    mut stabilize_fail_cooldown: Local<f32>,
) {
    if pause_menu.open {
        return;
    }

    let delta_secs = time.delta_secs();

    // 有効な床が見つからない間（壁に押し込まれた等）は安定化から退く。
    // 毎フレームの位置スナップが物理エンジンと争い、FPSを悪化させるのを防ぐ。
    if *stabilize_fail_cooldown > 0.0 {
        *stabilize_fail_cooldown = (*stabilize_fail_cooldown - delta_secs).max(0.0);
        return;
    }

    let player_states = players
        .p0()
        .iter()
        .map(|(entity, position, _, velocity, collider_info, climb)| {
            (
                entity,
                position.0,
                velocity.y,
                collider_info.map(|info| info.half_height),
                climb.is_some(),
            )
        })
        .collect::<Vec<_>>();
    let mut corrections = Vec::new();

    for (entity, player_position, vertical_velocity, collider_half_height, climbing) in
        player_states
    {
        // ステップ登り中や上昇中は接地スナップで登りを打ち消さない。
        if climbing || vertical_velocity > 0.1 {
            continue;
        }
        let half_height = collider_half_height.unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let ray_origin = player_position - Vec3::Y * (half_height - PLAYER_GROUND_STICK_RAY_START);
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        let Some(hit) = ray_debug::cast_ray_predicate(
            &players.p1(),
            ray_origin,
            Dir3::NEG_Y,
            PLAYER_GROUND_STICK_RAY_START + PLAYER_GROUND_STICK_MAX_GAP,
            true,
            &filter,
            &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
        ) else {
            // 乗れる床が見つからない（壁に押し込まれた等）。
            // 毎固定フレームで位置スナップして物理エンジンと争うのを
            // 避けるため後退する。
            if step_up_debug_enabled() {
                info!(
                    "[Stabilize] no walkable floor found at ray_origin=({:.2},{:.2},{:.2})",
                    ray_origin.x, ray_origin.y, ray_origin.z
                );
            }
            *stabilize_fail_cooldown = PLAYER_GROUND_STABILIZE_FAIL_COOLDOWN_SEC;
            if let Some(test) = walking_test.as_deref_mut() {
                test.record_ground_stabilizer_probe(None, false);
            }
            continue;
        };
        let ground_gap = hit.distance - PLAYER_GROUND_STICK_RAY_START;
        let should_stabilize = should_stabilize_grounded_vertical_velocity(
            vertical_velocity,
            ground_gap,
            hit.normal.y,
        );
        // 定常時(床あり・スナップ成功)はログを出さない。
        // 毎フレームの info! がフレーム落ちとログ洪水を起こすため、
        // 異常時(should_stabilize=false)のみ記録する。
        if step_up_debug_enabled() && !should_stabilize {
            info!(
                "[Stabilize] floor found but not stabilized: ground_gap={:.3} normal.y={:.2} vertical_vel={:.2}",
                ground_gap, hit.normal.y, vertical_velocity
            );
        }
        if let Some(test) = walking_test.as_deref_mut() {
            test.record_ground_stabilizer_probe(Some(ground_gap), should_stabilize);
        }
        if should_stabilize {
            let floor_y = ray_origin.y - hit.distance;
            let target_y = floor_y + half_height + PLAYER_GROUND_STICK_TARGET_CLEARANCE;
            let stable_y = if should_snap_player_height(player_position.y, target_y) {
                target_y
            } else {
                player_position.y
            };
            corrections.push((entity, stable_y));
        }
    }

    for (entity, target_y) in corrections {
        if let Ok((_, mut position, mut transform, mut velocity, _, _)) =
            players.p0().get_mut(entity)
        {
            position.0.y = target_y;
            transform.translation.y = target_y;
            velocity.y = 0.0;
        }
    }
}

pub(in crate::gameplay) fn recover_players_from_falls(
    pause_menu: Res<PauseMenuState>,
    island_kill_plane: Option<Res<IslandKillPlane>>,
    mut players: ParamSet<(
        Query<
            (
                Entity,
                &mut Position,
                &mut Transform,
                &mut LinearVelocity,
                &mut PlayerRecoveryCheckpoint,
                Option<&crate::gameplay::scene::PlayerColliderInitialized>,
            ),
            With<Player>,
        >,
        SpatialQuery,
    )>,
    names: Query<&Name>,
) {
    if pause_menu.open {
        return;
    }

    let player_states = players
        .p0()
        .iter()
        .map(|(entity, position, _, _, checkpoint, collider_info)| {
            (
                entity,
                position.0,
                checkpoint.position,
                collider_info.map(|info| info.half_height),
            )
        })
        .collect::<Vec<_>>();
    let mut recoveries = Vec::new();
    let mut checkpoint_updates = Vec::new();

    let island_bottom_y = island_kill_plane.as_ref().and_then(|plane| plane.0);
    for (entity, current_position, checkpoint, collider_half_height) in player_states {
        if should_recover_player_from_fall(current_position, checkpoint, island_bottom_y) {
            recoveries.push((entity, checkpoint));
            continue;
        }

        let half_height = collider_half_height.unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let ray_origin = player_ground_ray_origin_with_height(current_position, half_height);
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        let grounded = ray_debug::cast_ray_predicate(
            &players.p1(),
            ray_origin,
            Dir3::NEG_Y,
            PLAYER_GROUND_PROBE_DISTANCE,
            true,
            &filter,
            &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
        )
        .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y);

        if grounded && current_position.y >= checkpoint.y - PLAYER_CHECKPOINT_MAX_DROP {
            checkpoint_updates.push((entity, current_position));
        }
    }

    for (entity, target) in recoveries {
        if let Ok((_, mut position, mut transform, mut velocity, _, _)) =
            players.p0().get_mut(entity)
        {
            position.0 = target;
            transform.translation = target;
            velocity.x = 0.0;
            velocity.y = 0.0;
            velocity.z = 0.0;
        }
    }

    for (entity, safe_position) in checkpoint_updates {
        if let Ok((_, _, _, _, mut checkpoint, _)) = players.p0().get_mut(entity) {
            checkpoint.position = safe_position;
        }
    }
}

/// ラン開始時にキルプレーンをリセットする。
/// 前ランのアリーナbounds値が残ると、次ランのマップ床メッシュ集計
/// （最小値を取る）で低い値に戻せず誤判定になるため。
pub(in crate::gameplay) fn reset_island_kill_plane(
    mut kill_plane: ResMut<IslandKillPlane>,
) {
    kill_plane.0 = None;
}

fn should_recover_player_from_fall(
    current_position: Vec3,
    checkpoint: Vec3,
    island_bottom_y: Option<f32>,
) -> bool {
    if !current_position.is_finite() {
        return true;
    }
    // 浮島の最下面より下に出たら落下確定（島の裏側へ落ちる前に復帰する）。
    // キルプレーンが分かっている場合は絶対Y座標だけで判定する。
    // チェックポイントからの距離差で判定すると、高さの違う島へ
    // 正当に降りただけで誤って復帰してしまうため使わない。
    if let Some(bottom) = island_bottom_y {
        return current_position.y < bottom;
    }
    // キルプレーン未設定の環境（テストアリーナ等）では従来の距離判定。
    current_position.y < checkpoint.y - PLAYER_FALL_RECOVERY_DISTANCE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grounded_velocity_stabilization_only_suppresses_small_contact_bounces() {
        assert!(should_stabilize_grounded_vertical_velocity(0.8, 0.02, 1.0));
        assert!(!should_stabilize_grounded_vertical_velocity(
            JUMP_SPEED, 0.02, 1.0
        ));
        assert!(!should_stabilize_grounded_vertical_velocity(0.8, 0.31, 1.0));
        assert!(!should_stabilize_grounded_vertical_velocity(0.8, 0.02, 0.9));
    }

    #[test]
    fn grounded_height_deadzone_ignores_dash_scale_surface_noise() {
        assert!(!should_snap_player_height(2.0, 2.405));
        assert!(!should_snap_player_height(2.0, 1.6395));
        assert!(should_snap_player_height(2.0, 2.02));
        assert!(should_snap_player_height(2.0, 1.98));
    }

    #[test]
    fn elevator_and_dragon_island_surfaces_are_walkable_but_the_rim_is_not() {
        assert!(is_player_walkable_surface(&Name::new("ElevatorTransport")));
        assert!(is_player_walkable_surface(&Name::new("Landscape.011")));
        assert!(!is_player_walkable_surface(&Name::new("goal")));
        assert!(!is_player_walkable_surface(&Name::new("elevator")));
        assert!(!is_player_walkable_surface(&Name::new("elevator_wall")));
    }

    #[test]
    fn walkable_surface_names_for_steps_and_elevator() {
        // マップ形状の床
        assert!(is_player_walkable_surface(&Name::new("Landscape.011")));
        assert!(is_player_walkable_surface(&Name::new("ground_grass")));
        assert!(is_player_walkable_surface(&Name::new("geometry_520")));
        assert!(is_player_walkable_surface(&Name::new("geometry_521")));
        // エレベーターの移動床
        assert!(is_player_walkable_surface(&Name::new("ElevatorTransport")));
        // ゴールはステップアップでは乗れない
        assert!(!is_player_walkable_surface(&Name::new("goal")));
        // grass_card は乗れない
        assert!(!is_player_walkable_surface(&Name::new("grass_card.001")));
        // エレベーター本体（シャフト）はステップとして乗れない
        assert!(!is_player_walkable_surface(&Name::new("elevator")));
        assert!(!is_player_walkable_surface(&Name::new("elevator_wall")));
        assert!(is_player_walkable_surface(&Name::new("small_pillar.001")));
        assert!(is_player_walkable_surface(&Name::new("rolling_column.001")));
        assert!(is_player_walkable_surface(&Name::new("random_prop.042")));
    }

    #[test]
    fn fall_recovery_waits_until_the_player_is_well_below_the_checkpoint() {
        let checkpoint = Vec3::new(4.0, 12.0, 7.0);

        assert!(!should_recover_player_from_fall(
            Vec3::new(4.0, 6.1, 7.0),
            checkpoint,
            None,
        ));
        assert!(should_recover_player_from_fall(
            Vec3::new(4.0, 5.9, 7.0),
            checkpoint,
            None,
        ));
        assert!(should_recover_player_from_fall(
            Vec3::new(f32::NAN, 0.0, 0.0),
            checkpoint,
            None,
        ));
    }

    #[test]
    fn island_kill_plane_recovers_once_below_the_island_bottom() {
        // チェックポイントが島の上面にある薄い島を想定:
        // 距離判定の閾値(12-6=6)より高い最下面Y=10をkill planeにする。
        let checkpoint = Vec3::new(4.0, 12.0, 7.0);
        let bottom = Some(10.0);

        // 島の最下面より上では従来の距離判定が効く（10.5 は閾値6より上）。
        assert!(!should_recover_player_from_fall(
            Vec3::new(4.0, 10.5, 7.0),
            checkpoint,
            bottom,
        ));
        // 最下面をわずかに下回った時点で即リカバリ（距離判定より先に効く）。
        assert!(should_recover_player_from_fall(
            Vec3::new(4.0, 9.9, 7.0),
            checkpoint,
            bottom,
        ));
        // kill plane 設定時は距離判定を使わない：
        // チェックポイントより6m以上低くてもキルプレーンより上なら復帰しない
        // （高さの違う島への正当な移動を誤判定しない）。
        assert!(!should_recover_player_from_fall(
            Vec3::new(4.0, 5.0, 7.0),
            Vec3::new(4.0, 12.0, 7.0),
            Some(2.0),
        ));
        // kill plane 未設定なら島の高さに関係なく従来判定のみ。
        assert!(!should_recover_player_from_fall(
            Vec3::new(4.0, 9.9, 7.0),
            checkpoint,
            None,
        ));
    }

    #[test]
    fn falling_player_returns_to_last_safe_position() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            PhysicsPlugins::default(),
        ))
        .init_asset::<Mesh>()
        .init_resource::<PauseMenuState>()
        .add_systems(Update, recover_players_from_falls);
        let checkpoint = Vec3::new(10.0, 8.0, 4.0);
        let entity = app
            .world_mut()
            .spawn((
                Player,
                Position(Vec3::new(2.0, 1.0, 3.0)),
                Transform::from_xyz(2.0, 1.0, 3.0),
                LinearVelocity(Vec3::new(1.0, -2.0, 3.0)),
                PlayerRecoveryCheckpoint {
                    position: checkpoint,
                },
            ))
            .id();

        app.update();

        let world = app.world();
        assert_eq!(world.get::<Position>(entity).unwrap().0, checkpoint);
        assert_eq!(
            world.get::<Transform>(entity).unwrap().translation,
            checkpoint
        );
        assert_eq!(world.get::<LinearVelocity>(entity).unwrap().0, Vec3::ZERO);
    }
}
