use super::super::*;

use crate::gameplay::character::Character;
use crate::gameplay::combat::{
    ATTACK_MOVE_SPEED_MULTIPLIER, CAST_MOVE_SPEED_MULTIPLIER, CombatState, DODGE_ACTIVE_SECS,
    DefenseResultKind,
};
use crate::gameplay::constants::{
    DASH_SPEED, JUMP_SPEED, MIN_GROUND_NORMAL_Y, MOVE_SPEED, PLAYER_COLLIDER_HALF_HEIGHT,
    PLAYER_GROUND_PROBE_DISTANCE, SYNC_ANIMATION_SPEED_TO_MOVEMENT,
};
use crate::gameplay::{Difficulty, PauseMenuState};
use crate::menu::settings::GameSettings;

use super::animation::WALK_CLIP_REFERENCE_SPEED;
use super::ground_stick::{is_player_walkable_surface, player_ground_ray_origin_with_height};
use super::input::PlayerNetworkInput;
use super::walking_bob_test::WalkingBobTest;

// 移動調整用定数。
pub(crate) const PLAYER_MOVEMENT_ACCELERATION: f32 = 18.0;
/// 入力を離した時の減速率。加速より大きくして、キーを離した後に
/// 慣性で滑り続ける残存速度（ドリフト）を素早く消す。
pub(crate) const PLAYER_MOVEMENT_DECELERATION: f32 = 42.0;
/// この水平速度以下なら、停止時に水平速度をゼロへスナップする。
/// 物理ソルバーとの間で微小な速度が残り続けるのを防ぐ。
const PLAYER_MOVEMENT_STOP_SPEED_EPSILON: f32 = 0.05;
/// ステップ登り中はダッシュを含む水平速度を抑え、段差上の走り抜けを防ぐ。
const STEP_CLIMB_HORIZONTAL_SPEED_SCALE: f32 = 0.25;
pub(crate) const PLAYER_DODGE_SPEED_MULTIPLIER: f32 = 1.5;
pub(crate) const PLAYER_MOVING_JUMP_BOOST_MULTIPLIER: f32 = 1.1;
pub(crate) const PLAYER_MOVING_JUMP_BOOST_THRESHOLD: f32 = 0.3;
pub(crate) const PLAYER_DASH_JUMP_SPEED_MULTIPLIER: f32 = 2.7;
pub(crate) const PLAYER_DASH_JUMP_HEIGHT_MULTIPLIER: f32 = 1.5;
/// 接地を外れてからジャンプを許可する猶予時間（コヨーテタイム）。
/// 段差の縁や段差降りの段境界で接地レイが一瞬外れても
/// ジャンプ入力が途切れないようにする。
pub(crate) const PLAYER_JUMP_COYOTE_TIME: f32 = 0.12;
/// ジャンプキー押下を保持するバッファ時間（秒）。
/// 接地判定が回復する直前に押した入力を取りこぼさない。
pub(crate) const PLAYER_JUMP_BUFFER_TIME: f32 = 0.12;

// ダッシュ中に物理衝突で実速度が目標を下回った瞬間だけを記録する診断。
// KAKEN_DEBUG_MOVE=1 で有効。通常時は一切ログを出さない。
const MOVE_DEBUG_SLOW_RATIO: f32 = 0.5;
const MOVE_DEBUG_SLOW_FRAMES: u32 = 8;
const MOVE_DEBUG_LOG_INTERVAL_SEC: f32 = 0.5;

#[derive(Default)]
pub(in crate::gameplay) struct MoveDebugState {
    last_pos: Option<Vec3>,
    slow_frames: u32,
    elapsed: f32,
    last_log_at: f32,
    last_jump_log_at: f32,
    last_heartbeat_at: f32,
    heartbeat_distance: f32,
}

/// コヨーテタイムと入力バッファを1フレーム進め、
/// 「接地資格の残り」と「ジャンプ入力が有効か」を返す。
fn tick_jump_state(
    state: &mut PlayerJumpState,
    grounded: bool,
    jump_pressed: bool,
    delta_secs: f32,
) -> (bool, bool) {
    state.coyote = if grounded {
        PLAYER_JUMP_COYOTE_TIME
    } else {
        (state.coyote - delta_secs).max(0.0)
    };
    state.buffer = if jump_pressed {
        PLAYER_JUMP_BUFFER_TIME
    } else {
        (state.buffer - delta_secs).max(0.0)
    };
    (state.coyote > 0.0, state.buffer > 0.0)
}

fn move_debug_enabled() -> bool {
    crate::gameplay::debug_flags::move_log_enabled()
}

fn cap_horizontal_velocity(velocity: &mut LinearVelocity, max_speed: f32) {
    let horizontal = Vec2::new(velocity.x, velocity.z);
    if horizontal.length_squared() > max_speed * max_speed {
        let capped = horizontal.normalize_or_zero() * max_speed;
        velocity.x = capped.x;
        velocity.z = capped.y;
    }
}

pub(in crate::gameplay) fn player_move(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<GameSettings>,
    difficulty: Res<Difficulty>,
    pause_menu: Res<PauseMenuState>,
    capture_lock: Res<crate::gameplay::CaptureInputLock>,
    capture_move: Res<crate::gameplay::CaptureMoveDrive>,
    walking_bob_test: Option<Res<WalkingBobTest>>,
    spatial_query: SpatialQuery,
    names: Query<&Name>,
    mut move_debug: Local<MoveDebugState>,
    mut query: Query<
        (
            Entity,
            &mut Transform,
            &mut LinearVelocity,
            &mut LookAngles,
            &mut Character,
            Option<&crate::gameplay::scene::PlayerColliderInitialized>,
            Option<&mut PlayerMoveIntent>,
            Option<&PlayerStepClimb>,
            Option<&mut PlayerJumpState>,
            Option<&CollidingEntities>,
            Has<crate::gameplay::character::damage::PlayerDeathReaction>,
        ),
        With<Player>,
    >,
) {
    if pause_menu.open {
        return;
    }

    let bindings = &settings.key_bindings;
    let delta_secs = time.delta_secs();
    // 難易度による移動速度補正（EASY:速い / HARD:遅い）。
    let speed_scale = difficulty.params().player_speed_mult;
    for (
        player_entity,
        mut transform,
        mut velocity,
        mut look,
        mut character,
        collider_info,
        mut move_intent,
        step_climb,
        mut jump_state,
        colliding_entities,
        is_dying,
    ) in &mut query
    {
        let test_input = walking_bob_test
            .as_deref()
            .and_then(WalkingBobTest::movement_input);
        // キャプチャ中はユーザー入力を無視し、物理だけを回す
        // （自動化されたテレポート配置などの制御を優先する）。
        // ただし CaptureMoveDrive が有効なフェーズ（足元動画の撮影など）
        // では、キャプチャ側が注入した移動・ジャンプ入力を使う。
        // 死亡モーション中は入力を一切受け付けない（崩れ落ちる体に
        // 移動・攻撃が乗るのを防ぐ）。重力だけは効かせる。
        let input = if is_dying {
            PlayerNetworkInput::default()
        } else if capture_lock.is_locked() {
            if capture_move.active {
                PlayerNetworkInput {
                    forward: capture_move.forward,
                    backward: capture_move.backward,
                    left: capture_move.left,
                    right: capture_move.right,
                    dash: capture_move.dash,
                    jump: capture_move.jump,
                    look_yaw_delta: 0.0,
                    look_pitch_delta: 0.0,
                }
            } else {
                PlayerNetworkInput::default()
            }
        } else {
            PlayerNetworkInput {
                forward: keys.pressed(bindings.forward) || test_input.is_some_and(|input| input.0),
                backward: keys.pressed(bindings.backward)
                    || test_input.is_some_and(|input| input.1),
                left: keys.pressed(bindings.left) || test_input.is_some_and(|input| input.2),
                right: keys.pressed(bindings.right) || test_input.is_some_and(|input| input.3),
                dash: keys.pressed(bindings.dash),
                jump: keys.just_pressed(bindings.jump),
                look_yaw_delta: 0.0,
                look_pitch_delta: 0.0,
            }
        };

        let half_height = collider_info
            .map(|info| info.half_height)
            .unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let grounded = player_is_grounded(
            player_entity,
            transform.translation,
            half_height,
            &spatial_query,
            Some(&names),
        );

        // コヨーテタイム＋入力バッファ：段差の縁や段差降りで
        // 接地レイが一瞬外れてもジャンプが途切れないようにする。
        // ステップ登り中は足が地面を蹴っていないため接地レイが
        // 外れやすく、登り速度(<=2.5)も残る。登り自体が接地の
        // 一種なのでジャンプ資格ありとみなし、垂直速度条件は
        // 登り中のみ免除する（step_up 側が登りを中断して
        // ジャンプ速度を潰さない）。
        let (coyote_ok, buffer_ok) = match jump_state.as_deref_mut() {
            Some(state) => tick_jump_state(state, grounded, input.jump, delta_secs),
            None => (grounded, input.jump),
        };
        let jump_eligible = coyote_ok || step_climb.is_some();
        let jump_allowed =
            buffer_ok && jump_eligible && (velocity.y <= 0.0 || step_climb.is_some());
        let mut jump_consumed = false;

        // ダッシュジャンプ：ジャンプ＋ダッシュ＋移動 = ダッシュ速度での高いジャンプ
        // 地上にいる時のみ許可（修正：空中での無限ジャンプを防止）
        // 空振り硬直（parry_recovery）中も禁止してパリィ誤魔化しを防ぐ。
        if jump_allowed
            && input.dash
            && (input.forward || input.backward || input.left || input.right)
            && character.combat_state == CombatState::Idle
            && character.dodge_cooldown <= 0.0
            && character.parry_recovery <= 0.0
        {
            let jump_speed = JUMP_SPEED * PLAYER_DASH_JUMP_HEIGHT_MULTIPLIER;
            velocity.y = jump_speed;

            // 速度を置き換えるのではなく、既存の速度にダッシュの力を加える
            let camera_rotation = Quat::from_rotation_y(look.yaw);
            let forward = camera_rotation * Vec3::NEG_Z;
            let right = camera_rotation * Vec3::X;

            let mut move_dir = Vec3::ZERO;
            if input.forward {
                move_dir += forward;
            }
            if input.backward {
                move_dir -= forward;
            }
            if input.left {
                move_dir -= right;
            }
            if input.right {
                move_dir += right;
            }

            let dir = move_dir.normalize_or_zero();
            velocity.x += dir.x * MOVE_SPEED * PLAYER_DASH_JUMP_SPEED_MULTIPLIER;
            velocity.z += dir.z * MOVE_SPEED * PLAYER_DASH_JUMP_SPEED_MULTIPLIER;
            jump_consumed = true;
            if let Some(state) = jump_state.as_deref_mut() {
                state.buffer = 0.0;
            }
        }
        // JUST回避：ジャンプ＋移動（ダッシュなし）= ロール
        // 共通戦闘スタミナを消費し、不足時はフラッシュ通知して拒否する。
        else if jump_allowed
            && (input.forward || input.backward || input.left || input.right)
            && (character.combat_state == CombatState::Idle
                || (crate::gameplay::combat::ENABLE_PARRY_CANCEL
                    && character.combat_state == CombatState::Attacking))
            && character.parry_window <= 0.0
            && character.dodge_cooldown <= 0.0
            && character.parry_recovery <= 0.0
        {
            if crate::gameplay::combat::SILVER_PALACE_COMBAT_REWORK
                && character.parry_stamina < crate::gameplay::combat::DODGE_STAMINA_COST
            {
                character.stamina_flash_timer = crate::gameplay::combat::STAMINA_FLASH_SECS;
                character.stamina_depleted_count =
                    character.stamina_depleted_count.saturating_add(1);
                character.last_defense_result = Some(DefenseResultKind::StaminaDepleted);
                character.last_defense_timer =
                    crate::gameplay::character::damage::DEFENSE_RESULT_DISPLAY_SECS;
            } else {
                if crate::gameplay::combat::SILVER_PALACE_COMBAT_REWORK {
                    character.parry_stamina = (character.parry_stamina
                        - crate::gameplay::combat::DODGE_STAMINA_COST)
                        .max(0.0);
                    character.parry_stamina_delay =
                        crate::gameplay::combat::COMBAT_STAMINA_REGEN_DELAY;
                }
                character.combat_state = CombatState::Dodging;
                character.dodge_cooldown = crate::gameplay::combat::DODGE_COOLDOWN_SECS;
                character.dodge_timer = DODGE_ACTIVE_SECS;
                character.attack_input_buffer_remaining = 0.0;
                character.attack_input_buffer_last_event =
                    crate::gameplay::combat::AttackBufferEvent::Canceled;

                let camera_rotation = Quat::from_rotation_y(look.yaw);
                let forward = camera_rotation * Vec3::NEG_Z;
                let right = camera_rotation * Vec3::X;

                let mut dodge_dir = Vec3::ZERO;

                if input.forward {
                    dodge_dir += forward;
                }
                if input.backward {
                    dodge_dir -= forward;
                }
                if input.left {
                    dodge_dir -= right;
                }
                if input.right {
                    dodge_dir += right;
                }

                character.dodge_direction = Some(dodge_dir.normalize_or_zero());

                if let Some(dir) = character.dodge_direction {
                    velocity.x = dir.x * DASH_SPEED * PLAYER_DODGE_SPEED_MULTIPLIER;
                    velocity.z = dir.z * DASH_SPEED * PLAYER_DODGE_SPEED_MULTIPLIER;
                    velocity.y = JUMP_SPEED;
                }
                jump_consumed = true;
                if let Some(state) = jump_state.as_deref_mut() {
                    state.buffer = 0.0;
                }
            }
        }

        // JUST回避分岐の後でも apply_network_input_with_delta を呼び続け、
        // 接地判定に基づく地上ジャンプ（速度.yの設定）が適用されるようにする。
        // これにより、壁に正面から触れていても接地していれば
        // プレイヤーが正しく上へジャンプできる。
        let movement_speed = walking_bob_test
            .as_deref()
            .and_then(WalkingBobTest::movement_speed)
            .unwrap_or(MOVE_SPEED);
        // キャプチャの移動ドライブが速度を指定している場合はそちらを優先する
        // （歩行/走行の見た目を速度差で撮り分けるため）。
        let movement_speed = capture_move
            .speed
            .filter(|_| capture_move.active)
            .unwrap_or(movement_speed);

        let desired_velocity = apply_network_input_with_delta(
            player_entity,
            &mut transform,
            &mut velocity,
            &mut look,
            input,
            &spatial_query,
            delta_secs,
            half_height,
            movement_speed,
            character.combat_state,
            speed_scale,
            if step_climb.is_some() {
                STEP_CLIMB_HORIZONTAL_SPEED_SCALE
            } else {
                1.0
            },
            Some(&names),
            grounded,
            jump_allowed && !jump_consumed,
        );
        if let Some(intent) = move_intent.as_deref_mut() {
            intent.0 = desired_velocity;
        }
        if move_debug_enabled() {
            let blocked = record_move_debug(
                &mut move_debug,
                transform.translation,
                velocity.0,
                desired_velocity,
                delta_secs,
                step_climb.is_some(),
                colliding_entities.zip(Some(&names)),
            );
            // ブロック検出時は足元〜頭上まで複数高さで前方レイを飛ばし、
            // 実際に何へ当たっているか(コライダー名)を記録する。
            // step_upのプローブは足元+0.55mまでしか届かないため、
            // カプセル上半身(〜1.1m)にかかる障害物を特定できる。
            if blocked {
                log_blocked_probes(
                    player_entity,
                    transform.translation,
                    half_height,
                    look.yaw,
                    &input,
                    &spatial_query,
                    &names,
                );
                // 実際に接触しているコライダーを列挙する。
                // 前方レイがメッシュ内部から発射されて検出漏れする
                // 場合でも、接触リストには現れる。
                if let Some(colliding) = colliding_entities {
                    let mut contact_names: Vec<String> = colliding
                        .0
                        .iter()
                        .filter_map(|entity| {
                            names
                                .get(*entity)
                                .ok()
                                .map(|name| name.as_str().to_string())
                        })
                        .collect();
                    contact_names.sort();
                    contact_names.dedup();
                    info!("[MoveDebug] contacts: {:?}", contact_names);
                }
            }
            // ジャンプキーを押したのに上向き速度が出なかった = 拒否された。
            // 通常ジャンプの最低速度は JUMP_SPEED=6.0、登り速度の上限は
            // 2.5 なので、3.0 を境界に発火/拒否を切り分ける。
            // 理由(接地判定・コヨーテ・バッファ・残存垂直速度・
            // 戦闘状態・回避CD)を記録する。
            if input.jump
                && velocity.y <= 3.0
                && move_debug.elapsed - move_debug.last_jump_log_at >= MOVE_DEBUG_LOG_INTERVAL_SEC
            {
                move_debug.last_jump_log_at = move_debug.elapsed;
                info!(
                    "[MoveDebug] jump rejected: grounded={} coyote={} buffer={} eligible={} allowed={} vy={:.2} combat={:?} dodge_cd={:.2} dash={} moving={} climb={}",
                    grounded,
                    coyote_ok,
                    buffer_ok,
                    jump_eligible,
                    jump_allowed,
                    velocity.y,
                    character.combat_state,
                    character.dodge_cooldown,
                    input.dash,
                    input.forward || input.backward || input.left || input.right,
                    step_climb.is_some()
                );
            } else if input.jump
                && velocity.y > 3.0
                && move_debug.elapsed - move_debug.last_jump_log_at >= MOVE_DEBUG_LOG_INTERVAL_SEC
            {
                move_debug.last_jump_log_at = move_debug.elapsed;
                info!(
                    "[MoveDebug] jump fired: vy={:.2} coyote={} buffer={} climb={}",
                    velocity.y,
                    coyote_ok,
                    buffer_ok,
                    step_climb.is_some()
                );
            }
            // ジャンプ入力が無いのに上向き速度が立った = 勝手な浮上。
            // 物理の跳ね・step_up登り・地形回復のどれが原因かを切り分ける。
            // 登り中の velocity.y は step_up が毎ティック掛ける既知の値なので除外する。
            if !input.jump
                && velocity.y > 0.3
                && step_climb.is_none()
                && move_debug.elapsed - move_debug.last_jump_log_at >= MOVE_DEBUG_LOG_INTERVAL_SEC
            {
                move_debug.last_jump_log_at = move_debug.elapsed;
                info!(
                    "[MoveDebug] unexpected upward velocity: vy={:.2} pos=({:.2},{:.2},{:.2}) grounded={} combat={:?} climb={}",
                    velocity.y,
                    transform.translation.x,
                    transform.translation.y,
                    transform.translation.z,
                    grounded,
                    character.combat_state,
                    step_climb.is_some()
                );
            }
        }
        // 攻撃中は移動入力の方向ではなくカメラの方角を向く。
        // スイングの向きとヒット判定の正面（player_transform.forward）を
        // 一致させるため。
        let facing_yaw = if character.combat_state == CombatState::Attacking {
            Some(look.yaw)
        } else {
            movement_facing_yaw(look.yaw, input)
        };
        if let Some(target_yaw) = facing_yaw {
            let target_rotation = Quat::from_rotation_y(target_yaw);

            let turn_smoothing = 1.0 - (-delta_secs * 12.0).exp();

            transform.rotation = transform.rotation.slerp(target_rotation, turn_smoothing);
        }
    }
}

fn apply_network_input_with_delta(
    _player_entity: Entity,
    _transform: &mut Transform,
    velocity: &mut LinearVelocity,
    look: &mut LookAngles,
    input: PlayerNetworkInput,
    _spatial_query: &SpatialQuery,
    delta_secs: f32,
    _half_height: f32,
    movement_speed: f32,
    combat_state: CombatState,
    speed_scale: f32,
    horizontal_speed_scale: f32,
    _names: Option<&Query<&Name>>,
    grounded: bool,
    jump_allowed: bool,
) -> Vec2 {
    if input.look_yaw_delta != 0.0 || input.look_pitch_delta != 0.0 {
        look.yaw -= input.look_yaw_delta;

        look.pitch = (look.pitch - input.look_pitch_delta).clamp(PITCH_MIN, PITCH_MAX);
    }

    let mut move_input = Vec3::ZERO;

    if input.forward {
        move_input.z -= 1.0;
    }
    if input.backward {
        move_input.z += 1.0;
    }
    if input.left {
        move_input.x -= 1.0;
    }
    if input.right {
        move_input.x += 1.0;
    }

    let camera_rotation = Quat::from_rotation_y(look.yaw);

    let forward = camera_rotation * Vec3::NEG_Z;
    let right = camera_rotation * Vec3::X;

    let move_dir = (forward * -move_input.z + right * move_input.x).normalize_or_zero();

    // 逆同期モード（SYNC_ANIMATION_SPEED_TO_MOVEMENT=false）では、
    // アニメーションを等速に保つため移動速度を基準速度へクランプする。
    let movement_speed = if SYNC_ANIMATION_SPEED_TO_MOVEMENT {
        movement_speed
    } else {
        movement_speed.min(WALK_CLIP_REFERENCE_SPEED)
    };

    let speed = if input.dash {
        DASH_SPEED
    } else {
        movement_speed
    };
    // 難易度による移動速度補正と、攻撃/詠唱中の速度低下を適用する。
    // （ガードは廃止済み — パリィは一瞬の判定窓なので速度ペナルティ無し）
    let speed = speed
        * speed_scale
        * if combat_state == CombatState::Attacking {
            ATTACK_MOVE_SPEED_MULTIPLIER
        } else {
            1.0
        }
        * if matches!(
            combat_state,
            CombatState::CastingSkillA | CombatState::CastingSkillB
        ) {
            CAST_MOVE_SPEED_MULTIPLIER
        } else {
            1.0
        };

    let target_x = move_dir.x * speed * horizontal_speed_scale;
    let target_z = move_dir.z * speed * horizontal_speed_scale;

    // 接地判定は呼び出し側（player_move）で1回だけ行い、
    // コヨーテタイム・入力バッファ・登り中の免除を含めた
    // `jump_allowed` を受け取る。ここで再度レイを飛ばすと
    // 同じ結果を2回計算するだけでなく、猶予判定とずれる。

    // 移動入力が無い接地中は減速側を強めてドリフトを抑える。
    // 回避中はロールの勢いを殺さないよう従来の減速率を使う。
    let stopping =
        move_input.length_squared() == 0.0 && grounded && combat_state != CombatState::Dodging;
    let rate = if stopping {
        PLAYER_MOVEMENT_DECELERATION
    } else {
        PLAYER_MOVEMENT_ACCELERATION
    };
    let blend = 1.0 - (-rate * delta_secs).exp();

    velocity.x += (target_x - velocity.x) * blend;
    velocity.z += (target_z - velocity.z) * blend;

    if horizontal_speed_scale < 1.0 && move_dir.length_squared() > 0.0 {
        cap_horizontal_velocity(velocity, speed * horizontal_speed_scale);
    }

    // ごく小さい残存速度はゼロにスナップし、物理ソルバーとの間で
    // 微小な速度が残り続けるのを防ぐ。
    if stopping && Vec2::new(velocity.x, velocity.z).length() < PLAYER_MOVEMENT_STOP_SPEED_EPSILON {
        velocity.x = 0.0;
        velocity.z = 0.0;
    }

    if jump_allowed {
        let horizontal_speed = if move_dir.length() > 0.0 { speed } else { 0.0 };
        let jump_speed = if horizontal_speed >= PLAYER_MOVING_JUMP_BOOST_THRESHOLD {
            JUMP_SPEED * PLAYER_MOVING_JUMP_BOOST_MULTIPLIER
        } else {
            JUMP_SPEED
        };
        velocity.y = jump_speed;
    }

    Vec2::new(target_x, target_z)
}

// 実際のフレーム間移動量(物理ソルバー適用後の結果)から速度を推定し、
// 入力があるのに実速度が目標を大きく下回り続けた時だけログを出す。
// ブロック検出時の診断プローブ高さ。step_upの検出範囲(〜0.55m)より
// 上までカプセル全高をカバーする。
const MOVE_DEBUG_PROBE_HEIGHTS: [f32; 7] = [0.02, 0.08, 0.15, 0.3, 0.55, 0.8, 1.05];
const MOVE_DEBUG_PROBE_DISTANCE: f32 = 1.2;

fn log_blocked_probes(
    player_entity: Entity,
    position: Vec3,
    half_height: f32,
    yaw: f32,
    input: &PlayerNetworkInput,
    spatial_query: &SpatialQuery,
    names: &Query<&Name>,
) {
    // 移動方向を player_move と同じ計算で求める。
    let camera_rotation = Quat::from_rotation_y(yaw);
    let forward = camera_rotation * Vec3::NEG_Z;
    let right = camera_rotation * Vec3::X;
    let mut move_dir = Vec3::ZERO;
    if input.forward {
        move_dir += forward;
    }
    if input.backward {
        move_dir -= forward;
    }
    if input.left {
        move_dir -= right;
    }
    if input.right {
        move_dir += right;
    }
    let Some(direction) = Dir3::new(move_dir.normalize_or_zero()).ok() else {
        return;
    };

    let feet_y = position.y - half_height;
    let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
    for &probe_height in MOVE_DEBUG_PROBE_HEIGHTS.iter() {
        let origin = Vec3::new(position.x, feet_y + probe_height, position.z);
        let Some(hit) = ray_debug::cast_ray(
            spatial_query,
            origin,
            direction,
            MOVE_DEBUG_PROBE_DISTANCE,
            true,
            &filter,
        ) else {
            continue;
        };
        let name = names.get(hit.entity).map_or("?", |n| n.as_str());
        info!(
            "[MoveDebug] probe h={:.2}: hit dist={:.3} normal.y={:.2} collider={}",
            probe_height, hit.distance, hit.normal.y, name
        );
    }
}

fn record_move_debug(
    state: &mut MoveDebugState,
    position: Vec3,
    velocity: Vec3,
    desired_velocity: Vec2,
    delta_secs: f32,
    climbing: bool,
    contacts: Option<(&CollidingEntities, &Query<&Name>)>,
) -> bool {
    state.elapsed += delta_secs;
    let Some(last_pos) = state.last_pos else {
        state.last_pos = Some(position);
        return false;
    };
    state.last_pos = Some(position);

    let frame_distance = Vec2::new(position.x - last_pos.x, position.z - last_pos.z).length();
    state.heartbeat_distance += frame_distance;
    let actual_speed = frame_distance / delta_secs.max(f32::EPSILON);
    let desired_speed = desired_velocity.length();

    // 移動中は0.5秒ごとに速度を記録するハートビート。
    // 1フレームの瞬間速度ではなく窓内の平均速度を出し、
    // 「たまに遅い」が50%閾値を下回らない軽い減速でも確実に見える。
    if desired_speed > 1.0 && state.elapsed - state.last_heartbeat_at >= MOVE_DEBUG_LOG_INTERVAL_SEC
    {
        let window = (state.elapsed - state.last_heartbeat_at).max(f32::EPSILON);
        state.last_heartbeat_at = state.elapsed;
        let avg_speed = state.heartbeat_distance / window;
        state.heartbeat_distance = 0.0;
        // 目標の75%を下回る持続的な減速でも、実際に触れている
        // コライダー名を記録する。前方レイがメッシュ内部起点で
        // 検出漏れするケースを拾うため。
        let contact_info = if avg_speed < desired_speed * 0.75 {
            contacts.map(|(colliding, names)| {
                let mut contact_names: Vec<&str> = colliding
                    .0
                    .iter()
                    .filter_map(|entity| names.get(*entity).ok().map(|n| n.as_str()))
                    .collect();
                contact_names.sort_unstable();
                contact_names.dedup();
                contact_names.join(",")
            })
        } else {
            None
        };
        info!(
            "[MoveDebug] tick: pos=({:.2},{:.2},{:.2}) actual={:.2} desired={:.2} vy={:.2} climb={} contacts={}",
            position.x,
            position.y,
            position.z,
            avg_speed,
            desired_speed,
            velocity.y,
            climbing,
            contact_info.as_deref().unwrap_or("-")
        );
    }

    if desired_speed > 1.0 && actual_speed < desired_speed * MOVE_DEBUG_SLOW_RATIO {
        state.slow_frames += 1;
    } else {
        state.slow_frames = 0;
    }

    if state.slow_frames >= MOVE_DEBUG_SLOW_FRAMES
        && state.elapsed - state.last_log_at >= MOVE_DEBUG_LOG_INTERVAL_SEC
    {
        state.last_log_at = state.elapsed;
        info!(
            "[MoveDebug] blocked: pos=({:.2},{:.2},{:.2}) actual_speed={:.2} desired={:.2} vel=({:.2},{:.2},{:.2}) intent={:?} climb={}",
            position.x,
            position.y,
            position.z,
            actual_speed,
            desired_speed,
            velocity.x,
            velocity.y,
            velocity.z,
            desired_velocity,
            climbing
        );
        return true;
    }
    false
}

fn player_is_grounded(
    player_entity: Entity,
    translation: Vec3,
    half_height: f32,
    spatial_query: &SpatialQuery,
    names: Option<&Query<&Name>>,
) -> bool {
    let ray_origin = player_ground_ray_origin_with_height(translation, half_height);
    let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);

    if let Some(names) = names {
        ray_debug::cast_ray_predicate(
            spatial_query,
            ray_origin,
            Dir3::NEG_Y,
            PLAYER_GROUND_PROBE_DISTANCE,
            true,
            &filter,
            &|collider| names.get(collider).is_ok_and(is_player_walkable_surface),
        )
        .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)
    } else {
        ray_debug::cast_ray(
            spatial_query,
            ray_origin,
            Dir3::NEG_Y,
            PLAYER_GROUND_PROBE_DISTANCE,
            true,
            &filter,
        )
        .is_some_and(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)
    }
}

fn movement_facing_yaw(camera_yaw: f32, input: PlayerNetworkInput) -> Option<f32> {
    let local_direction = Vec3::new(
        input.right as i8 as f32 - input.left as i8 as f32,
        0.0,
        input.backward as i8 as f32 - input.forward as i8 as f32,
    )
    .normalize_or_zero();

    if local_direction == Vec3::ZERO {
        return None;
    }

    let world_direction = Quat::from_rotation_y(camera_yaw) * local_direction;

    Some((-world_direction.x).atan2(-world_direction.z))
}

// キネマティック移動の重力。Avian の既定 Gravity(-9.81)と同じ値を
// 物理から外れたプレイヤーへ自前で積分する。
const PLAYER_GRAVITY: f32 = 9.81;

/// MoveAndSlide の設定。skin_width は接地スナップ
/// (PLAYER_GROUND_HEIGHT_CORRECTION_DEADZONE = 0.01) より十分小さくし、
/// カプセルが床から浮いたまま安定するようにする。
fn move_and_slide_config() -> MoveAndSlideConfig {
    MoveAndSlideConfig {
        skin_width: 0.005,
        ..default()
    }
}

/// キネマティックキャラクターコントローラ相当の移動システム。
///
/// プレイヤーは `RigidBody::Kinematic` なので物理ソルバーは位置を
/// 更新しない。ここで Avian の `MoveAndSlide` に速度ベクトルを渡し、
/// 衝突面へのスライドを計算した結果の位置と射影後速度を
/// `Position`/`Transform`/`LinearVelocity` に書き戻す。
///
/// 動的剛体の頃は、でこぼこした地形メッシュの接触法線がソルバーの
/// インパルスとして水平速度を毎ステップ削り、ダッシュが半減していた。
/// move_and_slide は速度を接触面へ射影するだけなので、凹凸の多い床の
/// 上でも目標速度が維持される。
///
/// `LinearVelocity` は「次回 move_and_slide への入力速度」として
/// 射影後の速度を保持する。足音・アニメーション・step_up・
/// ground_stick など既存の速度参照はそのまま実速度を読める。
pub(in crate::gameplay) fn player_move_and_slide(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    move_and_slide: MoveAndSlide,
    mut players: Query<
        (
            Entity,
            &Collider,
            // MoveAndSlide が内部クエリで &Position を読むため、
            // ここでは読み取り専用にする。書き込みは Transform のみで、
            // transform_to_position が毎ティック Position へ同期する。
            &Position,
            &mut Transform,
            &mut LinearVelocity,
            Option<&mut CollidingEntities>,
        ),
        With<Player>,
    >,
) {
    if pause_menu.open {
        return;
    }

    let delta = time.delta();
    let config = move_and_slide_config();
    for (entity, collider, position, mut transform, mut velocity, colliding) in &mut players {
        // 重力はキネマティック化で物理適用から外れたため自前で積分する。
        // 接地中は move_and_slide の面への射影で垂直成分が消えるため
        // 実質的に床へ張り付く。ジャンプ上昇・落下・step_up の登りは
        // LinearVelocity.y に残った値がそのまま効く。
        let mut desired_velocity = velocity.0;
        desired_velocity.y -= PLAYER_GRAVITY * delta.as_secs_f32();

        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        // MoveDebug の contacts 表示を維持するため、ヒットした
        // コライダーを CollidingEntities に記録する。
        let mut contacts = CollidingEntities::default();
        let output = move_and_slide.move_and_slide(
            collider,
            position.0,
            transform.rotation,
            desired_velocity,
            delta,
            &config,
            &filter,
            |hit| {
                contacts.0.insert(hit.entity);
                crate::gameplay::physics_debug::record_move_and_slide_hit(hit.point, *hit.normal);
                MoveAndSlideHitResponse::Accept
            },
        );

        // 静止時に同じ座標を書き込むと Transform の change detection が立ち、
        // ボーン配下への GlobalTransform 伝播が毎ティック走る。
        // 位置が実際に変わった時だけ書き込む。
        if transform.translation != output.position {
            transform.translation = output.position;
        }
        velocity.0 = output.projected_velocity;
        if let Some(mut colliding) = colliding {
            colliding.0 = contacts.0;
        }
    }
}

/// move_and_slide の結果を Position にも反映する。
///
/// MoveAndSlide を SystemParam として持つシステム内では
/// `&mut Position` が取れない(B0001: MoveAndSlide 内部クエリが
/// `&Position` を読む)ため、書き込みは Transform のみに留め、
/// ここで別システムとして同期する。`PhysicsSystems::Writeback`
/// の `position_to_transform` が Changed<Position> を見て
/// Transform を Position の値で上書きするため、この同期を
/// Writeback より前に行わないと移動結果が毎ティック破棄される。
pub(in crate::gameplay) fn player_sync_position(
    mut players: Query<(&Transform, &mut Position), With<Player>>,
) {
    for (transform, mut position) in &mut players {
        // 変化がないのに Position を書き込むと Changed<Position> が立ち、
        // Writeback の Transform 上書きと伝播が毎ティック無駄に走る。
        if position.0 != transform.translation {
            position.0 = transform.translation;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_climb_speed_limit_caps_horizontal_momentum_only() {
        let mut velocity = LinearVelocity(Vec3::new(10.0, 1.0, 0.0));
        cap_horizontal_velocity(&mut velocity, 2.5);
        assert!((Vec2::new(velocity.x, velocity.z).length() - 2.5).abs() < f32::EPSILON);
        assert_eq!(velocity.y, 1.0);

        let mut slower = LinearVelocity(Vec3::new(1.0, 1.0, 0.0));
        cap_horizontal_velocity(&mut slower, 2.5);
        assert_eq!(slower.x, 1.0);
        assert_eq!(slower.y, 1.0);
    }

    #[test]
    fn movement_facing_tracks_direction_and_keeps_forward_locomotion_animation() {
        assert_eq!(
            super::super::animation::select_player_animation(CombatState::Idle, 1.5, true,),
            super::super::animation::PlayerAnimationKind::Walk
        );

        assert_eq!(
            super::super::animation::select_player_animation(CombatState::Idle, DASH_SPEED, true,),
            super::super::animation::PlayerAnimationKind::Sprint
        );

        let right = PlayerNetworkInput {
            right: true,
            ..default()
        };

        let left = PlayerNetworkInput {
            left: true,
            ..default()
        };

        let forward_right = PlayerNetworkInput {
            forward: true,
            right: true,
            ..default()
        };

        assert!(
            (movement_facing_yaw(0.0, right).unwrap() + std::f32::consts::FRAC_PI_2).abs()
                < f32::EPSILON
        );

        assert!(
            (movement_facing_yaw(0.0, left).unwrap() - std::f32::consts::FRAC_PI_2).abs()
                < f32::EPSILON
        );

        assert!(
            (movement_facing_yaw(0.0, forward_right).unwrap() + std::f32::consts::FRAC_PI_4).abs()
                < f32::EPSILON
        );

        assert_eq!(
            movement_facing_yaw(0.0, PlayerNetworkInput::default()),
            None
        );
    }

    #[test]
    fn jump_state_keeps_coyote_and_buffer_windows() {
        let mut state = PlayerJumpState::default();
        let dt = 1.0 / 60.0;

        // 接地中はコヨーテが満タンに維持される。
        let (coyote, buffer) = tick_jump_state(&mut state, true, false, dt);
        assert!(coyote);
        assert!(!buffer);

        // 接地中にジャンプ押下 → バッファが立つ。
        let (_, buffer) = tick_jump_state(&mut state, true, true, dt);
        assert!(buffer);

        // そのまま空中へ：バッファは減衰するが猶予内は残る。
        let mut frames_air = 0;
        loop {
            let (coyote, buffer) = tick_jump_state(&mut state, false, false, dt);
            frames_air += 1;
            if coyote && buffer {
                break;
            }
            assert!(frames_air < 60, "coyote/buffer should overlap briefly");
        }
        // コヨーテ(0.12s)より長く空中にいると資格を失う。
        let mut expired = false;
        for _ in 0..30 {
            let (coyote, _) = tick_jump_state(&mut state, false, false, dt);
            if !coyote {
                expired = true;
                break;
            }
        }
        assert!(expired);
    }

    #[test]
    fn jump_state_buffer_allows_late_grounded_jump() {
        let mut state = PlayerJumpState::default();
        let dt = 1.0 / 60.0;

        // 空中でジャンプを押す（バッファのみ）。
        let (coyote, buffer) = tick_jump_state(&mut state, false, true, dt);
        assert!(!coyote);
        assert!(buffer);

        // 0.1秒後に着地：バッファが残っていればコヨーテと共に
        // ジャンプ資格が成立する（入力の取りこぼし防止）。
        for _ in 0..6 {
            tick_jump_state(&mut state, false, false, dt);
        }
        let (coyote, buffer) = tick_jump_state(&mut state, true, false, dt);
        assert!(coyote);
        assert!(buffer);
    }
}
