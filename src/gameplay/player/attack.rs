use crate::gameplay::breakable::{BreakableBarrel, BreakableLifetime};
use crate::gameplay::fx::particles::{FxAssets, FxKind, spawn_effect};
use crate::gameplay::dragon::crystal::BreakableCrystal;
use crate::gameplay::{Difficulty, Dragon, GameplayEntity};
use crate::gameplay::character::Character;
use crate::gameplay::character::damage::{
    AttackHits, Team, ZoneFacing, apply_zone_damage,
};
use crate::gameplay::combat::{CombatState, GuardLevel};
use crate::gameplay::run_stats::RunStats;
use crate::gameplay::sound::{play_ice_sword_fly, play_sword_guard, play_sword_swing};
use crate::menu::settings::GameSettings;
use bevy::prelude::*;

// ============================================================================
// 攻撃定数
// ============================================================================

pub const HOMING_SWORD_DAMAGE: i32 = 25;
pub const SWORD_ATTACK_DAMAGE: i32 = 15;
pub const COMBO_WINDOW: f32 = 0.9;

/// コンボ段階(1〜3)に対応する攻撃ダメージ。
/// HUDのコンボ表示でも同じ値を使うため共有化している。
pub(crate) fn combo_attack_damage(combo_step: u8) -> i32 {
    match combo_step {
        1 => SWORD_ATTACK_DAMAGE,
        2 => 18,
        _ => 22,
    }
}
pub const HOMING_SWORD_DURATION: f32 = 1.2;
/// 近接攻撃1振りの全体尺（秒）。
/// 振り→戻りをゆっくり読めるよう 0.45s に設定
/// （0.3s では戻りが一瞬で「振った」感が出なかった）。
pub const SWORD_ATTACK_DURATION: f32 = 0.45;

/// 近接攻撃ゾーンのヒット半径（剣の位置を中心とする）。
pub const SWORD_ATTACK_RADIUS: f32 = 2.5;
/// 近接攻撃が命中する正面コーンの半角（ラジアン）。
/// これを超えて背後・真横にいる敵には当たらない（向きを変えれば届く）。
pub const SWORD_ATTACK_FACING_ANGLE: f32 = 1.1;
/// 近接ゾーン（と剣メッシュ）をプレイヤーの前方に配置する距離。
pub const SWORD_ATTACK_FORWARD_OFFSET: f32 = 1.0;
pub const SWORD_ATTACK_HEIGHT_OFFSET: f32 = 1.0;
const SWORD_ATTACK_SIDE_OFFSET: f32 = 1.25;
/// スイングが終わり手元へ戻り始める進行度。
/// 0.8 だと戻りが全体の2割（0.06s）しかなく一瞬で戻って見えたため、
/// 0.6 にして戻りフェーズを全体の4割（約0.18s）確保する。
pub(crate) const SWORD_ATTACK_RETURN_START: f32 = 0.6;

/// 滑らかな加減速カーブ（smoothstep）。
/// 振り始め・戻り終わりで速度0になるよう両端を緩やかにする。
fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// 各追尾剣のヒット半径（剣の位置を中心とする）。
pub const HOMING_SWORD_HIT_RADIUS: f32 = 1.5;
/// ホーミング剣が敵ではなく木箱を優先して狙う距離（対象位置からの半径）。
pub const HOMING_SWORD_BARREL_PRIORITY_RADIUS: f32 = 3.0;
/// ロック対象がいない時に剣が飛んでいく「視線の先」の距離。
pub const HOMING_SWORD_FREE_RANGE: f32 = 15.0;
/// ホーミング剣がドラゴンを狙う時の照準高さ（ドラゴン原点=足元からのオフセット）。
/// 胴体中央あたりを指すようにする。
const HOMING_DRAGON_AIM_HEIGHT: f32 = 5.0;
/// ホーミング剣がクリスタルを狙う時の照準高さ（底面原点からのオフセット）。
const HOMING_CRYSTAL_AIM_HEIGHT: f32 = 2.0;

// 剣エンティティはトランスフォーム駆動のヒットゾーン表示であり、物理ボディではない。

#[derive(Component)]
pub struct HomingSword {
    pub target: Entity,

    /// ロック対象がいない時の飛行終点（ワールド座標）。
    /// Some の場合はエンティティを追わずこの点へ向かって
    /// 弧を描かず一直線に飛ぶ（ダメージは `target`＝プレイヤーに
    /// 限定されるため実質不発）。
    pub free_flight_target: Option<Vec3>,

    /// アニメーションタイマー
    pub timer: Timer,

    /// 弧の高さ
    pub arc_radius: f32,

    /// 剣がスポーンした位置
    pub start_position: Vec3,

    /// ベジェ曲線に使う制御点
    pub control_position: Vec3,

    /// 左右のオフセット（-1 / 0 / +1）
    pub side_offset: f32,

    /// ダメージ値
    pub damage: i32,

    /// この剣がすでにヒットした敵（対象ごとに1回のみ）。
    pub hit: AttackHits,
}

#[derive(Component)]
pub struct SwordAttack {
    pub timer: Timer,
    pub damage: i32,

    /// この攻撃がすでにヒットした敵（対象ごとに1回のみ）。
    pub hit: AttackHits,

    /// この振りでコンボを進め済みか（1振りにつき1回だけ）。
    /// 空振りではコンボが増えないよう、実際にダメージが入った時だけ立てる。
    pub combo_registered: bool,
}

pub(crate) fn sword_attack_offset(progress: f32) -> Vec3 {
    let return_start = SWORD_ATTACK_RETURN_START;
    if progress <= return_start {
        let swing_progress = ease_in_out((progress / return_start).clamp(0.0, 1.0));
        let side = -SWORD_ATTACK_SIDE_OFFSET + 2.0 * SWORD_ATTACK_SIDE_OFFSET * swing_progress;
        let forward =
            SWORD_ATTACK_FORWARD_OFFSET + 0.9 * (std::f32::consts::PI * swing_progress).sin();

        Vec3::new(side, SWORD_ATTACK_HEIGHT_OFFSET, -forward)
    } else {
        let return_progress =
            ease_in_out(((progress - return_start) / (1.0 - return_start)).clamp(0.0, 1.0));
        let slash_end = Vec3::new(
            SWORD_ATTACK_SIDE_OFFSET,
            SWORD_ATTACK_HEIGHT_OFFSET,
            -SWORD_ATTACK_FORWARD_OFFSET,
        );
        let hand_position = Vec3::new(0.45, SWORD_ATTACK_HEIGHT_OFFSET, -0.2);
        slash_end.lerp(hand_position, return_progress)
    }
}

/// 追尾する氷の剣を1本スポーンする。
///
/// 剣は：
/// 1. プレイヤーの後方に現れる。
/// 2. インデックスに応じて左右にわずかにオフセットされる。
/// 3. 曲線のベジェ軌道に沿って移動する。
/// 4. ターゲットで終わる。
///
pub fn spawn_homing_sword(
    commands: &mut Commands,
    asset_server: &Res<AssetServer>,
    player_transform: &Transform,
    target_entity: Entity,
    sword_index: usize,
    free_flight_target: Option<Vec3>,
) {
    let sword_scene = asset_server.load(GltfAssetLabel::Scene(0).from_asset("3d/sword.glb"));

    // ------------------------------------------------------------
    // プレイヤー周りの剣の位置
    // ------------------------------------------------------------

    let side_offset = match sword_index {
        0 => -0.8,
        1 => 0.0,
        2 => 0.8,
        _ => 0.0,
    };

    // プレイヤーの後方にスポーン
    let spawn_position = player_transform.translation
        + player_transform.back() * 1.5
        + player_transform.right() * side_offset
        + player_transform.up() * 0.6;
    commands.spawn((
        // 重要：
        // これがないとGLTFシーンは読み込まれるが、
        // スポーンしたエンティティに実際には取り付けられない。
        WorldAssetRoot(sword_scene),
        GameplayEntity,
        Transform {
            translation: spawn_position,
            scale: Vec3::splat(0.5),
            ..default()
        },
        GlobalTransform::default(),
        HomingSword {
            target: target_entity,
            free_flight_target,

            timer: Timer::from_seconds(HOMING_SWORD_DURATION, TimerMode::Once),

            // 弧の高さ
            arc_radius: 2.5,

            start_position: spawn_position,

            // 一時的な制御位置。
            //
            // 実際のターゲット位置は更新時に計算される。
            control_position: spawn_position,

            side_offset,

            damage: HOMING_SWORD_DAMAGE,

            // ダメージは物理コリジョンではなく update_homing_swords 内の
            // 攻撃ゾーンチェック（apply_zone_damage）で適用される。damage.rs を参照。
            hit: AttackHits {
                targets: Vec::new(),
            },
        },
    ));
}

/// すべての追尾する氷の剣を更新する。
///
/// 二次ベジェ曲線を使う：
///
/// P0 = 開始位置
/// P1 = 制御点
/// P2 = ターゲット位置
///
/// これにより、ターゲットへ直進するのではなく
/// 見た目の弧を描く動きになる。
pub fn update_homing_swords(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    difficulty: Res<Difficulty>,
    mut sword_query: Query<(Entity, &mut Transform, &mut HomingSword)>,
    transform_query: Query<&Transform, Without<HomingSword>>,
    mut characters: Query<(Entity, &mut Character, &GlobalTransform)>,
    barrels: Query<(&GlobalTransform, &BreakableBarrel), Without<BreakableLifetime>>,
    dragon_marker: Query<&Dragon>,
    crystals: Query<&BreakableCrystal>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
) {
    // 追尾剣は他のゲームワールドと共に凍結する（[B3]）。
    if pause_menu.open {
        return;
    }

    for (entity, mut transform, mut homing) in sword_query.iter_mut() {
        homing.timer.tick(time.delta());

        // ロック対象がいない剣は、発動時に決めた「視線の先」の
        // 固定点まで一直線に飛ぶ（追尾も木箱優先もホーミングもなし）。
        let free_flight = homing.free_flight_target.is_some();
        let target_position = if let Some(point) = homing.free_flight_target {
            point
        } else {
            // --------------------------------------------------------
            // ターゲットのトランスフォームを取得
            // --------------------------------------------------------

            let Ok(target_transform) = transform_query.get(homing.target) else {
                commands.entity(entity).despawn();
                continue;
            };

            let mut target_position = target_transform.translation;

            // 照準の高さ補正：ドラゴンは原点=足元なので胴体中央へ、
            // クリスタルは底面原点なので少し上へ狙う。
            // （そのままだとドラゴンの足元の地面を狙っているように見える）
            if dragon_marker.get(homing.target).is_ok() {
                target_position.y += HOMING_DRAGON_AIM_HEIGHT;
            } else if crystals.get(homing.target).is_ok() {
                target_position.y += HOMING_CRYSTAL_AIM_HEIGHT;
            }

            // ホーミング対象の近くに破壊可能な木箱があれば、そちらを優先して狙う。
            let mut best_barrel: Option<(f32, Vec3)> = None;
            for (barrel_transform, barrel) in &barrels {
                if barrel.broken {
                    continue;
                }
                let barrel_position = barrel_transform.translation() + Vec3::Y * 0.5;
                let distance = barrel_position.distance(target_position);
                if distance <= HOMING_SWORD_BARREL_PRIORITY_RADIUS
                    && best_barrel.is_none_or(|(best, _)| distance < best)
                {
                    best_barrel = Some((distance, barrel_position));
                }
            }
            if let Some((_, barrel_position)) = best_barrel {
                target_position = barrel_position;
            }
            target_position
        };

        // --------------------------------------------------------
        // 進行度：0.0 -> 1.0
        // --------------------------------------------------------

        let progress = homing.timer.fraction();

        // --------------------------------------------------------
        // ベジェの制御点を構築
        // --------------------------------------------------------

        //
        // 剣の開始位置からターゲットへの方向。
        //
        let travel_direction = (target_position - homing.start_position).normalize_or_zero();

        // 上方向
        let up = Vec3::Y;

        // 横方向。
        //
        // 3本の剣がわずかに異なる軌道を描くようにするために使う。
        let side = if travel_direction.length_squared() > 0.001 {
            travel_direction.cross(up).normalize_or_zero()
        } else {
            Vec3::X
        };

        // 開始とターゲットの中間点
        let middle = homing.start_position + (target_position - homing.start_position) * 0.5;

        // 弧を作る。
        //
        // 中央の剣は主に上向きに進む。
        // 両側の剣にはさらに横方向のオフセットが加わる。
        homing.control_position = middle + up * homing.arc_radius + side * homing.side_offset * 1.5;

        // --------------------------------------------------------
        // 二次ベジェ
        // --------------------------------------------------------

        let p0 = homing.start_position;
        let p1 = homing.control_position;
        let p2 = target_position;

        // 自由飛行（ロックなし）は開始点→目標点の一直線。
        // ロック時は従来通り二次ベジェで弧を描く。
        let position = if free_flight {
            p0.lerp(p2, progress)
        } else {
            let one_minus_t = 1.0 - progress;
            one_minus_t * one_minus_t * p0
                + 2.0 * one_minus_t * progress * p1
                + progress * progress * p2
        };

        transform.translation = position;

        // --------------------------------------------------------
        // 攻撃ゾーンチェック
        // --------------------------------------------------------
        // 剣の位置の届く範囲にいる敵にダメージ。
        // 剣ごとに対象1体につき1回（damage.rs の apply_zone_damage を参照）。
        // 難易度によるダメージ補正（適用時に一括で行う）。
        let damage = difficulty.player_damage(homing.damage);
        let target = homing.target;
        // 追尾剣は「狙った対象にだけ」ダメージを与える。
        // 狙っていない敵（ドラゴンの巨大なヒットボックスに
        // 剣の経路がかかった場合など）には当たらない。
        apply_zone_damage(
            &mut homing.hit,
            position,
            HOMING_SWORD_HIT_RADIUS,
            damage,
            Team::Player,
            None,
            Some(target),
            &mut characters,
        );

        // --------------------------------------------------------
        // 剣の回転
        // --------------------------------------------------------

        // 曲線上の次の点を計算する。
        //
        // これにより剣は実際に飛んでいる方向へ回転できる。
        let next_progress = (progress + 0.01).min(1.0);

        let next_position = if free_flight {
            p0.lerp(p2, next_progress)
        } else {
            let next_one_minus_t = 1.0 - next_progress;
            next_one_minus_t * next_one_minus_t * p0
                + 2.0 * next_one_minus_t * next_progress * p1
                + next_progress * next_progress * p2
        };

        let direction = (next_position - position).normalize_or_zero();

        if direction.length_squared() > 0.001 {
            transform.look_to(direction, Vec3::Y);
        }

        // --------------------------------------------------------
        // 完了
        // --------------------------------------------------------

        if homing.timer.is_finished() {
            // 剣がターゲットに正確に到達するようにする。
            transform.translation = target_position;

            play_ice_sword_fly(&sound_assets, &sound_settings, &audio);

            commands.entity(entity).despawn();
        }
    }
}

/// 左クリックで剣を前方に振り、正面の敵を斬る。
pub fn handle_normal_attack(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    capture_lock: Res<crate::gameplay::CaptureInputLock>,
    mut query: Query<(Entity, &mut Character), With<crate::gameplay::Player>>,
    mut commands: Commands,
    held_swords: Query<(Entity, &super::weapon::HeldSword)>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
) {
    // ポーズメニュー中・キャプチャ中は攻撃しない（[B3]）。
    if pause_menu.open || capture_lock.is_locked() {
        return;
    }

    for (player, mut character) in &mut query {
        // アイドル状態かつクールダウン完了時のみ攻撃を許可
        if character.combat_state != CombatState::Idle || character.attack_cooldown > 0.0 {
            continue;
        }

        if mouse_buttons.just_pressed(MouseButton::Left) {
            let Some((sword, _)) = held_swords.iter().find(|(_, held)| held.player == player)
            else {
                warn!("[Attack] Cannot attack before the right-hand sword is attached");
                continue;
            };

            // コンボは「実際に敵へ当たった時」に update_sword_attacks が
            // 進める。ここでは次段階のダメージだけを先に決めておく。
            let next_step = (character.combo_step + 1).min(3).max(1);
            character.combat_state = CombatState::Attacking;
            character.attack_cooldown = character.attack_max_cooldown;

            // 剣を振る音を再生
            play_sword_swing(&sound_assets, &sound_settings, &audio);

            commands.entity(sword).insert(SwordAttack {
                timer: Timer::from_seconds(SWORD_ATTACK_DURATION, TimerMode::Once),
                damage: combo_attack_damage(next_step),
                hit: AttackHits {
                    targets: Vec::new(),
                },
                combo_registered: false,
            });
        }
    }
}

/// 剣を前方へ振って敵に当て、振り終わりに手元へ戻す。
///
/// 剣の見た目は「手のボーンの子」でありながら、攻撃中はワールド空間の
/// 斬撃アーク（ダメージゾーンと同じ軌道）へ変換してローカル姿勢を書き込む。
/// これによりアニメーションクリップ無しでも「持ったまま大きく振り抜く」
/// 動きになる。終了時はローカル姿勢を恒等へ戻して手の位置に復帰する。
pub fn update_sword_attacks(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    difficulty: Res<Difficulty>,
    mut attack_query: Query<
        (
            Entity,
            &mut Transform,
            &mut SwordAttack,
            &super::weapon::HeldSword,
            &ChildOf,
        ),
        Without<HomingSword>,
    >,
    player_query: Query<
        &Transform,
        (
            With<crate::gameplay::Player>,
            Without<SwordAttack>,
            Without<super::weapon::HeldSword>,
        ),
    >,
    hand_globals: Query<&GlobalTransform>,
    mut characters: Query<(Entity, &mut Character, &GlobalTransform)>,
    mut run_stats: Option<ResMut<RunStats>>,
) {
    // ポーズメニュー中はゲームワールド時間が止まる（[B3]）：
    // 攻撃タイマーを動かし続けてはいけない（振りモーションが
    // ポーズメニューの裏で期限切れになる）。
    if pause_menu.open {
        return;
    }

    for (entity, mut transform, mut attack, held_sword, child_of) in attack_query.iter_mut() {
        attack.timer.tick(time.delta());

        let progress = attack.timer.fraction();
        let is_swinging = progress <= SWORD_ATTACK_RETURN_START;

        let mut zone_center = transform.translation;
        let mut world_rotation = Quat::IDENTITY;
        let mut has_pose = false;

        if let Ok(player_transform) = player_query.get(held_sword.player) {
            let local_offset = sword_attack_offset(progress);
            let mut center =
                player_transform.translation + player_transform.rotation * local_offset;

            let swing_progress = ease_in_out((progress / SWORD_ATTACK_RETURN_START).clamp(0.0, 1.0));
            // 戻りフェーズの角度は実際の手の姿勢へブレンドするため、
            // ここではスイング終端角を保持する（直後の return ブロックで上書き）。
            // スイング側の終端値も SWORD_SWING_ANGLE に一致するので連続する。
            let swing_angle = if is_swinging {
                (swing_progress - 0.5) * super::weapon::SWORD_SWING_ANGLE * 2.0
            } else {
                super::weapon::SWORD_SWING_ANGLE
            };
            world_rotation = player_transform.rotation * Quat::from_rotation_y(swing_angle);

            // 復帰フェーズは固定の手位置ではなく実際の手のワールド位置へ
            // ブレンドし、終了時のスナップを目立たなくする。
            if progress > SWORD_ATTACK_RETURN_START {
                if let Ok(hand_global) = hand_globals.get(child_of.parent()) {
                    let return_progress = ease_in_out(
                        ((progress - SWORD_ATTACK_RETURN_START)
                            / (1.0 - SWORD_ATTACK_RETURN_START))
                            .clamp(0.0, 1.0),
                    );
                    center = center.lerp(hand_global.translation(), return_progress);
                    // 角度もスイング終端姿勢から手ボーンの実姿勢へ
                    // 徐々にブレンドし、終了時のidentityリセットで
                    // 姿勢が飛ばないようにする。
                    let swing_end_rotation = player_transform.rotation
                        * Quat::from_rotation_y(super::weapon::SWORD_SWING_ANGLE);
                    world_rotation = swing_end_rotation.slerp(hand_global.rotation(), return_progress);
                }
            }

            zone_center = center;
            has_pose = true;
        }

        // ワールド空間の目標姿勢を手ボーンのローカルへ変換して書き込む。
        // ボーンの向きに依存しないので、どんなリグでも同じ斬撃が見える。
        if has_pose {
            if let Ok(hand_global) = hand_globals.get(child_of.parent()) {
                let desired = Mat4::from_scale_rotation_translation(
                    Vec3::ONE,
                    world_rotation,
                    zone_center,
                );
                let local = hand_global.to_matrix().inverse() * desired;
                let (scale, rotation, translation) = local.to_scale_rotation_translation();
                transform.translation = translation;
                transform.rotation = rotation;
                transform.scale = scale;
            }
        }

        // 斬りつけ中に剣の周囲へいる敵全員に、それぞれ一度だけダメージを与える。
        // 正面コーン外の敵は対象外（向きを変えれば当てられる）。
        if is_swinging {
            // 難易度によるダメージ補正（適用時に一括で行う）。
            let damage = difficulty.player_damage(attack.damage);
            let facing = player_query.get(held_sword.player).ok().map(|player_transform| {
                ZoneFacing {
                    origin: player_transform.translation,
                    forward: player_transform.rotation * Vec3::NEG_Z,
                    max_angle: SWORD_ATTACK_FACING_ANGLE,
                }
            });
            let hits_before = attack.hit.targets.len();
            apply_zone_damage(
                &mut attack.hit,
                zone_center,
                SWORD_ATTACK_RADIUS,
                damage,
                Team::Player,
                facing,
                None,
                &mut characters,
            );

            // この振りで初めて敵へ当たった時だけコンボを進める。
            // 空振りでは combo_step/combo_timer を更新しないので、
            // HUDのコンボ表示も最大コンボ記録も「当たり」だけを数える。
            if !attack.combo_registered && attack.hit.targets.len() > hits_before {
                attack.combo_registered = true;
                if let Ok((_, mut character, _)) = characters.get_mut(held_sword.player) {
                    character.combo_step = (character.combo_step + 1).min(3);
                    character.combo_timer = COMBO_WINDOW;
                    if let Some(stats) = run_stats.as_deref_mut() {
                        stats.record_max_combo(character.combo_step);
                    }
                }
            }
        }

        if attack.timer.is_finished() {
            commands.entity(entity).remove::<SwordAttack>();
            // ローカル姿勢を恒等へ戻し、剣を手の位置へ復帰させる。
            transform.translation = Vec3::ZERO;
            transform.rotation = Quat::IDENTITY;
            transform.scale = Vec3::ONE;

            // 戦闘状態をIdleにリセットする。
            if let Ok((_, mut character, _)) = characters.get_mut(held_sword.player) {
                if character.combat_state == CombatState::Attacking {
                    character.combat_state = CombatState::Idle;
                }
            }
        }
    }
}

// ============================================================================
// 剣振りに連動する腕振り
// ============================================================================
//
// 剣の見た目は手ボーン（Hand_R）の子をワールド空間へ変換して振っているが、
// 腕のボーン自体は locomotion アニメーションのままだった。
// ここでは UpperArm_R / LowerArm_R のローカル回転へ「追加デルタ」を
// PostUpdate（アニメーション評価の後・Transform伝播の前）で重ね、
// 肩と肘が剣に合わせて動くようにする。アニメーションの出力を
// 上書きはしないので、振り終われば係数0で自然に元のポーズへ戻る。

/// 腕振りに使う右腕ボーン。プレイヤーごとに一度だけ解決して保持する。
#[derive(Component)]
pub struct SwordArmBones {
    pub upper_arm: Entity,
    pub lower_arm: Entity,
}

/// UpperArm_R / LowerArm_R をプレイヤーの子孫から探して登録する。
/// GLTFの子階層は非同期で揃うため、見つかるまで毎フレーム再試行する
/// （attach_sword_to_right_hand と同じ方式）。
pub fn resolve_sword_arm_bones(
    mut commands: Commands,
    players: Query<
        (Entity, &Children),
        (With<crate::gameplay::Player>, Without<SwordArmBones>),
    >,
    children_query: Query<&Children>,
    name_query: Query<&Name>,
) {
    let find_one = |wanted: &str, roots: &[Entity]| -> Option<Entity> {
        let found = super::weapon::find_named_descendants(
            roots,
            wanted,
            |entity| {
                children_query
                    .get(entity)
                    .map(|children| children.iter().collect())
                    .unwrap_or_default()
            },
            |entity, name| {
                name_query
                    .get(entity)
                    .is_ok_and(|n| n.as_str() == name)
            },
        );
        (found.len() == 1).then(|| found[0])
    };

    for (player, children) in &players {
        let roots: Vec<Entity> = children.iter().collect();
        let (Some(upper_arm), Some(lower_arm)) =
            (find_one("UpperArm_R", &roots), find_one("LowerArm_R", &roots))
        else {
            continue;
        };
        commands.entity(player).insert(SwordArmBones {
            upper_arm,
            lower_arm,
        });
    }
}

/// 肩の水平振り（剣のスイング角に比例）。
const ARM_YAW_SCALE: f32 = 0.7;
/// 振り抜き中に腕を前へ上げる角度の最大値。
const ARM_PITCH_ANGLE: f32 = 0.5;
/// 肘の曲げの最大値。
const ELBOW_BEND: f32 = 0.5;

/// 剣の振りに合わせて右腕を追加回転させる。
/// 呼び出しは PostUpdate の AnimationSystems 以降・
/// TransformSystems::Propagate 以前に行うこと。
pub fn animate_sword_arm_swing(
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    attacks: Query<(&SwordAttack, &super::weapon::HeldSword)>,
    arm_bones: Query<&SwordArmBones>,
    players: Query<&Transform, With<crate::gameplay::Player>>,
    globals: Query<&GlobalTransform>,
    mut bones: Query<(&ChildOf, &mut Transform), Without<crate::gameplay::Player>>,
) {
    if pause_menu.open {
        return;
    }

    for (attack, held) in &attacks {
        let Ok(arm) = arm_bones.get(held.player) else {
            continue;
        };
        let Ok(player_transform) = players.get(held.player) else {
            continue;
        };

        let progress = attack.timer.fraction();
        // スイング中は振り抜きに合わせて腕を振り、戻りフェーズでは
        // 係数を0へ減衰させてアニメーションのポーズへ戻す。
        let swing = if progress <= SWORD_ATTACK_RETURN_START {
            ease_in_out(progress / SWORD_ATTACK_RETURN_START)
        } else {
            1.0 - ease_in_out(
                (progress - SWORD_ATTACK_RETURN_START) / (1.0 - SWORD_ATTACK_RETURN_START),
            )
        };
        if swing <= 0.001 {
            continue;
        }

        // プレイヤー空間での腕振り：水平斬撃に合わせて肩をヨーで振り、
        // 振り抜きの山で肘を伸ばす。ワールド空間のデルタとして合成し、
        // 各ボーンの親ワールド姿勢を介してローカル回転へ変換する。
        let yaw = (swing * 2.0 - 1.0) * super::weapon::SWORD_SWING_ANGLE * ARM_YAW_SCALE;
        let pitch = (std::f32::consts::PI * swing).sin() * ARM_PITCH_ANGLE;
        let player_rot = player_transform.rotation;
        let world_delta = player_rot
            * Quat::from_rotation_y(yaw)
            * Quat::from_rotation_x(-pitch)
            * player_rot.inverse();
        let elbow_delta = player_rot
            * Quat::from_rotation_x(ELBOW_BEND * swing)
            * player_rot.inverse();

        for (bone, extra) in [(arm.upper_arm, None), (arm.lower_arm, Some(elbow_delta))] {
            let Ok((child_of, mut transform)) = bones.get_mut(bone) else {
                continue;
            };
            let Ok(parent_global) = globals.get(child_of.parent()) else {
                continue;
            };
            let parent_rot = parent_global.rotation();
            let mut local_delta = parent_rot.inverse() * world_delta * parent_rot;
            if let Some(extra) = extra {
                local_delta = local_delta * (parent_rot.inverse() * extra * parent_rot);
            }
            transform.rotation = local_delta * transform.rotation;
        }
    }
}

#[cfg(test)]
mod sword_attack_tests {
    use super::*;
    use crate::gameplay::PauseMenuState;

    #[test]
    fn sword_sweeps_across_the_front_and_returns_to_the_hand() {
        let start = sword_attack_offset(0.0);
        let middle = sword_attack_offset(SWORD_ATTACK_RETURN_START / 2.0);
        let end = sword_attack_offset(SWORD_ATTACK_RETURN_START);
        let hand = sword_attack_offset(1.0);

        assert!(start.x < 0.0);
        assert!(middle.x.abs() < f32::EPSILON);
        assert!(end.x > 0.0);
        assert!(middle.z < start.z);
        assert!(middle.z < end.z);
        assert_eq!(hand, Vec3::new(0.45, SWORD_ATTACK_HEIGHT_OFFSET, -0.2));
    }

    /// 持ったまま振る剣攻撃：斬撃ゾーンはプレイヤー正面の弧にあり、
    /// 正面の敵にだけダメージが入ることをECSごと検証する。
    #[test]
    fn sword_attack_hits_only_enemies_inside_the_front_arc() {
        let mut app = App::new();
        app.init_resource::<Time<()>>()
            .insert_resource(PauseMenuState::default())
            .init_resource::<Difficulty>()
            .add_systems(Update, update_sword_attacks);

        // プレイヤー：回転なし＝正面は -Z。
        let player = app
            .world_mut()
            .spawn((
                crate::gameplay::Player,
                Transform::from_xyz(0.0, 0.0, 0.0),
                GlobalTransform::from_xyz(0.0, 0.0, 0.0),
            ))
            .id();

        // 手のボーン相当（剣の親）。ワールド位置はプレイヤー前方の腰あたり。
        let hand = app
            .world_mut()
            .spawn(GlobalTransform::from_xyz(0.0, 1.0, -0.4))
            .id();

        // 振り途中（進行度0.4＝スイング中央）の剣エンティティ。
        app.world_mut().spawn((
            SwordAttack {
                timer: Timer::from_seconds(SWORD_ATTACK_DURATION, TimerMode::Once),
                damage: 10,
                hit: AttackHits {
                    targets: Vec::new(),
                },
                combo_registered: false,
            },
            super::super::weapon::HeldSword { player },
            ChildOf(hand),
            Transform::default(),
            GlobalTransform::default(),
        ));

        // 敵3体：正面（ヒットするはず）、斜め後ろ（半径内だが正面コーン外）、
        // 真後ろ（半径内だが正面と逆）。
        // ゾーン中心は進行度0.4でおよそ (0, 1.0, -1.9)、半径 2.5。
        let front = app
            .world_mut()
            .spawn((
                Character::new(100, 100, 0, 0, 0, Vec3::ONE, Team::Enemy),
                GlobalTransform::from_xyz(0.0, 1.0, -1.9),
            ))
            .id();
        let side = app
            .world_mut()
            .spawn((
                Character::new(100, 100, 0, 0, 0, Vec3::ONE, Team::Enemy),
                GlobalTransform::from_xyz(2.0, 1.0, 0.5),
            ))
            .id();
        let behind = app
            .world_mut()
            .spawn((
                Character::new(100, 100, 0, 0, 0, Vec3::ONE, Team::Enemy),
                GlobalTransform::from_xyz(0.0, 1.0, 0.5),
            ))
            .id();

        // タイマーを進行度0.4（スイング中央）まで進めて1フレーム実行。
        app.world_mut()
            .resource_mut::<Time<()>>()
            .advance_by(std::time::Duration::from_secs_f32(0.12));
        app.update();

        let damage_of = |app: &App, entity: Entity| {
            app.world()
                .get::<Character>(entity)
                .unwrap()
                .damage_detection_total
        };
        assert_eq!(damage_of(&app, front), 10);
        assert_eq!(damage_of(&app, side), 0);
        assert_eq!(damage_of(&app, behind), 0);
    }
}

/// プレイヤーのガードを処理する。
/// 押している間ガードをチャージし、離すとガード状態を解除する。
pub fn handle_guard(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    time: Res<Time>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    capture_lock: Res<crate::gameplay::CaptureInputLock>,
    mut query: Query<&mut Character, With<crate::gameplay::Player>>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
) {
    // ガードチャージはゲームワールド時間なので、ポーズメニューで止まる（[B3]）。
    // キャプチャ中もユーザー入力を無視する。
    if pause_menu.open || capture_lock.is_locked() {
        return;
    }

    for mut character in &mut query {
        // アイドル状態かすでにガード中の場合のみガードを許可
        if character.combat_state != CombatState::Idle
            && character.combat_state != CombatState::Guarding
        {
            continue;
        }

        if mouse_buttons.pressed(MouseButton::Right) {
            character.combat_state = CombatState::Guarding;

            // 時間経過でガードをチャージ
            character.guard_charge_time += time.delta_secs();

            character.guard_level =
                super::super::combat::guard_level_for_charge(character.guard_charge_time);
        } else {
            // ガードを解除
            if character.combat_state == CombatState::Guarding {
                character.combat_state = CombatState::Idle;

                character.guard_charge_time = 0.0;

                character.guard_level = GuardLevel::None;

                play_sword_guard(&sound_assets, &sound_settings, &audio);
            }
        }
    }
}

// ============================================================================
// ガードのパーティクル演出
// ============================================================================

/// ガード中のオーラ粒子を定期的に出すためのタイマー。
/// `CombatState::Guarding` の間だけプレイヤーに付く。
#[derive(Component)]
pub struct GuardFx {
    timer: Timer,
    /// 直前フレームのガードレベル。上がった瞬間に成長の衝撃波を出す。
    last_level: GuardLevel,
}

/// ガードオーラ粒子を出す間隔[秒]。
const GUARD_FX_INTERVAL: f32 = 0.35;

/// ガード中は淡い粒子をまとわせ続け、チャージレベルが上がるたびに
/// 衝撃波エフェクトを出して「溜まっている」ことを分かりやすくする。
/// パーティクルのON/OFFは `fx_hit_particles_enabled` 設定に従う。
pub fn update_guard_fx(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    mut query: Query<
        (Entity, &Character, &Transform, Option<&mut GuardFx>),
        With<crate::gameplay::Player>,
    >,
    fx_assets: Option<Res<FxAssets>>,
    settings: Res<GameSettings>,
) {
    // ゲームワールド時間なのでポーズメニューで止まる（[B3]）。
    if pause_menu.open {
        return;
    }
    let (Some(fx), true) = (fx_assets, settings.fx_hit_particles_enabled) else {
        return;
    };

    for (entity, character, transform, guard_fx) in &mut query {
        let guarding = character.combat_state == CombatState::Guarding;
        match (guarding, guard_fx) {
            (true, None) => {
                commands.entity(entity).insert(GuardFx {
                    timer: Timer::from_seconds(GUARD_FX_INTERVAL, TimerMode::Repeating),
                    last_level: character.guard_level,
                });
            }
            (true, Some(mut fx_state)) => {
                fx_state.timer.tick(time.delta());
                if fx_state.timer.just_finished() {
                    spawn_effect(
                        &mut commands,
                        &fx,
                        FxKind::Guard,
                        transform.translation + Vec3::Y * 1.2,
                    );
                }
                // チャージレベルアップ：成長を知らせる衝撃波。
                if character.guard_level > fx_state.last_level {
                    spawn_effect(
                        &mut commands,
                        &fx,
                        FxKind::Skill,
                        transform.translation + Vec3::Y * 1.2,
                    );
                }
                fx_state.last_level = character.guard_level;
            }
            (false, Some(_)) => {
                commands.entity(entity).remove::<GuardFx>();
            }
            (false, None) => {}
        }
    }
}
