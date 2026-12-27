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
// 「小さな段差を乗り越える」処理なので上限は膝〜腰程度に留める。
// これを大きくすると壁の側面を検出して壁の上まで登れてしまう
// （実際に12m設定で壁を永遠に登れてしまうバグがあった）。
const PLAYER_STEP_UP_MAX_HEIGHT: f32 = 0.6;
const PLAYER_STEP_UP_MIN_HEIGHT: f32 = 0.01;
const PLAYER_STEP_PROBE_FORWARD: f32 = 0.40;

// 前方壁検出レイを足元から飛ばす高さの候補。低い段差は胸の高さの
// レイを素通りするため、足首〜膝にかけて複数高さで検出する。
// 最下段は地面すれすれ(1.5cm)に置く：それでもカプセル底面が
// 引っかかる数cmの微小なでこぼこを拾うため。これより低いと
// 平坦な床の自身の接地面を誤検出する。
const PLAYER_STEP_PROBE_HEIGHTS: [f32; 5] = [0.015, 0.04, 0.12, 0.28, 0.55];
// 天面を探す上向きレイの開始オフセット。壁ヒット点ちょうどから
// 始めると丸みを帯びた角で側面を拾うことがあるため、わずかに上げる。
const PLAYER_STEP_CEILING_PROBE_OFFSET: f32 = 0.01;
// 天井プローブが下面(上向きでない面)を飛び越えて再プローブする際の
// 累計上限。島の縁のような薄い板(草の天板など)の下面は数十cm上に
// 天面があるが、厚いオーバーハングの天面を誤って登らないよう制限する。
const PLAYER_STEP_UNDERSIDE_SKIP_MAX: f32 = 0.75;
// 天面が見つからない場合のフォールバックで、壁ヒット点から
// さらに進んだ位置を下向きプローブする距離。壁面を越えて
// カプセルが乗れる位置まで進める程度に取る。
const PLAYER_STEP_LANDING_PROBE_FORWARD: f32 = 0.35;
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
const STEP_CLIMB_HEIGHT_TOLERANCE: f32 = 0.02;
// 登り速度の上限。大きな段差でも不自然な瞬間移動にならないよう抑える。
const PLAYER_STEP_CLIMB_MAX_SPEED: f32 = 2.5;
// 登りのタイムアウト。最大高(0.6m)を上限速度で登っても1秒未満なので、
// 8秒を超えたら物理的に届かない目標とみなして登りを中断する。
const PLAYER_STEP_CLIMB_TIMEOUT_SEC: f32 = 8.0;

/// 登り中にジャンプ等の外部要因で垂直速度が登り速度を
/// 超えた場合、登りを中断すべきか判定する。
/// 登り速度の上限は `PLAYER_STEP_CLIMB_MAX_SPEED`(2.5) で、
/// ジャンプは JUMP_SPEED=6.0 以上なので明確に区別できる。
fn should_abort_step_climb(vertical_velocity: f32) -> bool {
    vertical_velocity > PLAYER_STEP_CLIMB_MAX_SPEED
}

fn step_up_target_y(feet_y: f32, surface_y: f32, half_height: f32) -> Option<f32> {
    let rise = surface_y - feet_y;
    (PLAYER_STEP_UP_MIN_HEIGHT..=PLAYER_STEP_UP_MAX_HEIGHT)
        .contains(&rise)
        .then_some(surface_y + half_height)
}

pub(in crate::gameplay) fn step_up_small_obstacles(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut commands: Commands,
    mut players: ParamSet<(
        Query<
            (
                Entity,
                &mut Position,
                &mut Transform,
                &mut LinearVelocity,
                Option<&crate::gameplay::scene::PlayerColliderInitialized>,
                Option<&PlayerMoveIntent>,
                Option<&mut PlayerStepClimb>,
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
        return;
    }

    let player_states = players
        .p0()
        .iter()
        .map(
            |(entity, position, _, velocity, collider_info, move_intent, climb)| {
                (
                    entity,
                    position.0,
                    Vec2::new(velocity.x, velocity.z),
                    velocity.y,
                    collider_info.map(|info| info.half_height),
                    move_intent.map(|intent| intent.0),
                    climb.as_ref().map(|climb| climb.target_y),
                )
            },
        )
        .collect::<Vec<_>>();
    let mut step_ups: Vec<(Entity, f32, Vec2)> = Vec::new();
    let mut climbs: Vec<(Entity, f32)> = Vec::new();

    for (
        entity,
        player_position,
        horizontal_velocity,
        vertical_velocity,
        collider_half_height,
        move_intent,
        climb_target_y,
    ) in player_states
    {
        if let Some(target_y) = climb_target_y {
            climbs.push((entity, target_y));
            continue;
        }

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
                Dir3::new(Vec3::new(horizontal_velocity.x, 0.0, horizontal_velocity.y)).ok()
            })
        else {
            continue;
        };

        let half_height = collider_half_height.unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let feet_y = player_position.y - half_height;
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);

        // 実際に障害物へ水平移動している時だけステップアップする。
        // 静止中に毎フレーム物理エンジンと争うのを防ぐ（FPS悪化の原因だった）。
        // ステップ検出は常に有効 - 速度チェックなし
        // （FPS対策はクールダウンシステムが担当）

        // 1. 複数の高さで前方の壁/段を検出し、登れる天面を探す。
        // 小さな段差は高い位置のレイを通り過ぎるため、足首に近い高さから試す。
        let mut best_target_y: Option<f32> = None;
        let mut found_obstacle = false;
        // 接地確認は壁を実際に検出した時だけ行う。開けた床では
        // 下向きレイを撃たずに済み、移動中のレイキャストを半減できる。
        let mut grounded_checked = false;
        let mut grounded = false;

        for (probe_index, &probe_height) in PLAYER_STEP_PROBE_HEIGHTS.iter().enumerate() {
            let probe_origin =
                Vec3::new(player_position.x, feet_y + probe_height, player_position.z);
            let Some(wall_hit) = ray_debug::cast_ray_predicate(
                &players.p1(),
                probe_origin,
                direction,
                PLAYER_STEP_WALL_PROBE_DISTANCE,
                true,
                &filter,
                &|_| true, // 任意のコライダー：壁または段の側面
            ) else {
                // 最も低いプローブが外れた = 射程内に足元から
                // 生えている障害物は無い。残りの高さを撃つ必要はなく、
                // 開けた床でのレイキャストを1/4に抑えられる。
                if probe_index == 0 {
                    break;
                }
                continue;
            };
            // クールダウン対象は「壁のような面(上向きでない面)」だけ。
            // 上り坂やでこぼこ地形の歩ける面をヒットしただけでは
            // クールダウンを掛けない。そうしないと荒れた地形を
            // 移動している間ずっとプローブが休止され、本当に
            // 段差が現れた瞬間を検出できなくなる。
            if wall_hit.normal.y < MIN_GROUND_NORMAL_Y {
                found_obstacle = true;
            }

            if wall_hit.distance < PLAYER_STEP_PROBE_MIN_HIT_DISTANCE {
                // 原点が既にコライダーへ埋まっている（高い壁に
                // 押し込まれた等）。登れる段の天面ではないので除外する。
                if step_up_debug_enabled() {
                    info!(
                        "[StepUp] wall-probe h={:.2}: hit too close ({:.4}), skip",
                        probe_height, wall_hit.distance
                    );
                }
                continue;
            }

            if step_up_debug_enabled() {
                let hit_name = names.get(wall_hit.entity).map_or("?", |n| n.as_str());
                info!(
                    "[StepUp] wall-probe h={:.2} hit: distance={:.4} normal.y={:.2} entity={} ({})",
                    probe_height, wall_hit.distance, wall_hit.normal.y, wall_hit.entity, hit_name
                );
            }

            // 上向きの面（歩ける床や緩斜面）は段差の側面ではないので除外する。
            if wall_hit.normal.y >= MIN_GROUND_NORMAL_Y {
                if step_up_debug_enabled() {
                    info!(
                        "[StepUp] wall-probe h={:.2}: hit walkable surface, skip",
                        probe_height
                    );
                }
                continue;
            }

            // 壁面を検出した時点で一度だけ接地確認する。
            // 空中では登れないので、未接地なら残りのプローブも打ち切る。
            if !grounded_checked {
                grounded_checked = true;
                let ground_origin =
                    player_ground_ray_origin_with_height(player_position, half_height);
                grounded = ray_debug::cast_ray_predicate(
                    &players.p1(),
                    ground_origin,
                    Dir3::NEG_Y,
                    PLAYER_GROUND_PROBE_DISTANCE,
                    true,
                    &filter,
                    &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
                )
                .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y);
            }
            if !grounded {
                break;
            }

            // ヒット地点から上向きにレイを飛ばし、乗れるステップの天面を探す。
            // 島の縁では草の板の下面(上向きでない面)が先に当たるため、
            // 下面を飛び越えて最初の上向き面を探す。飛び越すのは
            // 薄い板(下面までの累計距離が上限以内)に限定し、
            // 厚いオーバーハングの天面を誤って登らないようにする。
            let wall_point = probe_origin + direction.as_vec3() * wall_hit.distance;
            let mut ceiling_origin = wall_point + Vec3::Y * PLAYER_STEP_CEILING_PROBE_OFFSET;
            let mut ceiling_remaining = PLAYER_STEP_UP_MAX_HEIGHT + 0.5;
            let mut skipped_underside = 0.0f32;
            let mut ceiling_hit = None;
            for _ in 0..4 {
                let Some(hit) = ray_debug::cast_ray_predicate(
                    &players.p1(),
                    ceiling_origin,
                    Dir3::Y,
                    ceiling_remaining,
                    true,
                    &filter,
                    &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
                ) else {
                    break;
                };

                if hit.normal.y >= MIN_GROUND_NORMAL_Y {
                    ceiling_hit = Some(hit);
                    break;
                }

                // 上向きでない面(下面・垂直面)。下面の少し上に
                // 天面がある薄い板なら、その先を再プローブする。
                let advance = hit.distance + PLAYER_STEP_CEILING_PROBE_OFFSET;
                if step_up_debug_enabled() {
                    let hit_name = names.get(hit.entity).map_or("?", |n| n.as_str());
                    info!(
                        "[StepUp] h={:.2} ceiling-probe: underside face normal.y={:.2} entity={} ({}) at distance={:.2}, continuing",
                        probe_height, hit.normal.y, hit.entity, hit_name, hit.distance
                    );
                }
                skipped_underside += hit.distance;
                if skipped_underside > PLAYER_STEP_UNDERSIDE_SKIP_MAX
                    || ceiling_remaining - advance <= 0.0
                {
                    break;
                }
                ceiling_origin += Vec3::Y * advance;
                ceiling_remaining -= advance;
            }

            // 天面の高さを確定する。上向きプローブで見つからない場合は
            // 「張り出しリップ」形状の可能性がある：壁の真上に天面がなくても
            // 壁を越えた先に歩行面がある段差がある。壁ヒット点の少し先を
            // 上空から下向きにプローブし、着地面を探す（地面検出と同じ
            // 手法なので上面の巻き方向に左右されない）。
            let mut surface_y = ceiling_hit.map(|hit| ceiling_origin.y + hit.distance);
            if surface_y.is_none() {
                let landing_origin = wall_point
                    + direction.as_vec3() * PLAYER_STEP_LANDING_PROBE_FORWARD
                    + Vec3::Y * (PLAYER_STEP_UP_MAX_HEIGHT + 0.5);
                if let Some(hit) = ray_debug::cast_ray_predicate(
                    &players.p1(),
                    landing_origin,
                    Dir3::NEG_Y,
                    PLAYER_STEP_UP_MAX_HEIGHT + 1.0,
                    true,
                    &filter,
                    &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
                ) {
                    if hit.normal.y >= MIN_GROUND_NORMAL_Y {
                        surface_y = Some(landing_origin.y - hit.distance);
                        if step_up_debug_enabled() {
                            let hit_name = names.get(hit.entity).map_or("?", |n| n.as_str());
                            info!(
                                "[StepUp] h={:.2} landing-probe: surface_y={:.2} entity={} ({}) normal.y={:.2}",
                                probe_height,
                                surface_y.unwrap(),
                                hit.entity,
                                hit_name,
                                hit.normal.y
                            );
                        }
                    }
                }
            }

            let Some(surface_y) = surface_y else {
                if step_up_debug_enabled() {
                    info!(
                        "[StepUp] h={:.2} ceiling-probe: no walkable surface above wall hit",
                        probe_height
                    );
                }
                continue;
            };
            let rise = surface_y - feet_y;
            if step_up_debug_enabled() {
                info!(
                    "[StepUp] h={:.2} surface_y={:.2} feet_y={:.2} rise={:.3} range=[{:.2},{:.2}]",
                    probe_height,
                    surface_y,
                    feet_y,
                    rise,
                    PLAYER_STEP_UP_MIN_HEIGHT,
                    PLAYER_STEP_UP_MAX_HEIGHT
                );
            }
            if let Some(target_y) = step_up_target_y(feet_y, surface_y, half_height) {
                if step_up_debug_enabled() {
                    info!(
                        "[StepUp] h={:.2} candidate target_y={:.2} current_y={:.2}",
                        probe_height, target_y, player_position.y
                    );
                }
                if best_target_y.is_none_or(|best| target_y < best) {
                    best_target_y = Some(target_y);
                }
            } else if step_up_debug_enabled() {
                info!(
                    "[StepUp] h={:.2} reject: rise={:.3} out of range",
                    probe_height, rise
                );
            }
        }

        // 空中（未接地）では登れない。障害物があってもクールダウンは掛けない。
        if grounded_checked && !grounded {
            continue;
        }

        // 3. 見つかった候補のうち最も低い天面を採用する。
        if let Some(target_y) = best_target_y {
            if step_up_debug_enabled() {
                info!(
                    "[StepUp] ACCEPT step_up target_y={:.2} current_y={:.2}",
                    target_y, player_position.y
                );
            }
            let start_dir = move_intent
                .filter(|v| v.length_squared() > 1e-6)
                .unwrap_or(Vec2::new(direction.x, direction.z));
            step_ups.push((entity, target_y, start_dir));
            *step_up_fail_cooldown = 0.0;
        } else {
            if step_up_debug_enabled() && found_obstacle {
                info!("[StepUp] no climbable step surface found");
            }
            // クールダウンは「障害物はあるが登れない」場合だけにする。
            // 開けた床でも0.3秒休止すると、段差がプローブ射程(0.7m)に
            // 入る一瞬を逃して検出が確率的になる（ダッシュでは
            // 射程通過が0.07秒しかなく、ほぼ検出できない）。
            if found_obstacle {
                *step_up_fail_cooldown = PLAYER_STEP_UP_FAIL_COOLDOWN_SEC;
            }
        }
    }

    for (entity, target_y, start_dir) in step_ups {
        if let Ok((_, mut position, mut transform, mut velocity, _, _, _)) =
            players.p0().get_mut(entity)
        {
            let delta_y = (target_y - position.0.y).max(0.0);
            if delta_y <= STEP_CLIMB_HEIGHT_TOLERANCE {
                position.0.y = target_y;
                transform.translation.y = target_y;
                velocity.y = 0.0;
            } else {
                let climb_vel =
                    (delta_y / STEP_CLIMB_TIME_CONSTANT).clamp(0.0, PLAYER_STEP_CLIMB_MAX_SPEED);
                commands.entity(entity).insert(PlayerStepClimb {
                    target_y,
                    elapsed: 0.0,
                    start_dir,
                });
                velocity.y = climb_vel;
            }
        }
    }

    for (entity, target_y) in climbs {
        if let Ok((_, mut position, mut transform, mut velocity, _, move_intent, mut climb)) =
            players.p0().get_mut(entity)
        {
            let remaining = target_y - position.0.y;
            if let Some(climb) = climb.as_deref_mut() {
                climb.elapsed += delta_secs;
            }
            // タイムアウト、または物理的にあり得ない目標（最大高を
            // 大きく超える残距離）なら登りを中断する。届かない目標へ
            // 登り続けると水平移動が物理に殺されて動けなくなる。
            let give_up = climb
                .as_ref()
                .is_some_and(|climb| climb.elapsed > PLAYER_STEP_CLIMB_TIMEOUT_SEC)
                || remaining > PLAYER_STEP_UP_MAX_HEIGHT + 1.0;

            // 登り中に別方向へ入力した場合は中断する。
            // これをしないと、段差登りの上昇だけが残って空中を水平移動できてしまう。
            let changed_direction = climb.as_ref().is_some_and(|climb| {
                let start = climb.start_dir;
                let start_len_sq = start.length_squared();
                if start_len_sq <= 1e-6 {
                    return false;
                }
                let Some(intent) = move_intent.map(|intent| intent.0) else {
                    return true;
                };
                let intent_len_sq = intent.length_squared();
                if intent_len_sq <= 1e-6 {
                    return true;
                }
                let dot = start.normalize().dot(intent.normalize());
                dot < 0.25
            });

            // ジャンプ中は登りを中断してジャンプ速度を保持する。
            // このチェックをスナップ分岐より先に行わないと、
            // ジャンプで目標高を超えた瞬間に「残り<=許容誤差」と
            // 判定されて段上へ引き戻され、ジャンプが消える。
            if give_up || changed_direction {
                velocity.y = 0.0;
                commands.entity(entity).remove::<PlayerStepClimb>();
            } else if should_abort_step_climb(velocity.y) {
                commands.entity(entity).remove::<PlayerStepClimb>();
            } else if remaining <= STEP_CLIMB_HEIGHT_TOLERANCE {
                position.0.y = target_y;
                transform.translation.y = target_y;
                velocity.y = 0.0;
                commands.entity(entity).remove::<PlayerStepClimb>();
            } else {
                velocity.y =
                    (remaining / STEP_CLIMB_TIME_CONSTANT).clamp(0.0, PLAYER_STEP_CLIMB_MAX_SPEED);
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
    fn step_climb_aborts_only_for_jump_level_upward_velocity() {
        // 登り速度の上限ちょうど → 中断しない
        assert!(!should_abort_step_climb(PLAYER_STEP_CLIMB_MAX_SPEED));
        // それ未満の登り・下向き速度 → 中断しない
        assert!(!should_abort_step_climb(1.0));
        assert!(!should_abort_step_climb(0.0));
        assert!(!should_abort_step_climb(-2.0));
        // ジャンプ速度(6.0)やダッシュジャンプ(9.0) → 中断する
        assert!(should_abort_step_climb(
            crate::gameplay::constants::JUMP_SPEED
        ));
        assert!(should_abort_step_climb(
            crate::gameplay::constants::JUMP_SPEED
                * crate::gameplay::player::PLAYER_DASH_JUMP_HEIGHT_MULTIPLIER
        ));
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

        // 0.5mのステップ上昇：面は-8.305、プローブは足元+最大高さ
        let probe_origin_y = feet_y + PLAYER_STEP_UP_MAX_HEIGHT; // -8.205
        let surface_y = feet_y + 0.5; // -8.305
        let hit_distance = probe_origin_y - surface_y; // 0.1
        let computed_surface = probe_origin_y - hit_distance;
        assert!((computed_surface - surface_y).abs() < 0.0001);

        let rise = computed_surface - feet_y; // 0.5
        assert!((rise - 0.5).abs() < 0.0001);
        assert!(step_up_target_y(feet_y, computed_surface, half_height).is_some());

        // 最大高さに近い（誤差を避けて0.01m下）ステップ上昇：受理されるはず
        let surface_y_max = feet_y + PLAYER_STEP_UP_MAX_HEIGHT - 0.01;
        let hit_distance_max = probe_origin_y - surface_y_max; // 0.01
        assert!(hit_distance_max >= PLAYER_STEP_PROBE_MIN_HIT_DISTANCE);
        let computed_surface_max = probe_origin_y - hit_distance_max;
        assert!(step_up_target_y(feet_y, computed_surface_max, half_height).is_some());

        // 最大超過のステップ上昇：拒否される（壁を登れてしまう原因だった）
        let surface_y_over = feet_y + PLAYER_STEP_UP_MAX_HEIGHT + 0.1;
        assert!(step_up_target_y(feet_y, surface_y_over, half_height).is_none());
    }
}
