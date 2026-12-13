use crate::gameplay::character::Character;
use crate::gameplay::character::damage::{AttackHits, Team, apply_zone_damage};
use crate::gameplay::combat::CombatState;
use crate::gameplay::player::attack;
use crate::gameplay::sound::{play_combat_ice, play_combat_wind_cut, play_sword_summon};
use crate::gameplay::*;
use crate::menu::settings::GameSettings;
use avian3d::prelude::Position;

// ============================================================================
// スキル定数
// ============================================================================

pub const ICE_CONE_DAMAGE: i32 = 25;
pub const ICE_CONE_DURATION: f32 = 1.5;
pub const ICE_CONE_RANGE: f32 = 4.0;
/// スキルBで召喚するクリスタルGLBのスケール。
pub const ICE_CONE_CRYSTAL_SCALE: f32 = 0.4;
/// スキルBのクリスタルをカメラの視線の先に出す距離。
pub const ICE_CONE_SPAWN_DISTANCE: f32 = 5.0;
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

/// 使用可能なプレイヤースキルを開始し、アクション状態を進める。
pub fn act_player_skill(
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<GameSettings>,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut next_state: ResMut<NextState<PlayerSkillBind>>,
    mut query: Query<(Entity, &Position, &Transform, &mut Character), With<Player>>,
    dragon_query: Query<(Entity, &GlobalTransform), With<crate::gameplay::Dragon>>,
    camera_query: Query<&GlobalTransform, (With<Camera3d>, Without<Player>)>,
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
    fx_assets: Res<crate::gameplay::fx::particles::FxAssets>,
) {
    // スキル（とそのバインド状態機械）はゲームワールドと共に凍結する（[B3]）。
    if pause_menu.open {
        return;
    }

    let bindings = &settings.key_bindings;

    for (player_entity, position, transform, mut character_data) in &mut query {
        let skill_transform = skill_origin_transform(position, transform);
        // ============================================================
        // スキルA：追尾する氷の剣
        // ============================================================
        if keys.just_pressed(bindings.skill_primary)
            && character_data.magic_a_cooldown <= 0.0
            && character_data.combat_state == CombatState::Idle
        {
            character_data.magic_a_cooldown = character_data.magic_a_max_cooldown;
            character_data.combat_state = CombatState::CastingSkillA;

            // 剣召喚音を再生
            play_sword_summon(&sound_assets, &sound_settings, &audio);

            // ドラゴンを探す。
            // カメラの正面コーン内にいる時だけ狙う（背後や真横の
            // ドラゴンへはホーミングしない）。コーン外・未出現なら
            // プレイヤーをフォールバックに使う。
            let dragon_target = dragon_query
                .single()
                .ok()
                .map(|(entity, global)| (entity, global.translation()));
            let aim_forward = camera_query
                .single()
                .ok()
                .map(|camera| {
                    let forward = camera.forward();
                    Vec3::new(forward.x, 0.0, forward.z)
                })
                .filter(|forward| forward.length_squared() > 1e-4)
                .unwrap_or_else(|| transform.rotation * Vec3::NEG_Z);
            let target_entity = homing_sword_target(
                dragon_target,
                aim_forward,
                skill_transform.translation,
                player_entity,
            );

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

            for sword_index in 0..3 {
                attack::spawn_homing_sword(
                    &mut commands,
                    &asset_server,
                    &skill_transform,
                    target_entity,
                    sword_index,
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
            && character_data.combat_state == CombatState::Idle
        {
            character_data.magic_b_cooldown = character_data.magic_b_max_cooldown;
            character_data.combat_state = CombatState::CastingSkillB;

            // 氷の音を再生
            play_combat_ice(&sound_assets, &sound_settings, &audio);
            play_combat_wind_cut(&sound_assets, &sound_settings, &audio);

            // カメラの視線の少し先に氷の範囲攻撃をスポーンする。
            // カメラが取れない場合はプレイヤー前方にフォールバック。
            let ice_position = match camera_query.single() {
                Ok(camera) => {
                    // ピッチに関係なく水平方向へ一定距離出す。
                    let forward = camera.forward();
                    let flat_forward = Vec3::new(forward.x, 0.0, forward.z);
                    let direction = if flat_forward.length_squared() > 1e-4 {
                        flat_forward.normalize()
                    } else {
                        Vec3::Z
                    };
                    let camera_position = camera.translation();
                    Vec3::new(
                        camera_position.x + direction.x * ICE_CONE_SPAWN_DISTANCE,
                        skill_transform.translation.y,
                        camera_position.z + direction.z * ICE_CONE_SPAWN_DISTANCE,
                    )
                }
                Err(_) => skill_transform.translation + skill_transform.forward() * 2.0,
            };
            spawn_ice_cone_attack(&mut commands, &asset_server, ice_position);

            // 氷片の一斉射出エフェクト（純粋なビジュアル。ダメージは
            // 上の IceConeAttack ゾーンが担当）。照準の正面にドラゴンが
            // いればその足元へ向かって氷片が伸び、いなければ
            // 氷の設置地点へ収束する。
            let aim_forward = camera_query
                .single()
                .ok()
                .map(|camera| {
                    let forward = camera.forward();
                    Vec3::new(forward.x, 0.0, forward.z)
                })
                .filter(|forward| forward.length_squared() > 1e-4)
                .unwrap_or_else(|| transform.rotation * Vec3::NEG_Z);
            let volley_target = ice_volley_target(
                dragon_query.single().ok().map(|(_, global)| global.translation()),
                aim_forward,
                skill_transform.translation,
                ice_position,
            );
            crate::gameplay::fx::ice_volley::spawn_ice_volley(
                &mut commands,
                skill_transform.translation,
                volley_target,
            );

            // 氷の範囲攻撃の衝撃エフェクト
            crate::gameplay::fx::particles::spawn_effect(
                &mut commands,
                &fx_assets,
                crate::gameplay::fx::particles::FxKind::Skill,
                ice_position + Vec3::Y * 0.5,
            );

            character_data.skill_condition.skill_index = Some(2);
            character_data.skill_condition.time = 0.0;

            next_state.set(PlayerSkillBind::Binding);

            continue;
        }

        // ============================================================
        // スキル状態を処理
        // ============================================================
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
/// ドラゴンが照準の正面コーン内にいればドラゴン、そうでなければ
/// プレイヤー（= 実質不発のフォールバック）を返す。
/// ターゲティングマーカー（target_marker.rs）も同じ条件で
/// 「いま狙われている敵」を表示するため pub(crate) で共有する。
pub(crate) fn homing_sword_target(
    dragon: Option<(Entity, Vec3)>,
    aim_forward: Vec3,
    player_pos: Vec3,
    player_entity: Entity,
) -> Entity {
    let Some((entity, dragon_pos)) = dragon else {
        return player_entity;
    };
    let to_dragon = Vec2::new(dragon_pos.x - player_pos.x, dragon_pos.z - player_pos.z);
    let forward = Vec2::new(aim_forward.x, aim_forward.z);
    if to_dragon.length_squared() < 1e-4 || forward.length_squared() < 1e-4 {
        return entity;
    }
    if to_dragon
        .normalize()
        .dot(forward.normalize())
        >= HOMING_SWORD_TARGET_MAX_ANGLE.cos()
    {
        entity
    } else {
        player_entity
    }
}

/// 氷の一斉射出（ビジュアル）の目標点を決める。
/// ドラゴンが照準の正面コーン内にいればその足元を返し、
/// 敵へ向かって氷片が伸びていく見た目にする。
/// コーン外・未出現なら氷の設置地点（フォールバック）を返す。
fn ice_volley_target(
    dragon_pos: Option<Vec3>,
    aim_forward: Vec3,
    player_pos: Vec3,
    fallback: Vec3,
) -> Vec3 {
    let Some(dragon_pos) = dragon_pos else {
        return fallback;
    };
    let to_dragon = Vec2::new(dragon_pos.x - player_pos.x, dragon_pos.z - player_pos.z);
    let forward = Vec2::new(aim_forward.x, aim_forward.z);
    if to_dragon.length_squared() < 1e-4 || forward.length_squared() < 1e-4 {
        return fallback;
    }
    if to_dragon
        .normalize()
        .dot(forward.normalize())
        >= HOMING_SWORD_TARGET_MAX_ANGLE.cos()
    {
        // 着弾点は地面高さに揃える（ドラゴン原点は宙に浮いているため）。
        Vec3::new(dragon_pos.x, player_pos.y, dragon_pos.z)
    } else {
        fallback
    }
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
    mut query: Query<&mut Character, With<Player>>,
) {
    // クールダウンはゲームワールド時間：ポーズ中は止まる（[B3]）。
    if pause_menu.open {
        return;
    }

    let delta_time = time.delta_secs_f64() as f32;

    for mut character_data in &mut query {
        tick_character_cooldowns(&mut character_data, delta_time);
    }
}

fn tick_character_cooldowns(character: &mut Character, delta_time: f32) {
    for cooldown in &mut character.skill_cooltimes_sec {
        *cooldown = (*cooldown - delta_time).max(0.0);
    }

    character.attack_cooldown = (character.attack_cooldown - delta_time).max(0.0);
    // コンボ時間切れはその段数と攻撃状態の両方をリセットする。
    character.combo_timer = (character.combo_timer - delta_time).max(0.0);
    if character.combo_timer <= 0.0 {
        character.combo_step = 0;
        if character.combat_state == CombatState::Attacking {
            character.combat_state = CombatState::Idle;
        }
    }
    character.magic_a_cooldown = (character.magic_a_cooldown - delta_time).max(0.0);
    character.magic_b_cooldown = (character.magic_b_cooldown - delta_time).max(0.0);
    character.guard_cooldown = (character.guard_cooldown - delta_time).max(0.0);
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

    /// この攻撃ですでにヒットした敵（対象ごとに1回のみ）。
    pub hit: AttackHits,
}

/// 見た目の範囲攻撃と、それに対応する時間制限付きダメージゾーンを生成する。
/// 見た目は `3d/crystal/crystal.glb` のGLBオブジェクトを召喚する。
pub fn spawn_ice_cone_attack(
    commands: &mut Commands,
    asset_server: &Res<AssetServer>,
    position: Vec3,
) {
    let crystal_scene =
        asset_server.load(GltfAssetLabel::Scene(0).from_asset(SKILL_CRYSTAL_GLTF));

    // 氷の範囲攻撃をスポーンする。
    // ダメージは物理コリジョンではなく update_ice_cone_attacks の
    // ゾーンチェック（apply_zone_damage）と breakable.rs の距離判定で
    // 適用されるため、物理コライダーは付けない。
    // 以前は半径4mの静的球コライダーを付けていたが、スポーン地点が
    // プレイヤーの至近にあるためプレイヤーが球の内側に埋まり、
    // 地形回復・物理に押し戻されて動けなくなる問題があった。
    commands.spawn((
        IceConeAttack {
            duration: ICE_CONE_DURATION,
            damage: ICE_CONE_DAMAGE,
            hit: AttackHits {
                targets: Vec::new(),
            },
        },
        Transform::from_translation(position).with_scale(Vec3::splat(ICE_CONE_CRYSTAL_SCALE)),
        GlobalTransform::default(),
        WorldAssetRoot(crystal_scene),
        GameplayEntity,
    ));
}

/// 氷の範囲内の敵に対象ごと1回ずつダメージを与え、期限切れの攻撃を削除する。
pub fn update_ice_cone_attacks(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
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
        let damage = ice_cone.damage;
        apply_zone_damage(
            &mut ice_cone.hit,
            transform.translation(),
            ICE_CONE_RANGE,
            damage,
            Team::Player,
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
        character.guard_cooldown = 0.25;
        character.sprint_cooldown = 0.5;
        character.dodge_cooldown = 0.75;

        tick_character_cooldowns(&mut character, 0.5);

        assert_eq!(character.skill_cooltimes_sec, vec![0.0, 0.5]);
        assert_eq!(character.attack_cooldown, 0.0);
        assert_eq!(character.combo_timer, 0.0);
        assert_eq!(character.combo_step, 0);
        assert_eq!(character.combat_state, CombatState::Idle);
        assert_eq!(character.magic_a_cooldown, 0.0);
        assert_eq!(character.magic_b_cooldown, 1.0);
        assert_eq!(character.guard_cooldown, 0.0);
        assert_eq!(character.sprint_cooldown, 0.0);
        assert_eq!(character.dodge_cooldown, 0.25);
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
            homing_sword_target(front, aim, player_pos, player),
            dragon
        );

        // 背後のドラゴン → 狙わない（プレイヤーへフォールバック）。
        let behind = Some((dragon, Vec3::new(0.0, 10.0, 15.0)));
        assert_eq!(
            homing_sword_target(behind, aim, player_pos, player),
            player
        );

        // ドラゴン未出現 → フォールバック。
        assert_eq!(homing_sword_target(None, aim, player_pos, player), player);
    }

    #[test]
    fn ice_volley_aims_at_a_dragon_inside_the_aim_cone() {
        let player_pos = Vec3::ZERO;
        let fallback = Vec3::new(0.0, 0.0, -5.0);
        // 正面は -Z（Bevy の forward）。
        let aim = Vec3::NEG_Z;

        // 正面のドラゴン → その足元（プレイヤーと同じ高さ）を狙う。
        let front = Some(Vec3::new(3.0, 9.5, -15.0));
        let target = ice_volley_target(front, aim, player_pos, fallback);
        assert_eq!(target, Vec3::new(3.0, 0.0, -15.0));

        // 背後のドラゴン → フォールバック（氷の設置地点）。
        let behind = Some(Vec3::new(0.0, 9.5, 15.0));
        assert_eq!(ice_volley_target(behind, aim, player_pos, fallback), fallback);

        // ドラゴン未出現 → フォールバック。
        assert_eq!(ice_volley_target(None, aim, player_pos, fallback), fallback);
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
    fn ice_cone_damages_each_enemy_only_once() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(PauseMenuState::default())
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
                damage: ICE_CONE_DAMAGE,
                hit: AttackHits {
                    targets: Vec::new(),
                },
            },
            GlobalTransform::default(),
        ));

        app.update();
        app.update();

        let character = app.world().get::<Character>(enemy).unwrap();
        assert_eq!(character.damage_detection_total, ICE_CONE_DAMAGE);
    }
}
