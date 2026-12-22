use crate::gameplay::character::Character;
use crate::gameplay::character::damage::{AttackHits, Team, apply_zone_damage};
use crate::gameplay::combat::CombatState;
use crate::gameplay::player::attack;
use crate::gameplay::sound::{play_combat_ice, play_combat_wind_cut, play_sword_summon};
use crate::gameplay::*;
use crate::menu::settings::GameSettings;
use bevy::ecs::system::SystemParam;
use avian3d::prelude::{Position, SpatialQuery, SpatialQueryFilter};

// ============================================================================
// スキル定数
// ============================================================================

/// Eスキル（氷の波）の各氷が地面に残る時間[秒]。
pub const ICE_CONE_DURATION: f32 = 1.5;
/// Eスキルで地面に並べる小さい氷の数（この後に大きな氷が1つ出る）。
pub const ICE_WAVE_COUNT: usize = 8;
/// 照準の正面線に沿った、最初の氷までの距離と氷同士の間隔[ m ]。
/// 最初を 4m にして自分や至近の足元に氷が出ないようにする。
pub const ICE_WAVE_START_DISTANCE: f32 = 4.0;
pub const ICE_WAVE_SPACING: f32 = 1.6;
/// 視線の左右どちらかへずらす距離[ m ]。毎回同じ量。
/// 0.0 = ずらしなし（全ての氷が照準の直線上に一直線に並ぶ）。
pub const ICE_WAVE_LATERAL_OFFSET: f32 = 1.2;
/// 小さい氷のダメージ・判定半径・見た目スケール。
pub const ICE_WAVE_SMALL_DAMAGE: i32 = 8;
pub const ICE_WAVE_SMALL_RADIUS: f32 = 1.6;
pub const ICE_WAVE_SMALL_SCALE: f32 = 0.3;
/// 最後に出る大きな氷（一直線上・ずれなし）の性能。
pub const ICE_WAVE_BIG_DAMAGE: i32 = 30;
pub const ICE_WAVE_BIG_RADIUS: f32 = 3.0;
pub const ICE_WAVE_BIG_SCALE: f32 = 0.55;
/// 氷を手前側から順に1つずつ出す間隔[秒]。
/// 9個なら合計 約0.48秒で全て出揃う。
pub const ICE_WAVE_SPAWN_INTERVAL: f32 = 0.06;
/// 氷を地面に置くための下向きレイ：開始位置の上乗せ高さと飛距離。
const ICE_GROUND_RAY_UP: f32 = 30.0;
const ICE_GROUND_RAY_DISTANCE: f32 = 80.0;
/// 地面ヒット点からさらに浮かせる量（めり込み・z-fighting 防止）。
const ICE_GROUND_LIFT: f32 = 0.2;
/// ホーミング剣がドラゴンを狙う正面コーンの半角（ラジアン）。
/// カメラの正面からこの角度を超れたドラゴンは狙わない
/// （背後のドラゴンへ勝手にホーミングしない）。
/// 狭めに取って「こちらを向いている時だけロック」されるようにする。
pub const HOMING_SWORD_TARGET_MAX_ANGLE: f32 = 0.35;

#[derive(States, Clone, Eq, PartialEq, Debug, Hash, Default)]
pub enum PlayerSkillBind {
    Binding,
    #[default]
    NotBinding,
}

/// スキル発動時に参照するワールド側クエリ群。
/// Bevy のシステム引数上限（16）を超えないよう1つの SystemParam にまとめる。
#[derive(SystemParam)]
pub struct SkillWorldQueries<'w, 's> {
    dragon: Query<
        'w,
        's,
        (Entity, &'static GlobalTransform),
        With<crate::gameplay::Dragon>,
    >,
    crystal: Query<
        'w,
        's,
        (
            Entity,
            &'static GlobalTransform,
            &'static crate::gameplay::dragon::crystal::BreakableCrystal,
        ),
    >,
    camera: Query<
        'w,
        's,
        &'static GlobalTransform,
        (With<Camera3d>, Without<Player>),
    >,
    children: Query<'w, 's, &'static Children>,
}

/// 使用可能なプレイヤースキルを開始し、アクション状態を進める。
pub fn act_player_skill(
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<GameSettings>,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut next_state: ResMut<NextState<PlayerSkillBind>>,
    mut query: Query<
        (Entity, &Position, &Transform, &mut Character),
        With<Player>,
    >,
    targets: SkillWorldQueries,
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
    fx_assets: Res<crate::gameplay::fx::particles::FxAssets>,
    mut vfx_events: MessageWriter<crate::vfx::bridge::StylizedVfxEvent>,
    spatial_query: SpatialQuery,
) {
    // スキル（とそのバインド状態機械）はゲームワールドと共に凍結する（[B3]）。
    if pause_menu.open {
        return;
    }

    let bindings = &settings.key_bindings;

    // 氷の地面スナップ用レイからドラゴン（＋子コライダー）を除外する。
    // 空を飛ぶドラゴンの当たり判定を地面と誤認して氷がドラゴンの上に
    // 出るのを防ぐ。
    let ice_ground_filter = crate::gameplay::dragon::ground_filter_excluding_dragons(
        targets.dragon.iter().map(|(entity, _)| entity),
        &targets.children,
    );

    for (player_entity, position, transform, mut character_data) in &mut query {
        let skill_transform = skill_origin_transform(position, transform);
        // ============================================================
        // スキルA：追尾する氷の剣
        // ============================================================
        if keys.just_pressed(bindings.skill_primary)
            && character_data.magic_a_cooldown <= 0.0
            && character_data.parry_recovery <= 0.0
            && character_data.combat_state == CombatState::Idle
        {
            character_data.magic_a_cooldown = character_data.magic_a_max_cooldown;
            // Reactor gauge: a full charge empowers this cast by halving
            // its cooldown (reward for successful parries).
            if character_data.reactor_gauge >= super::super::combat::REACTOR_SKILL_COST {
                character_data.reactor_gauge -= super::super::combat::REACTOR_SKILL_COST;
                character_data.magic_a_cooldown *=
                    super::super::combat::REACTOR_COOLDOWN_MULTIPLIER;
            }
            character_data.combat_state = CombatState::CastingSkillA;

            // 剣召喚音を再生
            play_sword_summon(&sound_assets, &sound_settings, &audio);

            // ドラゴンを探す。
            // カメラの正面コーン内にいる時だけ狙う（背後や真横の
            // ドラゴンへはホーミングしない）。コーン外・未出現なら
            // プレイヤーをフォールバックに使う。
            let dragon_target = targets
                .dragon
                .single()
                .ok()
                .map(|(entity, global)| (entity, global.translation()));
            let aim_forward = targets
                .camera
                .single()
                .ok()
                .map(|camera| {
                    let forward = camera.forward();
                    Vec3::new(forward.x, 0.0, forward.z)
                })
                .filter(|forward| forward.length_squared() > 1e-4)
                .unwrap_or_else(|| transform.rotation * Vec3::NEG_Z);
            // 未破壊の闘技場クリスタルもホーミング対象にする。
            let crystal_targets: Vec<(Entity, Vec3)> = targets
                .crystal
                .iter()
                .filter(|(_, _, crystal)| !crystal.broken)
                .map(|(entity, global, _)| (entity, global.translation()))
                .collect();
            let target_entity = homing_sword_target(
                dragon_target,
                &crystal_targets,
                aim_forward,
                skill_transform.translation,
                player_entity,
            );

            // ロック対象がいない時は「視線の先」の固定点へ向かって飛ばす。
            // ダメージは target=プレイヤーに限定されるため実質不発。
            let free_flight_target = (target_entity == player_entity).then(|| {
                skill_transform.translation
                    + aim_forward.normalize_or_zero() * attack::HOMING_SWORD_FREE_RANGE
            });

            // 追尾する氷の剣を3本スポーンする。
            //
            // 各剣に異なるインデックスを持たせ、
            // 少しずつ違う位置にスポーンできるようにする。
            // 剣召喚の衝撃エフェクト
            crate::gameplay::fx::particles::spawn_effect(
                &mut commands,
                &fx_assets,
                crate::gameplay::fx::particles::FxKind::Skill,
                skill_transform.translation + Vec3::Y * 0.8,
            );
            // Hero Core slash for the homing-sword summon.
            vfx_events.write(crate::vfx::bridge::StylizedVfxEvent::Slash {
                position: skill_transform.translation + Vec3::Y * 0.9,
                rotation: skill_transform.rotation
                    * Quat::from_rotation_y(std::f32::consts::PI),
                scale: 0.8,
            });

            for sword_index in 0..3 {
                attack::spawn_homing_sword(
                    &mut commands,
                    &asset_server,
                    &skill_transform,
                    target_entity,
                    sword_index,
                    free_flight_target,
                );
            }

            character_data.skill_condition.skill_index = Some(1);
            character_data.skill_condition.time = 0.0;

            next_state.set(PlayerSkillBind::Binding);

            continue;
        }

        // ============================================================
        // スキルB：氷の範囲攻撃
        // ============================================================
        if keys.just_pressed(bindings.skill_secondary)
            && character_data.magic_b_cooldown <= 0.0
            && character_data.parry_recovery <= 0.0
            && character_data.combat_state == CombatState::Idle
        {
            character_data.magic_b_cooldown = character_data.magic_b_max_cooldown;
            if character_data.reactor_gauge >= super::super::combat::REACTOR_SKILL_COST {
                character_data.reactor_gauge -= super::super::combat::REACTOR_SKILL_COST;
                character_data.magic_b_cooldown *=
                    super::super::combat::REACTOR_COOLDOWN_MULTIPLIER;
            }
            character_data.combat_state = CombatState::CastingSkillB;

            // 氷の音を再生
            play_combat_ice(&sound_assets, &sound_settings, &audio);
            play_combat_wind_cut(&sound_assets, &sound_settings, &audio);

            // 氷の波：発動時の視線を高さ無視で水平にした直線に沿って、
            // 地面へ3Dの氷を出す。小さい氷を ICE_WAVE_COUNT 個、
            // 最後に大きな氷を1つ出す。小さい氷は左右へ交互に
            // ICE_WAVE_LATERAL_OFFSET ずらし、大きな氷は中央に出す。
            // 最初の氷は 4m 先なので自分には出ない。
            // 実際の出現は IceWaveVolley が手前から順に
            // ICE_WAVE_SPAWN_INTERVAL 間隔で1つずつ行う。
            // カメラが取れない場合はプレイヤー正面にフォールバック。
            let aim_forward = targets
                .camera
                .single()
                .ok()
                .map(|camera| {
                    let forward = camera.forward();
                    Vec3::new(forward.x, 0.0, forward.z)
                })
                .filter(|forward| forward.length_squared() > 1e-4)
                .unwrap_or_else(|| transform.rotation * Vec3::NEG_Z);
            let aim_dir = aim_forward.normalize_or_zero();
            let aim_dir = if aim_dir.length_squared() > 1e-4 {
                aim_dir
            } else {
                Vec3::NEG_Z
            };
            // 視線の右方向（水平）。左側はこの逆側。
            let right_dir = Vec3::new(-aim_dir.z, 0.0, aim_dir.x);

            let wave_origin = skill_transform.translation;
            commands.spawn((
                IceWaveVolley {
                    origin: wave_origin,
                    aim_dir,
                    right_dir,
                    elapsed: 0.0,
                    next_index: 0,
                },
                Transform::default(),
                GlobalTransform::default(),
                GameplayEntity,
            ));

            // 氷の波の衝撃エフェクト（最後の大きな氷の位置で出す）。
            let (big_distance, _) = ice_wave_slots()[ICE_WAVE_COUNT];
            let big_x = wave_origin.x + aim_dir.x * big_distance;
            let big_z = wave_origin.z + aim_dir.z * big_distance;
            let big_y = ice_ground_height(
                &spatial_query,
                &ice_ground_filter,
                big_x,
                big_z,
                wave_origin.y,
            ) + ICE_GROUND_LIFT;
            let ice_anchor = Vec3::new(big_x, big_y, big_z);
            crate::gameplay::fx::particles::spawn_effect(
                &mut commands,
                &fx_assets,
                crate::gameplay::fx::particles::FxKind::Skill,
                ice_anchor + Vec3::Y * 0.5,
            );
            // Hero Core ice-nova shockwave at the wave's big pillar.
            vfx_events.write(crate::vfx::bridge::StylizedVfxEvent::Explosion {
                position: ice_anchor + Vec3::Y * 0.4,
                radius: 3.0,
            });

            character_data.skill_condition.skill_index = Some(2);
            character_data.skill_condition.time = 0.0;

            next_state.set(PlayerSkillBind::Binding);

            continue;
        }

        // ============================================================
        // スキル状態を処理
        // ============================================================
        // 詠唱中も player_move は動き続ける（移動しながら発動可能）。
        // 移動速度は combat_state に応じた倍率で player_move 側が調整する。
        match character_data.skill_condition.skill_index {
            Some(1) => {
                // スキルA：追尾する氷の剣
                let delta_time = time.delta_secs_f64();

                character_data.skill_condition.time += delta_time;

                if character_data.skill_condition.time > 1.5 {
                    character_data.skill_condition.skill_index = None;
                    character_data.combat_state = CombatState::Idle;

                    next_state.set(PlayerSkillBind::NotBinding);
                }
            }

            Some(2) => {
                // スキルB：氷の範囲
                let delta_time = time.delta_secs_f64();

                character_data.skill_condition.time += delta_time;

                if character_data.skill_condition.time > 2.0 {
                    character_data.skill_condition.skill_index = None;
                    character_data.combat_state = CombatState::Idle;

                    next_state.set(PlayerSkillBind::NotBinding);
                }
            }

            _ => {}
        }
    }
}

/// ラン開始時にスキルバインド状態機械をリセットする。
/// クリアで中断されたスキルは `Binding` 状態のまま残り、
/// `player_move` をゲートして次のランでプレイヤーが
/// 動けなくなるのを防ぐ。
pub fn reset_player_skill_bind(mut next_state: ResMut<NextState<PlayerSkillBind>>) {
    next_state.set(PlayerSkillBind::NotBinding);
}

/// ホーミング剣の狙い先を決める。
/// ドラゴンと闘技場クリスタルのうち、照準の正面コーン内で
/// 最も正面に近いものを返す。どれもコーン外ならプレイヤー
/// （= 実質不発のフォールバック）を返す。
/// `crystals` は `(エンティティ, 位置)` のリスト（未破壊のみ渡すこと）。
/// ターゲティングマーカー（target_marker.rs）も同じ条件で
/// 「いま狙われている敵」を表示するため pub(crate) で共有する。
pub(crate) fn homing_sword_target(
    dragon: Option<(Entity, Vec3)>,
    crystals: &[(Entity, Vec3)],
    aim_forward: Vec3,
    player_pos: Vec3,
    player_entity: Entity,
) -> Entity {
    let forward = Vec2::new(aim_forward.x, aim_forward.z);
    if forward.length_squared() < 1e-4 {
        return dragon.map(|(entity, _)| entity).unwrap_or(player_entity);
    }
    let forward = forward.normalize();
    let max_cos = HOMING_SWORD_TARGET_MAX_ANGLE.cos();

    // ドラゴン→クリスタルの順に評価し、コーン内で最も正面に近いものを選ぶ。
    // 同角度なら先に評価したドラゴンが優先される。
    let mut best: Option<(f32, Entity)> = None;
    for (entity, pos) in dragon.into_iter().chain(crystals.iter().copied()) {
        let to = Vec2::new(pos.x - player_pos.x, pos.z - player_pos.z);
        if to.length_squared() < 1e-4 {
            // 真上/真下はコーン判定不能。最優先で狙う。
            best = Some((f32::INFINITY, entity));
            break;
        }
        let cos = to.normalize().dot(forward);
        if cos >= max_cos && best.is_none_or(|(best_cos, _)| cos > best_cos) {
            best = Some((cos, entity));
        }
    }
    best.map(|(_, entity)| entity).unwrap_or(player_entity)
}

fn skill_origin_transform(position: &Position, transform: &Transform) -> Transform {
    let mut skill_transform = *transform;
    skill_transform.translation = position.0;
    skill_transform
}

/// 戦闘クールダウンを進め、期限切れの攻撃コンボをIdleへ戻す。
pub fn decrease_cooltimes(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut query: Query<(Entity, &mut Character), With<Player>>,
    attacks: Query<(&attack::SwordAttack, &super::weapon::HeldSword)>,
) {
    // クールダウンはゲームワールド時間：ポーズ中は止まる（[B3]）。
    if pause_menu.open {
        return;
    }

    let delta_time = time.delta_secs_f64() as f32;

    for (player_entity, mut character_data) in &mut query {
        // 進行中の近接攻撃（SwordAttack）がある間は Attacking を維持する。
        // combo_timer は「命中時のコンボ継続時間」で空振りでは 0 のまま
        // なので、これを根拠に Attacking を潰すと攻撃アニメーションが
        // 1フレームで切れてしまう（剣がビクッとするだけの不具合）。
        let attack_active = attacks
            .iter()
            .any(|(_, held)| held.player == player_entity);
        tick_character_cooldowns(&mut character_data, delta_time, attack_active);
    }
}

fn tick_character_cooldowns(
    character: &mut Character,
    delta_time: f32,
    attack_active: bool,
) {
    for cooldown in &mut character.skill_cooltimes_sec {
        *cooldown = (*cooldown - delta_time).max(0.0);
    }

    character.attack_cooldown = (character.attack_cooldown - delta_time).max(0.0);
    // コンボ時間切れはその段数をリセットする。
    // Attacking → Idle の復帰は update_sword_attacks が
    // SwordAttack 終了時に行う。ここでは攻撃が残っていない
    // （スタックした場合の保険）ときだけ戻す。
    character.combo_timer = (character.combo_timer - delta_time).max(0.0);
    if character.combo_timer <= 0.0 {
        character.combo_step = 0;
        if !attack_active && character.combat_state == CombatState::Attacking {
            character.combat_state = CombatState::Idle;
        }
    }
    character.magic_a_cooldown = (character.magic_a_cooldown - delta_time).max(0.0);
    character.magic_b_cooldown = (character.magic_b_cooldown - delta_time).max(0.0);
    character.sprint_cooldown = (character.sprint_cooldown - delta_time).max(0.0);
    character.dodge_cooldown = (character.dodge_cooldown - delta_time).max(0.0);
}

// ============================================================================
// スキルB：氷の範囲攻撃
// ============================================================================

#[derive(Component)]
pub struct IceConeAttack {
    pub duration: f32,
    pub damage: i32,
    /// この氷のダメージ判定半径（中心からの距離）。
    pub radius: f32,

    /// この攻撃ですでにヒットした敵（対象ごとに1回のみ）。
    pub hit: AttackHits,
}

/// Eスキルの氷の波を、手前の氷から順に時間差で1つずつ地面へ出す親エンティティ。
/// `update_ice_wave_volley` が `ICE_WAVE_SPAWN_INTERVAL` 間隔で
/// `ice_wave_slots` の順に `spawn_ice_pillar` を呼ぶ。
#[derive(Component)]
pub struct IceWaveVolley {
    /// 発動時のプレイヤー位置（氷の配置距離の基準）。
    origin: Vec3,
    /// 視線の水平方向（正規化済み）。
    aim_dir: Vec3,
    /// 視線の右方向（左右オフセット用）。
    right_dir: Vec3,
    /// 発動からの経過時間[秒]。
    elapsed: f32,
    /// 次に出すスロットのインデックス。
    next_index: usize,
}

/// Eスキルの氷の配置スロット `(距離, 左右符号)` を返す。
/// 符号は -1=視線の左 / +1=視線の右 / 0=中央。
/// `ICE_WAVE_LATERAL_OFFSET` が 0 なら全て中央（一直線）になる。
fn ice_wave_slots() -> [(f32, f32); ICE_WAVE_COUNT + 1] {
    let mut slots = [(0.0, 0.0); ICE_WAVE_COUNT + 1];
    for (index, slot) in slots.iter_mut().enumerate() {
        let is_big = index == ICE_WAVE_COUNT;
        *slot = (
            ICE_WAVE_START_DISTANCE + index as f32 * ICE_WAVE_SPACING,
            if is_big || ICE_WAVE_LATERAL_OFFSET == 0.0 {
                0.0
            } else if index % 2 == 0 {
                -1.0
            } else {
                1.0
            },
        );
    }
    slots
}

/// 指定XZの地面高さを真下へのレイで求める。
/// 地面が見つからない（マップ未生成など）場合は fallback_y を返す。
/// `filter` にはドラゴン除外フィルタを渡す（ドラゴンの上に出ないように）。
fn ice_ground_height(
    spatial_query: &SpatialQuery,
    filter: &SpatialQueryFilter,
    x: f32,
    z: f32,
    fallback_y: f32,
) -> f32 {
    let origin = Vec3::new(x, fallback_y + ICE_GROUND_RAY_UP, z);
    crate::gameplay::ray_debug::cast_ray(
        spatial_query,
        origin,
        Dir3::NEG_Y,
        ICE_GROUND_RAY_DISTANCE,
        true,
        filter,
    )
    .filter(|hit| hit.normal.y >= MIN_GROUND_NORMAL_Y)
    .map(|hit| origin.y - hit.distance)
    .unwrap_or(fallback_y)
}

/// 地面に置く氷の見た目と、それに対応する時間制限付きダメージゾーンを生成する。
/// 見た目は `3d/crystal/crystal.glb` のGLBオブジェクトを召喚する。
fn spawn_ice_pillar(
    commands: &mut Commands,
    asset_server: &Res<AssetServer>,
    position: Vec3,
    scale: f32,
    radius: f32,
    damage: i32,
) {
    let crystal_scene =
        asset_server.load(GltfAssetLabel::Scene(0).from_asset(SKILL_CRYSTAL_GLTF));

    // 氷をスポーンする。
    // ダメージは物理コリジョンではなく update_ice_cone_attacks の
    // ゾーンチェック（apply_zone_damage）と breakable.rs の距離判定で
    // 適用されるため、物理コライダーは付けない。
    // 以前は半径4mの静的球コライダーを付けていたが、スポーン地点が
    // プレイヤーの至近にあるためプレイヤーが球の内側に埋まり、
    // 地形回復・物理に押し戻されて動けなくなる問題があった。
    commands.spawn((
        IceConeAttack {
            duration: ICE_CONE_DURATION,
            damage,
            radius,
            hit: AttackHits {
                targets: Vec::new(),
            },
        },
        Transform::from_translation(position).with_scale(Vec3::splat(scale)),
        GlobalTransform::default(),
        WorldAssetRoot(crystal_scene),
        GameplayEntity,
    ));
}

/// `IceWaveVolley` を進め、手前の氷から順に
/// `ICE_WAVE_SPAWN_INTERVAL` 間隔で1つずつ地面へ出す。
/// 全スロットを出し終えたら自身を消す。
pub fn update_ice_wave_volley(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut commands: Commands,
    spatial_query: SpatialQuery,
    asset_server: Res<AssetServer>,
    dragons: Query<Entity, With<crate::gameplay::Dragon>>,
    children_query: Query<&Children>,
    mut query: Query<(Entity, &mut IceWaveVolley)>,
) {
    // ポーズ中は出現を止める（[B3]）。
    if pause_menu.open {
        return;
    }

    // ドラゴン（＋子コライダー）を地面スナップのレイから除外する。
    // 空を飛ぶドラゴンの上に氷が出るのを防ぐ。
    let ground_filter = crate::gameplay::dragon::ground_filter_excluding_dragons(
        dragons.iter(),
        &children_query,
    );

    let dt = time.delta_secs();
    let slots = ice_wave_slots();

    for (entity, mut volley) in &mut query {
        volley.elapsed += dt;
        while volley.next_index < slots.len()
            && volley.elapsed >= volley.next_index as f32 * ICE_WAVE_SPAWN_INTERVAL
        {
            let index = volley.next_index;
            let (distance, side) = slots[index];
            let is_big = index == ICE_WAVE_COUNT;
            let (scale, radius, damage) = if is_big {
                (ICE_WAVE_BIG_SCALE, ICE_WAVE_BIG_RADIUS, ICE_WAVE_BIG_DAMAGE)
            } else {
                (
                    ICE_WAVE_SMALL_SCALE,
                    ICE_WAVE_SMALL_RADIUS,
                    ICE_WAVE_SMALL_DAMAGE,
                )
            };
            let lateral = volley.right_dir * (side * ICE_WAVE_LATERAL_OFFSET);
            let x = volley.origin.x + volley.aim_dir.x * distance + lateral.x;
            let z = volley.origin.z + volley.aim_dir.z * distance + lateral.z;
            let y = ice_ground_height(
                &spatial_query,
                &ground_filter,
                x,
                z,
                volley.origin.y,
            ) + ICE_GROUND_LIFT;
            spawn_ice_pillar(
                &mut commands,
                &asset_server,
                Vec3::new(x, y, z),
                scale,
                radius,
                damage,
            );
            volley.next_index += 1;
        }
        if volley.next_index >= slots.len() {
            commands.entity(entity).despawn();
        }
    }
}

/// 氷の範囲内の敵に対象ごと1回ずつダメージを与え、期限切れの攻撃を削除する。
pub fn update_ice_cone_attacks(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    difficulty: Res<Difficulty>,
    mut commands: Commands,
    mut query: Query<(Entity, &GlobalTransform, &mut IceConeAttack)>,
    mut characters: Query<(Entity, &mut Character, &GlobalTransform)>,
) {
    // 氷の範囲の寿命はゲームワールド時間（[B3]）。
    if pause_menu.open {
        return;
    }

    let dt = time.delta_secs();

    for (entity, transform, mut ice_cone) in query.iter_mut() {
        // 攻撃ゾーンチェック：氷の範囲内の敵にダメージ。
        // 攻撃ごとに対象1体につき1回（damage.rs の apply_zone_damage を参照）。
        // 難易度によるダメージ補正（適用時に一括で行う）。
        let damage = difficulty.player_damage(ice_cone.damage);
        let radius = ice_cone.radius;
        apply_zone_damage(
            &mut ice_cone.hit,
            transform.translation(),
            radius,
            damage,
            Team::Player,
            None,
            None,
            None,
            &mut characters,
        );

        ice_cone.duration -= dt;

        if ice_cone.duration <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::World;

    #[test]
    fn cooldowns_count_down_to_zero_and_end_expired_combo() {
        let mut character = Character::new(100, 100, 0, 0, 2, Vec3::ONE, Team::Player);
        character.skill_cooltimes_sec = vec![0.25, 1.0];
        character.attack_cooldown = 0.25;
        character.combo_timer = 0.1;
        character.combo_step = 2;
        character.combat_state = CombatState::Attacking;
        character.magic_a_cooldown = 0.5;
        character.magic_b_cooldown = 1.5;
        character.sprint_cooldown = 0.5;
        character.dodge_cooldown = 0.75;

        tick_character_cooldowns(&mut character, 0.5, false);

        assert_eq!(character.skill_cooltimes_sec, vec![0.0, 0.5]);
        assert_eq!(character.attack_cooldown, 0.0);
        assert_eq!(character.combo_timer, 0.0);
        assert_eq!(character.combo_step, 0);
        assert_eq!(character.combat_state, CombatState::Idle);
        assert_eq!(character.magic_a_cooldown, 0.0);
        assert_eq!(character.magic_b_cooldown, 1.0);
        assert_eq!(character.sprint_cooldown, 0.0);
        assert_eq!(character.dodge_cooldown, 0.25);
    }

    /// 進行中の SwordAttack がある間は combo_timer=0 でも
    /// Attacking を維持する（攻撃アニメが1フレームで切れる不具合の回帰防止）。
    #[test]
    fn combo_expiry_preserves_attacking_while_a_sword_attack_is_active() {
        let mut character = Character::new(100, 100, 0, 0, 2, Vec3::ONE, Team::Player);
        character.combo_timer = 0.0;
        character.combat_state = CombatState::Attacking;

        tick_character_cooldowns(&mut character, 0.5, true);

        assert_eq!(character.combo_step, 0);
        assert_eq!(character.combat_state, CombatState::Attacking);
    }

    #[test]
    fn homing_swords_only_target_a_dragon_inside_the_aim_cone() {
        let mut world = World::new();
        let player = world.spawn_empty().id();
        let dragon = world.spawn_empty().id();
        let player_pos = Vec3::ZERO;
        // 正面は -Z（Bevy の forward）。
        let aim = Vec3::NEG_Z;

        // 正面のドラゴン → 狙う。
        let front = Some((dragon, Vec3::new(0.0, 10.0, -15.0)));
        assert_eq!(
            homing_sword_target(front, &[], aim, player_pos, player),
            dragon
        );

        // 背後のドラゴン → 狙わない（プレイヤーへフォールバック）。
        let behind = Some((dragon, Vec3::new(0.0, 10.0, 15.0)));
        assert_eq!(
            homing_sword_target(behind, &[], aim, player_pos, player),
            player
        );

        // ドラゴン未出現 → フォールバック。
        assert_eq!(
            homing_sword_target(None, &[], aim, player_pos, player),
            player
        );
    }

    #[test]
    fn homing_swords_target_crystals_inside_the_aim_cone() {
        let mut world = World::new();
        let player = world.spawn_empty().id();
        let dragon = world.spawn_empty().id();
        let crystal = world.spawn_empty().id();
        let player_pos = Vec3::ZERO;
        let aim = Vec3::NEG_Z;

        // ドラゴンが背後・クリスタルが正面 → クリスタルを狙う。
        let behind_dragon = Some((dragon, Vec3::new(0.0, 10.0, 15.0)));
        let front_crystal = [(crystal, Vec3::new(3.0, 0.0, -12.0))];
        assert_eq!(
            homing_sword_target(behind_dragon, &front_crystal, aim, player_pos, player),
            crystal
        );

        // 両方正面 → 照準に近い方（クリスタル側）を狙う。
        let front_dragon = Some((dragon, Vec3::new(0.0, 10.0, -20.0)));
        let side_crystal = [(crystal, Vec3::new(8.0, 0.0, -14.0))];
        assert_eq!(
            homing_sword_target(front_dragon, &side_crystal, aim, player_pos, player),
            dragon
        );

        // 全てコーン外 → フォールバック。
        let back_crystal = [(crystal, Vec3::new(0.0, 0.0, 20.0))];
        assert_eq!(
            homing_sword_target(None, &back_crystal, aim, player_pos, player),
            player
        );
    }

    #[test]
    fn skill_spawn_transform_uses_physics_position() {
        let physics_position = Vec3::new(4.0, 7.0, -2.0);
        let transform =
            Transform::from_xyz(1.0, 2.0, 3.0).with_rotation(Quat::from_rotation_y(0.5));

        let skill_transform = skill_origin_transform(&Position(physics_position), &transform);

        assert_eq!(skill_transform.translation, physics_position);
        assert_eq!(skill_transform.rotation, transform.rotation);
    }

    #[test]
    fn ice_wave_slots_stay_on_the_aim_line() {
        let slots = ice_wave_slots();
        assert_eq!(slots.len(), ICE_WAVE_COUNT + 1);

        // 距離は等間隔で進み、最初は自分から十分離れている。
        for (index, &(distance, _)) in slots.iter().enumerate() {
            let expected = ICE_WAVE_START_DISTANCE + index as f32 * ICE_WAVE_SPACING;
            assert!((distance - expected).abs() < 1e-4);
        }
        assert!(slots[0].0 >= 3.0, "最初の氷が自分に近すぎる");

        // 小さい氷は左右へ交互に同じ距離だけずれ、最後の大きな氷は中央。
        for index in 0..ICE_WAVE_COUNT {
            let expected_side = if index % 2 == 0 { -1.0 } else { 1.0 };
            assert_eq!(
                slots[index].1, expected_side,
                "index={index} の左右が交互になっていない"
            );
        }
        assert_eq!(slots[ICE_WAVE_COUNT].1, 0.0, "大きな氷は中央のはず");
    }

    #[test]
    fn ice_cone_damages_each_enemy_only_once() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(PauseMenuState::default())
            .init_resource::<Difficulty>()
            .add_systems(Update, update_ice_cone_attacks);

        let enemy = app
            .world_mut()
            .spawn((
                Character::new(100, 100, 0, 0, 0, Vec3::ONE, Team::Enemy),
                GlobalTransform::default(),
            ))
            .id();
        app.world_mut().spawn((
            IceConeAttack {
                duration: ICE_CONE_DURATION,
                damage: 10,
                radius: 4.0,
                hit: AttackHits {
                    targets: Vec::new(),
                },
            },
            GlobalTransform::default(),
        ));

        app.update();
        app.update();

        let character = app.world().get::<Character>(enemy).unwrap();
        assert_eq!(character.damage_detection_total, 10);
    }
}
