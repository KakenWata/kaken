use super::*;
use crate::gameplay::run_stats::RunStats;
use crate::gameplay::sound::{
    play_combat_parry, play_combat_sword_hit, play_dragon_roar, play_parry_whiff, play_player_hurt,
};
use avian3d::collision::*;

/// Hit-stop + stylized VFX + juice feedback writers grouped into one
/// `SystemParam` because `damage_detection` sits at Bevy's 16-param
/// system limit.
#[derive(bevy::ecs::system::SystemParam)]
pub struct CombatFeedback<'w, 's> {
    pub hit_stop: ResMut<'w, crate::gameplay::fx::hit_stop::HitStop>,
    pub vfx: MessageWriter<'w, crate::vfx::bridge::StylizedVfxEvent>,
    pub juice: MessageWriter<'w, crate::vfx::juice::HitJuiceEvent>,
    /// パリィ接触リング生成要求（damage_detection の引数上限対策で
    /// CombatFeedback に同居させている）。
    pub parry_impact: MessageWriter<'w, crate::gameplay::fx::parry_impact::ParryImpactEvent>,
    /// パリィ接触面法線の推定用。`last_hit_source`（攻撃側エンティティ）の
    /// 位置を読み、接触点→攻撃者方向を法線とする。
    /// `GlobalTransform` の読み取り専用なので `characters` クエリの
    /// `&mut Transform` とは競合しない。
    pub attacker_transforms: Query<'w, 's, &'static GlobalTransform>,
}

#[derive(Component)]
pub struct DamageArea {
    pub damage: i32,
    pub team: Team,
}

#[derive(Component)]
pub struct AttackHits {
    pub targets: Vec<Entity>,
}

pub const INVINCIBILITY_DURATION: std::time::Duration = std::time::Duration::from_millis(500);

pub const MIN_HIT_HALF_SIZE: f32 = 0.2;

/// Direction-indicator lifetime after taking damage [seconds].
pub const DAMAGE_DIR_INDICATOR_SECS: f32 = 1.4;

/// 防御判定結果（`last_defense_result`）の表示持続時間[秒]。
/// デバッグHUDが「最後の判定と理由」を読めるだけの長さにする。
pub const DEFENSE_RESULT_DISPLAY_SECS: f32 = 4.0;

// 1ヒット分のHPダメージと反射ダメージを返す。
// パリィ成功時は被弾0・全ダメージ反射、それ以外は素通し
// （ガード軽減は廃止済み）。
fn calculate_damage(incoming_damage: i32, perfect_parry: bool) -> (i32, i32) {
    if perfect_parry {
        (
            0,
            (incoming_damage as f32 * super::PARRY_DAMAGE_MULTIPLIER).round() as i32,
        )
    } else {
        (incoming_damage, 0)
    }
}

/// Marker entity requesting a parry screen pulse. `damage_detection`
/// spawns one on parry success; `update_parry_screen_pulse` consumes
/// it, avoiding an extra system parameter on the hot damage path.
#[derive(Component)]
pub struct ParryPulseRequest;

/// キャラクターのヒットボックス全体サイズを半幅に変換したもの。
pub fn hit_half_size(character: &Character) -> Vec3 {
    let half = character.damage_detection_scale * 0.5;

    Vec3::new(
        half.x.max(MIN_HIT_HALF_SIZE),
        half.y.max(MIN_HIT_HALF_SIZE),
        half.z.max(MIN_HIT_HALF_SIZE),
    )
}

fn world_position(
    global_transform: Option<&GlobalTransform>,
    transform: Option<&Transform>,
) -> Option<Vec3> {
    global_transform
        .map(GlobalTransform::translation)
        .or_else(|| transform.map(|transform| transform.translation))
}

/// 回避中（`CombatState::Dodging`）の敵攻撃を無効化する判定。
/// `SILVER_PALACE_COMBAT_REWORK` 有効時はロール前半の
/// `DODGE_IFRAME_SECS` のみ無敵（過剰な全身無敵を避け、
/// タイミング重視の回避体験にする）。
fn is_evading(team: Team, character: &Character) -> bool {
    if team != Team::Enemy
        || character.team != Team::Player
        || character.combat_state != super::CombatState::Dodging
    {
        return false;
    }
    if crate::gameplay::combat::SILVER_PALACE_COMBAT_REWORK {
        character.dodge_timer > super::DODGE_ACTIVE_SECS - super::DODGE_IFRAME_SECS
    } else {
        true
    }
}

/// JUST回避：回避判定に加えて「ロール開始から
/// `JUST_DODGE_WINDOW_SECS` 以内に回避した」ことを要求する。
/// `dodge_timer` は `DODGE_ACTIVE_SECS` から減算されるため、
/// 残りが `DODGE_ACTIVE_SECS - JUST_DODGE_WINDOW_SECS` を超える
/// ＝ロール開始からの経過が窓以内、となる。
/// ジャスト回避のボーナス（スローモーション・スコア・ポップアップ）
/// だけをこの判定でゲートし、回避そのものの無敵は `is_evading` が担う。
fn is_just_dodge(team: Team, character: &Character) -> bool {
    is_evading(team, character)
        && character.dodge_timer > super::DODGE_ACTIVE_SECS - super::JUST_DODGE_WINDOW_SECS
}

/// ゾーン攻撃へ「攻撃者の正面方向」制約を付ける指定。
/// `origin` から見て `forward` の水平方向 `max_angle` 以内にいる対象だけが
/// ダメージを受ける。`None` なら従来どおり全方向にヒットする
/// （投射物・範囲攻撃・ドラゴン攻撃はこちらを使う）。
#[derive(Clone, Copy, Debug)]
pub struct ZoneFacing {
    pub origin: Vec3,
    pub forward: Vec3,
    /// 許容する半角（ラジアン）。
    pub max_angle: f32,
}

/// `target_pos` が `facing` の正面コーン内にいるか（水平方向で判定）。
/// 真上・真下や forward が潰れた場合は判定不能として true を返す。
fn zone_facing_allows(facing: ZoneFacing, target_pos: Vec3) -> bool {
    let to_target = Vec2::new(
        target_pos.x - facing.origin.x,
        target_pos.z - facing.origin.z,
    );
    let forward = Vec2::new(facing.forward.x, facing.forward.z);
    if to_target.length_squared() < 1e-4 || forward.length_squared() < 1e-4 {
        return true;
    }
    to_target.normalize().dot(forward.normalize()) >= facing.max_angle.cos()
}

/// 主たる攻撃判定ゾーンのダメージ経路。
/// 戻り値はJUST回避で無効化した攻撃判定の数（リザルト集計用）。
/// `facing` を渡すと、攻撃者の正面コーン外にいる対象はダメージを受けない
/// （その対象は hits にも登録されないので、向きを変えれば後から当てられる）。
/// `only_target` を渡すとそのエンティティ以外にはダメージを与えない
/// （ホーミング武器が「狙った対象にだけ当たる」ための絞り込み）。
/// `parryable` は敵→プレイヤーの攻撃にだけ意味を持ち、
/// `Some(false)`（パリィ不可＝赤）で蓄積ダメージへ
/// `pending_unparryable` を立てる。`None` はパリィ判定に影響しない。
pub fn apply_zone_damage(
    hits: &mut AttackHits,
    center: Vec3,
    radius: f32,
    damage: i32,
    team: Team,
    facing: Option<ZoneFacing>,
    only_target: Option<Entity>,
    parryable: Option<bool>,
    characters: &mut Query<(Entity, &mut Character, &GlobalTransform)>,
) -> u32 {
    apply_zone_damage_with_source(
        hits,
        center,
        radius,
        damage,
        team,
        facing,
        only_target,
        parryable,
        None,
        characters,
    )
}

/// `apply_zone_damage` に攻撃元エンティティ `source` を渡せる版。
/// 敵→プレイヤーのヒット時に `last_hit_source` を記録し、
/// パリィ反射が攻撃元へ正確に飛ぶようにする。
#[allow(clippy::too_many_arguments)]
pub fn apply_zone_damage_with_source(
    hits: &mut AttackHits,
    center: Vec3,
    radius: f32,
    damage: i32,
    team: Team,
    facing: Option<ZoneFacing>,
    only_target: Option<Entity>,
    parryable: Option<bool>,
    source: Option<Entity>,
    characters: &mut Query<(Entity, &mut Character, &GlobalTransform)>,
) -> u32 {
    let radius_sq = radius * radius;
    let mut just_dodge_count = 0;

    for (entity, mut character, transform) in characters.iter_mut() {
        if character.team == team {
            continue;
        }

        if only_target.is_some_and(|target| entity != target) {
            continue;
        }

        if hits.targets.contains(&entity) {
            continue;
        }

        let to_center = center - transform.translation();
        let half = hit_half_size(&character);
        let closest = to_center.clamp(-half, half);
        let distance_sq = (to_center - closest).length_squared();
        let facing_ok =
            facing.is_none_or(|facing| zone_facing_allows(facing, transform.translation()));

        if distance_sq <= radius_sq && facing_ok {
            if is_evading(team, &character) {
                hits.targets.push(entity);
                let just = is_just_dodge(team, &character)
                    || (character.team == Team::Player
                        && crate::gameplay::debug_flags::force_just_dodge_enabled());
                if just {
                    just_dodge_count += 1;
                    if character.team == Team::Player {
                        character.just_dodge_success_count =
                            character.just_dodge_success_count.saturating_add(1);
                        if crate::gameplay::combat::ENABLE_DODGE_COUNTER {
                            character.dodge_counter_timer = super::DODGE_COUNTER_WINDOW_SECS;
                            character.counter_strike_ready = true;
                        }
                        character.reactor_gauge += super::JUST_DODGE_REACTOR_GAIN;
                    }
                }
                if character.team == Team::Player {
                    character.last_defense_result = Some(if just {
                        super::DefenseResultKind::JustDodge
                    } else {
                        super::DefenseResultKind::Dodge
                    });
                    character.last_defense_timer = DEFENSE_RESULT_DISPLAY_SECS;
                }
                info!(
                    "[{}] target={:?}, attack_center={:?}, target_pos={:?}",
                    if just { "JUST回避" } else { "回避" },
                    entity,
                    center,
                    transform.translation(),
                );
                continue;
            }

            info!(
                "[ZONE HIT] target={:?}, team={:?}, hp_before={}, \
                 damage={}, center={:?}, target_pos={:?}, \
                 hit_half_size={:?}, radius={}, distance_sq={}",
                entity,
                character.team,
                character.hp,
                damage,
                center,
                transform.translation(),
                half,
                radius,
                distance_sq,
            );

            hits.targets.push(entity);
            character.damage_detection_total += damage;
            character.damage_detection_position = Some(transform.translation() + closest);
            if source.is_some() {
                character.last_hit_source = source;
            }
            // 敵の「パリィ不可」攻撃がプレイヤーへ当たった記録。
            // パリィ可能な攻撃と混在した場合も安全側（失敗）に倒す。
            if team == Team::Enemy && character.team == Team::Player && parryable == Some(false) {
                character.pending_unparryable = true;
            }

            info!(
                "[ZONE HIT] target={:?}, accumulated_damage={}",
                entity, character.damage_detection_total,
            );
        }
    }

    just_dodge_count
}

// ============================================================================
// ヒットフィードバック用コンポーネント
// ============================================================================

/// ダメージ数値UIを載せる全画面レイヤー。
/// カメラも持たないただのUIノードで、最初のダメージ数値が
/// スポーンされた時点で遅延生成される。
#[derive(Component)]
pub struct DamageNumberLayer;

/// ダメージ数値の種類。サイズと表示時間を差別化して
/// 通常ヒット/被弾/パリィの手応えを視覚的に伝える。
/// 見た目は全種類とも氷グラデーションの数字スプライト
/// （`assets/ui/damage/d0.png`〜`d9.png`）で統一する。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageNumberKind {
    /// 敵への通常ヒット。
    Normal,
    /// プレイヤー被弾。
    PlayerHurt,
    /// パリィ反射ダメージ。
    Parry,
}

impl DamageNumberKind {
    /// (数字の表示高さ[px], 寿命[s]) のスタイル。
    fn style(self) -> (f32, f32) {
        match self {
            Self::Normal => (DAMAGE_NUMBER_HEIGHT, DAMAGE_NUMBER_LIFETIME_SECS),
            Self::PlayerHurt => (DAMAGE_NUMBER_HEIGHT * 1.1, DAMAGE_NUMBER_LIFETIME_SECS),
            Self::Parry => (
                DAMAGE_NUMBER_HEIGHT * 1.6,
                DAMAGE_NUMBER_LIFETIME_SECS * 1.3,
            ),
        }
    }
}

/// ダメージ数値を構成する1桁のスプライト。
#[derive(Component)]
pub struct DamageDigit;

#[derive(Component)]
pub struct DamageNumber {
    /// 数値が追従する対象エンティティ。
    pub target: Entity,
    pub timer: Timer,
    /// 桁スプライトの基準表示サイズ[px]。縮小アニメーションの基準値。
    digit_width: f32,
    digit_height: f32,
    /// 数値全体の半幅[px]。スポーン時に1回だけ計算する。
    half_width: f32,
    /// 対象の原点からヒット座標までのオフセット。
    target_offset: Vec3,
    /// 対象が消えた場合に備えて、直近のワールド座標を保持する。
    last_world_pos: Vec3,
}

#[derive(Component)]
pub struct HitFlash {
    pub timer: Timer,
    /// 前フレームに掛けたスケール倍率（他アニメータの基準スケールを壊さない）。
    pub last_factor: f32,
}

/// 被弾フリンチアニメーションの再生タイマー（`PLAYER_HURT_REACTION`）。
/// プレイヤーが実際にダメージを受けた時に `damage_detection` が
/// 差し替え、`player_animation` が全身オーバーライドとして再生する。
#[derive(Component)]
pub struct PlayerHurtReaction {
    pub timer: Timer,
}

/// 死亡モーション再生中マーカー（`PLAYER_DEATH_ANIMATION`）。
/// 付与されている間 `player_animation` は death クリップを全身再生し、
/// `PendingPlayerGameOver` のタイマー終了後に GameOver へ遷移する。
#[derive(Component)]
pub struct PlayerDeathReaction;

/// GameOver 遷移前に死亡モーションを見せるための遅延タイマー。
/// `PendingVictory`（ドラゴン撃破→GameClear）と同じ常駐リソース方式。
#[derive(Resource, Default)]
pub struct PendingPlayerGameOver {
    pub timer: Option<Timer>,
}

/// 死亡モーション（death.glb, 約2.4s）の尺に合わせた遷移遅延[秒]。
pub const PLAYER_DEATH_DELAY_SECS: f32 = 2.1;
/// 被弾フリンチ1回の再生時間[秒]。
pub const PLAYER_HURT_REACTION_SECS: f32 = 0.55;

/// `PendingPlayerGameOver` を進め、時間切れで `GameOver` へ遷移する。
/// ポーズ中はタイマーを止める（victory シーケンスと同じ方式）。
pub fn update_pending_player_game_over(
    time: Res<Time>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    mut pending: ResMut<PendingPlayerGameOver>,
    mut next_state: ResMut<NextState<crate::AppState>>,
) {
    let Some(timer) = pending.timer.as_mut() else {
        return;
    };
    if pause_menu.open {
        return;
    }
    timer.tick(time.delta());
    if timer.is_finished() {
        pending.timer = None;
        next_state.set(crate::AppState::GameOver);
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Team {
    Player,
    Enemy,
}

/// 物理コリジョンによるフォールバックダメージ経路。
/// コライダーが接触した敵対キャラクターにダメージを与える。
pub fn damage_detection_collision_start(
    event: On<collision_events::CollisionStart>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    mut characters: Query<(&mut Character, Option<&GlobalTransform>, Option<&Transform>)>,
    damage_areas: Query<(&DamageArea, Option<&GlobalTransform>, Option<&Transform>)>,
) {
    if pause_menu.open {
        return;
    }
    let entity1 = event.collider1;
    let entity2 = event.collider2;

    if let Ok((mut character, character_global, character_local)) = characters.get_mut(entity1) {
        if let Ok((damage_area, damage_global, damage_local)) = damage_areas.get(entity2) {
            if character.team != damage_area.team && !is_evading(damage_area.team, &character) {
                // 無敵中は持ち越さない
                if character.invincibility_timer.remaining_secs() > 0.0 {
                    // 何もしない
                } else {
                    info!(
                        "[COLLISION DAMAGE] target={:?}, team={:?}, \
                         damage={}, accumulated_before={}",
                        entity1,
                        character.team,
                        damage_area.damage,
                        character.damage_detection_total,
                    );

                    character.damage_detection_total += damage_area.damage;
                    character.last_hit_source = Some(entity2);
                    // Collision経路は攻撃属性を持たないため、プレイヤーへの敵攻撃は
                    // パリィ可否不明として扱わず「不可」寄りにする（誤パリィ成功防止）。
                    if damage_area.team == Team::Enemy && character.team == Team::Player {
                        character.pending_unparryable = true;
                    }
                    if let (Some(target_pos), Some(area_pos)) = (
                        world_position(character_global, character_local),
                        world_position(damage_global, damage_local),
                    ) {
                        let half_size = hit_half_size(&character);
                        let contact_offset = (area_pos - target_pos).clamp(-half_size, half_size);
                        character.damage_detection_position = Some(target_pos + contact_offset);
                    }
                }
            }
        }
    }

    if let Ok((mut character, character_global, character_local)) = characters.get_mut(entity2) {
        if let Ok((damage_area, damage_global, damage_local)) = damage_areas.get(entity1) {
            if character.team != damage_area.team && !is_evading(damage_area.team, &character) {
                if character.invincibility_timer.remaining_secs() > 0.0 {
                    // 何もしない
                } else {
                    info!(
                        "[COLLISION DAMAGE] target={:?}, team={:?}, \
                         damage={}, accumulated_before={}",
                        entity2,
                        character.team,
                        damage_area.damage,
                        character.damage_detection_total,
                    );

                    character.damage_detection_total += damage_area.damage;
                    character.last_hit_source = Some(entity1);
                    if damage_area.team == Team::Enemy && character.team == Team::Player {
                        character.pending_unparryable = true;
                    }
                    if let (Some(target_pos), Some(area_pos)) = (
                        world_position(character_global, character_local),
                        world_position(damage_global, damage_local),
                    ) {
                        let half_size = hit_half_size(&character);
                        let contact_offset = (area_pos - target_pos).clamp(-half_size, half_size);
                        character.damage_detection_position = Some(target_pos + contact_offset);
                    }
                }
            }
        }
    }
}

/// 累積ダメージを適用し、無敵処理と死亡遷移を行う。
pub fn damage_detection(
    time: Res<Time>,
    mut characters: Query<(
        Entity,
        &mut Character,
        &mut Transform,
        Option<&GlobalTransform>,
        Has<crate::gameplay::Dragon>,
        Has<PlayerDeathReaction>,
    )>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    mut commands: Commands,
    mut screen_shake: ResMut<crate::gameplay::camera::ScreenShake>,
    asset_server: Res<AssetServer>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
    fx_assets: Res<crate::gameplay::fx::particles::FxAssets>,
    ui_font: Res<crate::UiFont>,
    settings: Res<crate::menu::settings::GameSettings>,
    mut combat_fx: CombatFeedback,
    damage_number_layers: Query<Entity, With<DamageNumberLayer>>,
    mut run_stats: Option<ResMut<RunStats>>,
    mut next_state: ResMut<NextState<crate::AppState>>,
) {
    if pause_menu.open {
        return;
    }

    let mut reflected_damage = 0;
    let mut reflect_source: Option<Entity> = None;
    let dt = time.delta_secs();

    for (entity, mut character, transform, global_transform, is_dragon, is_dying) in
        characters.iter_mut()
    {
        // Parry-related timers tick on game world time (this system
        // early-returns while the pause menu is open).
        let parry_window_was_open = character.parry_window > 0.0;
        character.parry_window = (character.parry_window - dt).max(0.0);
        character.parry_cooldown = (character.parry_cooldown - dt).max(0.0);
        character.parry_counter_timer = (character.parry_counter_timer - dt).max(0.0);
        character.dodge_counter_timer = (character.dodge_counter_timer - dt).max(0.0);
        if character.parry_counter_timer <= 0.0 && character.dodge_counter_timer <= 0.0 {
            character.counter_strike_ready = false;
        }
        character.parry_recovery = (character.parry_recovery - dt).max(0.0);
        character.dodge_timer = (character.dodge_timer - dt).max(0.0);
        character.stamina_flash_timer = (character.stamina_flash_timer - dt).max(0.0);
        if is_dragon && character.dragon_broken_timer > 0.0 {
            character.dragon_broken_timer = (character.dragon_broken_timer - dt).max(0.0);
        }

        // 共通戦闘スタミナ: プレイヤーのみ回復させる（敵側は不要）。
        if character.team == Team::Player {
            if character.parry_stamina_delay > 0.0 {
                character.parry_stamina_delay = (character.parry_stamina_delay - dt).max(0.0);
            } else if character.parry_stamina < super::COMBAT_STAMINA_MAX {
                character.parry_stamina = (character.parry_stamina
                    + super::COMBAT_STAMINA_REGEN_PER_SEC * dt)
                    .min(super::COMBAT_STAMINA_MAX);
            }
        }

        // Whiff: a parry window that expired unused grants brief
        // recovery frames, which lock out attacks/dodges/skills/parries
        // and prevent blind R_Click mashing.
        if parry_window_was_open && character.parry_window <= 0.0 && character.team == Team::Player
        {
            character.parry_recovery = super::PARRY_WHIFF_RECOVERY_SECS;
            character.parry_fail_count = character.parry_fail_count.saturating_add(1);
            character.last_defense_result = Some(super::DefenseResultKind::ParryWhiff);
            character.last_defense_timer = DEFENSE_RESULT_DISPLAY_SECS;
            play_parry_whiff(&sound_assets, &sound_settings, &audio);
        }

        // Damage-direction indicator lifetime.
        character.last_damage_dir_timer = (character.last_damage_dir_timer - dt).max(0.0);
        if character.last_damage_dir_timer <= 0.0 {
            character.last_damage_dir = None;
        }

        // 防御判定結果の表示持続時間。
        character.last_defense_timer = (character.last_defense_timer - dt).max(0.0);
        if character.last_defense_timer <= 0.0 {
            character.last_defense_result = None;
        }

        let incoming_damage = character.damage_detection_total;
        let invincibility_remaining = character.invincibility_timer.remaining_secs();

        // ダメージ保留中のみログ出力し、通常フレームは静かに保つ。
        if incoming_damage != 0 {
            info!(
                "[DAMAGE CHECK] entity={:?}, team={:?}, \
                 hp_before={}, incoming_damage={}, invincibility={:.3}s",
                entity, character.team, character.hp, incoming_damage, invincibility_remaining,
            );
        }

        if incoming_damage == 0 {
            continue;
        }

        // バグ修正: 無敵中の保留ダメージは完全に破棄する（無敵明けに
        // 過去ダメージが持ち越されて誤被弾する問題を防止）。
        if invincibility_remaining > 0.0 {
            info!(
                "[DAMAGE SKIPPED: INVINCIBLE] entity={:?}, \
                 team={:?}, pending_damage={}, remaining={:.3}s",
                entity, character.team, incoming_damage, invincibility_remaining,
            );
            character.damage_detection_total = 0;
            character.damage_detection_position = None;
            character.pending_unparryable = false;
            character.last_hit_source = None;
            continue;
        }

        // Silver Palace style parry: the judgement window opened by the
        // R_Click edge only succeeds when a PARRYABLE attack lands
        // before it closes. Unparryable (red) and interruptible (blue)
        // attacks set `pending_unparryable` and always beat the parry.
        let parry_window_active = character.team == Team::Player && character.parry_window > 0.0;
        let parry_blocked_by_unparryable = parry_window_active && character.pending_unparryable;
        let is_perfect_parry = parry_window_active && !character.pending_unparryable;

        // パリィ成功／被弾の音源分離：敵への通常命中時のみ剣ヒットSEを鳴らす。
        if character.team == Team::Enemy && !is_perfect_parry {
            play_combat_sword_hit(&sound_assets, &sound_settings, &audio);
        }

        // Parry success: consume window, refund part of stamina, open counter window.
        if is_perfect_parry {
            character.parry_window = 0.0;
            character.parry_counter_timer = super::PARRY_COUNTER_WINDOW_SECS;
            character.counter_strike_ready = true;
            character.parry_success_count = character.parry_success_count.saturating_add(1);
            character.parry_stamina = (character.parry_stamina + super::PARRY_STAMINA_REFUND)
                .min(super::COMBAT_STAMINA_MAX);
            character.reactor_gauge += super::PARRY_REACTOR_GAIN;
            reflect_source = character.last_hit_source;
            play_combat_parry(&sound_assets, &sound_settings, &audio);
        } else if parry_blocked_by_unparryable {
            // バグ修正: パリィ不可攻撃で被弾した時は即座に窓を閉じ、
            // 後からの空振り硬直 / ParryWhiff 上書き二重ペナルティを防ぐ。
            character.parry_window = 0.0;
            character.parry_fail_count = character.parry_fail_count.saturating_add(1);
            character.dodge_fail_count = character.dodge_fail_count.saturating_add(1);
        }

        // パリィ反射ダメージの予約フラグを消費する。
        let was_parry_reflect = std::mem::take(&mut character.parry_reflect_pending);

        // ブレイク弱体中のドラゴンへの致命（Execution）ボーナス。
        let execution_boost = crate::gameplay::combat::ENABLE_EXECUTION_BONUS
            && is_dragon
            && character.dragon_broken_timer > 0.0
            && !was_parry_reflect;
        let effective_incoming = if execution_boost {
            (incoming_damage as f32 * super::EXECUTION_DAMAGE_MULTIPLIER).round() as i32
        } else {
            incoming_damage
        };

        let (applied_damage, parried_damage) =
            calculate_damage(effective_incoming, is_perfect_parry);
        if parried_damage > 0 {
            reflected_damage = parried_damage;
        }

        // 防御判定結果を記録（デバッグHUD用）。
        if character.team == Team::Player {
            let kind = if is_perfect_parry {
                Some(super::DefenseResultKind::ParrySuccess)
            } else if parry_blocked_by_unparryable {
                Some(super::DefenseResultKind::ParryBlocked)
            } else if applied_damage > 0 {
                if character.combat_state == super::CombatState::Dodging {
                    character.dodge_fail_count = character.dodge_fail_count.saturating_add(1);
                }
                Some(super::DefenseResultKind::Hurt)
            } else {
                None
            };
            if let Some(kind) = kind {
                character.last_defense_result = Some(kind);
                character.last_defense_timer = DEFENSE_RESULT_DISPLAY_SECS;
            }
        }

        character.hp -= applied_damage;

        if character.hp < 0 {
            character.hp = 0;
        }

        // プレイヤー被弾リアクション：短いフリンチを全身に再生する。
        // パリィ反射・死亡時は別経路（death が優先）が担うため、
        // ここでは「生きていて実際に削られた」場合だけ発火する。
        if character.team == Team::Player
            && applied_damage > 0
            && character.hp > 0
            && crate::gameplay::constants::PLAYER_HURT_REACTION
        {
            commands.entity(entity).insert(PlayerHurtReaction {
                timer: Timer::from_seconds(PLAYER_HURT_REACTION_SECS, TimerMode::Once),
            });
        }

        // プレイヤーが実際にダメージを受けたときだけ被弾リアクション音を鳴らす
        // （ガード軽減・パリィで0ダメージの場合は鳴らさない）。
        if character.team == Team::Player && applied_damage > 0 {
            play_player_hurt(&sound_assets, &sound_settings, &audio);
            // 画面端の方向インジケータ用に、ダメージ源への水平方向を記録する。
            let hit_pos = character
                .damage_detection_position
                .unwrap_or(transform.translation);
            let to_source = hit_pos - transform.translation;
            let flat = Vec3::new(to_source.x, 0.0, to_source.z);
            if flat.length_squared() > 1e-4 {
                character.last_damage_dir = Some(flat.normalize());
                character.last_damage_dir_timer = DAMAGE_DIR_INDICATOR_SECS;
            }
        }

        if character.team == Team::Player
            && let Some(stats) = run_stats.as_deref_mut()
        {
            stats.record_damage_taken(applied_damage);
            if is_perfect_parry {
                stats.record_parry_success();
            }
        }

        info!(
            "[DAMAGE APPLIED] entity={:?}, team={:?}, \
             incoming={}, applied={}, hp_after={}, perfect_parry={}",
            entity, character.team, incoming_damage, applied_damage, character.hp, is_perfect_parry,
        );

        character
            .invincibility_timer
            .set_duration(INVINCIBILITY_DURATION);
        character.invincibility_timer.reset();

        if applied_damage > 0 {
            let target_world_pos =
                world_position(global_transform, Some(&transform)).unwrap_or(transform.translation);
            let initial_pos = character
                .damage_detection_position
                .take()
                .unwrap_or(target_world_pos + Vec3::Y * DAMAGE_NUMBER_WORLD_HEIGHT);

            // ダメージ数値の親レイヤー。初回ヒット時に遅延生成する。
            let damage_number_layer = damage_number_layers.iter().next().unwrap_or_else(|| {
                commands
                    .spawn((
                        DamageNumberLayer,
                        Node {
                            position_type: PositionType::Absolute,
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                    ))
                    .id()
            });

            // ダメージ数値の種類：パリィ反射 > プレイヤー被弾 > 通常ヒット。
            let number_kind = if was_parry_reflect {
                DamageNumberKind::Parry
            } else if character.team == Team::Player {
                DamageNumberKind::PlayerHurt
            } else {
                DamageNumberKind::Normal
            };

            spawn_damage_number(
                &mut commands,
                &asset_server,
                damage_number_layer,
                entity,
                initial_pos,
                target_world_pos,
                applied_damage,
                number_kind,
            );

            // Hero Core impact flare at the damage contact point.
            // Enemy hits get the full 4-point burst; player hits a
            // smaller 8-point snap so being hit also reads clearly.
            let (points, scale) = match number_kind {
                DamageNumberKind::PlayerHurt => (8.0, 0.7),
                _ => (4.0, 1.0),
            };
            combat_fx
                .vfx
                .write(crate::vfx::bridge::StylizedVfxEvent::Impact {
                    position: initial_pos,
                    scale,
                    points,
                });
            combat_fx.juice.write(crate::vfx::juice::HitJuiceEvent {
                position: initial_pos,
                kind: if number_kind == DamageNumberKind::PlayerHurt {
                    crate::vfx::juice::JuiceKind::Hit
                } else {
                    crate::vfx::juice::JuiceKind::HeavyHit
                },
                strength: 1.0,
            });
        }

        if settings.fx_hit_flash_enabled {
            spawn_hit_flash(&mut commands, entity, transform.scale);
        }

        // ヒット位置にチーム別のパーティクルを出す。
        if settings.fx_hit_particles_enabled {
            crate::gameplay::fx::particles::spawn_effect(
                &mut commands,
                &fx_assets,
                match character.team {
                    Team::Player => crate::gameplay::fx::particles::FxKind::HitPlayer,
                    Team::Enemy => crate::gameplay::fx::particles::FxKind::HitIce,
                },
                transform.translation + Vec3::Y * 1.0,
            );
        }

        // Parry success VFX (screenshot spec): the composite effect is
        // anchored at the actual contact point (damage_detection_position
        // still holds it here — applied_damage is 0 so it was not taken),
        // plus a low-saturation dust puff near the arena floor.
        if is_perfect_parry && settings.fx_parry_effect_enabled {
            let contact = character
                .damage_detection_position
                .unwrap_or_else(|| transform.translation + Vec3::Y * 1.0);

            // 接触面の法線：最優先は「接触点→攻撃側エンティティ」の方向。
            // `last_hit_source` はこのフレームでまだクリアされていない
            // （クリアは 931 行目の反射処理後）。取れない場合は
            // プレイヤー中心→接触点、それも駄目ならプレイヤー正面、
            // 最後にワールドZへフォールバックする。
            let mut contact_normal = character
                .last_hit_source
                .and_then(|src| combat_fx.attacker_transforms.get(src).ok())
                .map(|gt| {
                    (gt.translation() + Vec3::Y - contact).normalize_or_zero()
                })
                .filter(|n| n.length_squared() > 0.04)
                .unwrap_or_default();
            if contact_normal.length_squared() < 0.04 {
                let to_contact = contact - transform.translation;
                contact_normal = to_contact.normalize_or_zero();
            }
            if contact_normal.length_squared() < 0.04 {
                contact_normal = (transform.rotation * Vec3::NEG_Z)
                    .normalize_or_zero();
            }
            if contact_normal.length_squared() < 0.04 {
                contact_normal = Vec3::Z;
            }

            // 接触面に沿ったメッシュリング（エネルギーリング T+0.00 /
            // 衝撃波 T+0.08）。法線方向へ Annulus の面を向ける。
            if crate::gameplay::constants::PARRY_IMPACT_RINGS {
                combat_fx.parry_impact.write(
                    crate::gameplay::fx::parry_impact::ParryImpactEvent {
                        contact,
                        normal: contact_normal,
                    },
                );
            }

            crate::gameplay::fx::particles::spawn_effect(
                &mut commands,
                &fx_assets,
                crate::gameplay::fx::particles::FxKind::Parry,
                contact,
            );

            // T+0.20s: 余韻の残光粒。勢いのある本体系とは時間をずらし、
            // パリィ成功の余韻として静かに漂わせる。
            if crate::gameplay::constants::PARRY_AFTERGLOW_MOTES {
                crate::gameplay::fx::particles::spawn_effect_delayed(
                    &mut commands,
                    crate::gameplay::fx::particles::FxKind::ParryMotes,
                    contact + contact_normal * 0.35,
                    Quat::IDENTITY,
                    0.20,
                    1.4,
                );
            }
            // Ground dust: low, soft, desaturated — grounds the impact.
            let dust_pos = Vec3::new(contact.x, (contact.y - 1.1).max(0.12), contact.z);
            crate::gameplay::fx::particles::spawn_effect(
                &mut commands,
                &fx_assets,
                crate::gameplay::fx::particles::FxKind::Dust,
                dust_pos,
            );
            // Hero Core ice-nova explosion at the parry contact point.
            combat_fx
                .vfx
                .write(crate::vfx::bridge::StylizedVfxEvent::Explosion {
                    position: contact,
                    radius: 2.4,
                });
            // Flat shockwave ring: the "time stops" parry read.
            combat_fx
                .vfx
                .write(crate::vfx::bridge::StylizedVfxEvent::Ring {
                    position: contact,
                    radius: 1.8,
                });
            // Juice layer: hit-stop + shake + FOV punch for the parry.
            combat_fx.juice.write(crate::vfx::juice::HitJuiceEvent {
                position: contact,
                kind: crate::vfx::juice::JuiceKind::Parry,
                strength: 1.2,
            });
            // Subtle desaturation/vignette pulse on the camera
            // (consumed by update_parry_screen_pulse next frame).
            commands.spawn(ParryPulseRequest);
            spawn_defense_popup(
                &mut commands,
                &ui_font.0,
                transform.translation,
                "PARRY!",
                Color::srgb(1.0, 0.85, 0.25),
            );
        }

        if settings.fx_hitstop_enabled {
            let stop_secs = if is_perfect_parry && settings.fx_parry_effect_enabled {
                crate::gameplay::fx::hit_stop::HIT_STOP_ON_PARRY_SECS
            } else if character.team == Team::Enemy {
                crate::gameplay::fx::hit_stop::HIT_STOP_ON_HIT_SECS
            } else {
                crate::gameplay::fx::hit_stop::HIT_STOP_ON_HURT_SECS
            };
            crate::gameplay::fx::hit_stop::trigger_hit_stop(&mut combat_fx.hit_stop, stop_secs);
        }

        if settings.fx_screen_shake_enabled {
            // パリィ成功は通常ヒットより強い画面の揺れで「防ぎ切った」感を出す。
            let shake_strength = if is_perfect_parry { 0.09 } else { 0.035 };
            crate::gameplay::camera::trigger_screen_shake(&mut screen_shake, shake_strength);
        }

        // このヒットを消費し、無敵期間後に再適用されないようにする。
        character.damage_detection_total = 0;
        character.damage_detection_position = None;
        character.pending_unparryable = false;
        character.last_hit_source = None;

        if character.hp <= 0 && character.team == Team::Enemy {
            info!(
                "[DEATH] Enemy entity={:?} reached HP 0; despawning and \
                 requesting GameClear",
                entity,
            );

            // ドラゴン撃破時は消滅の瞬間に演出を出し、
            // 時間差でリザルトへ遷移する（PendingVictory）。
            // 衝撃波は足元（entity原点より DRAGON_FEET_OFFSET 分下）に出す。
            if is_dragon {
                let feet = transform.translation
                    - Vec3::Y * crate::gameplay::dragon::attack::dragon_feet_offset();
                crate::gameplay::fx::particles::spawn_effect(
                    &mut commands,
                    &fx_assets,
                    crate::gameplay::fx::particles::FxKind::Skill,
                    feet,
                );
                // 撃破の余韻：黒い霧と破片で「倒れた」感を出す。
                crate::gameplay::fx::particles::spawn_effect(
                    &mut commands,
                    &fx_assets,
                    crate::gameplay::fx::particles::FxKind::Fog,
                    feet + Vec3::Y * 1.0,
                );
                crate::gameplay::fx::particles::spawn_effect(
                    &mut commands,
                    &fx_assets,
                    crate::gameplay::fx::particles::FxKind::Debris,
                    feet + Vec3::Y * 0.5,
                );
                play_dragon_roar(&sound_assets, &sound_settings, &audio);
                commands.insert_resource(crate::gameplay::victory::PendingVictory::start());
            } else {
                next_state.set(crate::AppState::GameClear);
            }

            commands.entity(entity).despawn();
        }

        if character.hp <= 0 && character.team == Team::Player && !is_dying {
            info!(
                "[DEATH] Player entity={:?} reached HP 0; \
                 requesting GameOver",
                entity,
            );

            // 死亡モーションを見せてから GameOver へ遷移する
            // （PLAYER_DEATH_ANIMATION=false なら従来通り即時）。
            if crate::gameplay::constants::PLAYER_DEATH_ANIMATION {
                commands.entity(entity).insert(PlayerDeathReaction);
                commands.insert_resource(PendingPlayerGameOver {
                    timer: Some(Timer::from_seconds(
                        PLAYER_DEATH_DELAY_SECS,
                        TimerMode::Once,
                    )),
                });
            } else {
                next_state.set(crate::AppState::GameOver);
            }
        }
    }

    if reflected_damage > 0 {
        let mut applied = false;
        if let Some(source_entity) = reflect_source
            && let Ok((entity, mut character, _, global_transform, is_dragon, _)) =
                characters.get_mut(source_entity)
            && character.team == Team::Enemy
        {
            info!(
                "[PARRY REFLECT] target={:?} (source), reflected_damage={}, \
                 accumulated_before={}",
                entity, reflected_damage, character.damage_detection_total,
            );
            character.damage_detection_total += reflected_damage;
            if is_dragon {
                character.break_gauge =
                    (character.break_gauge + super::PARRY_BREAK_GAIN).min(super::BREAK_GAUGE_MAX);
            }
            character.damage_detection_position = global_transform
                .map(|transform| transform.translation() + Vec3::Y * DAMAGE_NUMBER_WORLD_HEIGHT);
            character.parry_reflect_pending = true;
            applied = true;
        }
        if !applied {
            for (entity, mut character, _, global_transform, is_dragon, _) in characters.iter_mut()
            {
                if character.team == Team::Enemy {
                    info!(
                        "[PARRY REFLECT] target={:?} (fallback), reflected_damage={}, \
                         accumulated_before={}",
                        entity, reflected_damage, character.damage_detection_total,
                    );
                    character.damage_detection_total += reflected_damage;
                    if is_dragon {
                        character.break_gauge = (character.break_gauge + super::PARRY_BREAK_GAIN)
                            .min(super::BREAK_GAUGE_MAX);
                    }
                    character.damage_detection_position = global_transform.map(|transform| {
                        transform.translation() + Vec3::Y * DAMAGE_NUMBER_WORLD_HEIGHT
                    });
                    character.parry_reflect_pending = true;
                    break;
                }
            }
        }
    }
}

/// パリィ成功時にキャラクター頭上へ浮かぶ演出テキスト。
/// 白銀の城の「受け流し成功」を一目で分かるようにするための表示。
#[derive(Component)]
pub struct ParryPopupText {
    pub timer: Timer,
}

/// ポップアップの寿命[秒]。
pub const PARRY_POPUP_LIFETIME_SECS: f32 = 0.9;
/// 出現位置の高さ（キャラクター原点からの相対）。
pub const PARRY_POPUP_HEIGHT: f32 = 2.3;
/// Text2d のフォントサイズ。
pub const PARRY_POPUP_FONT_SIZE: f32 = 40.0;
/// Text2d のワールドスケール（フォントサイズはワールド単位に効く）。
pub const PARRY_POPUP_SCALE: f32 = 0.045;
/// 上昇速度[m/s]。
const PARRY_POPUP_RISE_SPEED: f32 = 1.4;
/// 終了前のこの割合だけフェードアウトする。
const PARRY_POPUP_FADE_FRACTION: f32 = 0.4;

/// 防御成功ポップアップ（"PARRY!" / "JUST DODGE!" 等）を生成する。
/// `position` はキャラクターのワールド座標。頭上に出て上昇しながら消える。
pub fn spawn_defense_popup(
    commands: &mut Commands,
    ui_font: &Handle<Font>,
    position: Vec3,
    text: &'static str,
    color: Color,
) {
    commands.spawn((
        ParryPopupText {
            timer: Timer::from_seconds(PARRY_POPUP_LIFETIME_SECS, TimerMode::Once),
        },
        bevy::sprite::Text2d::new(text),
        bevy::text::TextFont {
            font: ui_font.clone().into(),
            font_size: PARRY_POPUP_FONT_SIZE.into(),
            ..default()
        },
        bevy::text::TextColor(color),
        Transform::from_translation(position + Vec3::Y * PARRY_POPUP_HEIGHT)
            .with_scale(Vec3::splat(PARRY_POPUP_SCALE)),
        GlobalTransform::default(),
        Visibility::default(),
    ));
}

/// 「PARRY!」ポップアップを上昇させながらフェードアウトして消す。
/// ポーズメニュー中は進行を止める（他のゲーム内演出と同じ扱い）。
///
/// `ParryPopupText` は名前こそパリィ用だが、実体は「キャラクター頭上に
/// 浮かんで消える戦闘テキスト」全般を担う（"JUST DODGE!" 等も同じ仕組み）。
pub fn update_parry_popups(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    mut query: Query<(
        Entity,
        &mut ParryPopupText,
        &mut Transform,
        &mut bevy::text::TextColor,
    )>,
) {
    if pause_menu.open {
        return;
    }

    let dt = time.delta_secs();

    for (entity, mut popup, mut transform, mut color) in query.iter_mut() {
        popup.timer.tick(time.delta());
        let t = popup.timer.fraction();

        transform.translation.y += PARRY_POPUP_RISE_SPEED * dt;

        // 出現直後に少し大きくはねてから定常サイズへ戻す。
        let pop = 1.0 + 0.4 * (1.0 - (t * 6.0).min(1.0));
        transform.scale = Vec3::splat(PARRY_POPUP_SCALE * pop);

        // 末尾 PARRY_POPUP_FADE_FRACTION の間だけ透明度を下げる。
        let fade_start = 1.0 - PARRY_POPUP_FADE_FRACTION;
        let alpha = if t > fade_start {
            ((1.0 - t) / PARRY_POPUP_FADE_FRACTION).clamp(0.0, 1.0)
        } else {
            1.0
        };
        color.0.set_alpha(alpha);

        if popup.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

/// キャラクターの無敵タイマーをカウントダウンする。
/// ポーズメニュー中はタイマーの進行を止める。
pub fn tick_invincibility_timers(
    time: Res<Time>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    mut characters: Query<&mut Character>,
) {
    if pause_menu.open {
        return;
    }

    for mut character in characters.iter_mut() {
        if character.invincibility_timer.remaining_secs() > 0.0 {
            character.invincibility_timer.tick(time.delta());
        }
    }
}

const DAMAGE_NUMBER_LIFETIME_SECS: f32 = 1.1;
const DAMAGE_NUMBER_RISE_SPEED: f32 = 70.0; // px/s
/// 数字スプライト1枚の表示高さ[px]（通常ヒット時）。
const DAMAGE_NUMBER_HEIGHT: f32 = 56.0;
const DAMAGE_NUMBER_WORLD_HEIGHT: f32 = 2.0;
/// 数字スプライトPNGの幅/高さ比（110x106 で生成）。
const DAMAGE_DIGIT_ASPECT: f32 = 110.0 / 106.0;
/// スポーン直後の拡大率。時間とともに 1.0 を割って縮んでいく。
const DAMAGE_NUMBER_START_SCALE: f32 = 1.35;
const DAMAGE_NUMBER_END_SCALE: f32 = 0.85;
/// 終了前のこの秒数だけフェードアウトする。
const DAMAGE_NUMBER_FADE_SECS: f32 = 0.35;

/// ダメージ数値を桁スプライトの横並びとしてスポーンする。
/// 3D座標からのスクリーン投影は `update_damage_numbers` が毎フレーム行う。
fn spawn_damage_number(
    commands: &mut Commands,
    asset_server: &AssetServer,
    layer: Entity,
    target: Entity,
    initial_pos: Vec3,
    target_world_pos: Vec3,
    damage: i32,
    kind: DamageNumberKind,
) {
    let (height, lifetime) = kind.style();
    let digit_height = height;
    let digit_width = height * DAMAGE_DIGIT_ASPECT;
    let text = damage.to_string();
    let digit_count = text.chars().filter(|c| c.is_ascii_digit()).count();
    let half_width = digit_count as f32 * digit_width * 0.5;

    let number_entity = commands
        .spawn((
            DamageNumber {
                target,
                timer: Timer::from_seconds(lifetime, TimerMode::Once),
                digit_width,
                digit_height,
                half_width,
                target_offset: initial_pos - target_world_pos,
                last_world_pos: initial_pos,
            },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                flex_direction: FlexDirection::Row,
                ..default()
            },
            ChildOf(layer),
            Visibility::Hidden,
        ))
        .id();

    // 桁スプライトは DamageDigit マーカー付きで子にぶら下げる。
    // update_damage_numbers が Children 経由でサイズと透明度を更新する。
    for ch in text.chars() {
        if !ch.is_ascii_digit() {
            continue;
        }
        commands.spawn((
            DamageDigit,
            ImageNode::new(asset_server.load(format!("ui/damage/d{ch}.png"))),
            Node {
                width: Val::Px(digit_width),
                height: Val::Px(digit_height),
                ..default()
            },
            ChildOf(number_entity),
        ));
    }
}

fn spawn_hit_flash(commands: &mut Commands, target_entity: Entity, _base_scale: Vec3) {
    commands.entity(target_entity).insert(HitFlash {
        timer: Timer::from_seconds(0.2, TimerMode::Once),
        last_factor: 1.0,
    });
}

/// ダメージ数値の進行度に応じた縮尺。
/// スポーン時は大きめ（1.35倍）で、時間とともに緩やかに縮んで
/// 終盤は 0.85倍まで小さくなる（残り時間でフェードアウト）。
fn damage_number_scale(progress: f32) -> f32 {
    let p = progress.clamp(0.0, 1.0);
    // イーズアウトで「最初だけ大きく、その後ゆっくり縮む」動きにする。
    let eased = 1.0 - (1.0 - p) * (1.0 - p);
    DAMAGE_NUMBER_START_SCALE + (DAMAGE_NUMBER_END_SCALE - DAMAGE_NUMBER_START_SCALE) * eased
}

/// ダメージ数値をヒット位置に投影し、上昇・縮小・フェードアウトして削除する。
/// 旧実装はText2dをワールド座標の40倍に置いていたため画面に表示されなかった。
pub fn update_damage_numbers(
    time: Res<Time>,
    pause_menu: Option<Res<crate::gameplay::PauseMenuState>>,
    mut commands: Commands,
    mut numbers: Query<
        (
            Entity,
            &mut DamageNumber,
            &Children,
            &mut Node,
            &mut Visibility,
        ),
        Without<DamageDigit>,
    >,
    mut digits: Query<(&mut Node, &mut ImageNode), With<DamageDigit>>,
    anchors: Query<&GlobalTransform, Without<DamageNumber>>,
    camera: Query<(&Camera, &GlobalTransform), With<crate::gameplay::camera::TpsCamera>>,
) {
    if pause_menu.is_some_and(|p| p.open) {
        return;
    }
    let Ok((camera, camera_transform)) = camera.single() else {
        return;
    };
    for (entity, mut number, children, mut node, mut visibility) in numbers.iter_mut() {
        number.timer.tick(time.delta());

        if number.timer.is_finished() {
            commands.entity(entity).despawn();
            continue;
        }

        // 対象を追従する。対象が消えたら直近位置に留まる。
        let world_pos = anchors
            .get(number.target)
            .map(|transform| transform.translation() + number.target_offset)
            .unwrap_or(number.last_world_pos);
        number.last_world_pos = world_pos;

        let Ok(viewport_pos) = camera.world_to_viewport(camera_transform, world_pos) else {
            continue;
        };

        let rise = number.timer.elapsed_secs() * DAMAGE_NUMBER_RISE_SPEED;
        // 全体の縮尺。桁スプライトの実サイズはこの倍率で更新する。
        let scale = damage_number_scale(number.timer.fraction());
        let digit_width = number.digit_width * scale;
        let digit_height = number.digit_height * scale;
        let x = viewport_pos.x - number.half_width * scale;
        let y = viewport_pos.y - digit_height * 0.5 - rise;

        if node.left != Val::Px(x) {
            node.left = Val::Px(x);
        }
        if node.top != Val::Px(y) {
            node.top = Val::Px(y);
        }
        if *visibility != Visibility::Visible {
            *visibility = Visibility::Visible;
        }

        // 終了前の一瞬だけフェードアウト。スプライト自体の色は
        // 変えず、ImageNode のティントアルファで薄くする。
        let alpha = (number.timer.remaining_secs() / DAMAGE_NUMBER_FADE_SECS).clamp(0.0, 1.0);
        for child in children.iter() {
            if let Ok((mut digit_node, mut image)) = digits.get_mut(child) {
                if digit_node.width != Val::Px(digit_width) {
                    digit_node.width = Val::Px(digit_width);
                }
                if digit_node.height != Val::Px(digit_height) {
                    digit_node.height = Val::Px(digit_height);
                }
                let tint = Color::WHITE.with_alpha(alpha);
                if image.color != tint {
                    image.color = tint;
                }
            }
        }
    }
}

/// InGame離脱時に残ったダメージ数値とレイヤーを消す。
/// GameClear/GameOver画面にUIテキストが残り続けるのを防ぐ。
pub fn cleanup_damage_numbers(
    mut commands: Commands,
    numbers: Query<Entity, With<DamageNumber>>,
    layers: Query<Entity, With<DamageNumberLayer>>,
) {
    for entity in numbers.iter().chain(layers.iter()) {
        commands.entity(entity).despawn();
    }
}

/// ヒット時のスケールパルスをアニメーションさせ、終了時に元に戻す。
/// 相対倍率（`new_factor / last_factor`）で適用するため、
/// `PlaceholderAnimator` 等が基準スケールを更新しても競合しない。
pub fn update_hit_flashes(
    time: Res<Time>,
    pause_menu: Option<Res<crate::gameplay::PauseMenuState>>,
    mut commands: Commands,
    mut query: Query<(Entity, &mut HitFlash, &mut Transform)>,
) {
    if pause_menu.is_some_and(|p| p.open) {
        return;
    }
    for (entity, mut hit_flash, mut transform) in query.iter_mut() {
        hit_flash.timer.tick(time.delta());
        let prev = hit_flash.last_factor.max(0.001);

        if hit_flash.timer.is_finished() {
            transform.scale /= prev;
            commands.entity(entity).remove::<HitFlash>();
        } else {
            let progress = hit_flash.timer.fraction();
            let pulse = (std::f32::consts::PI * progress).sin() * 0.12;
            let new_factor = 1.0 + pulse;
            transform.scale *= new_factor / prev;
            hit_flash.last_factor = new_factor;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damage_passes_through_without_parry() {
        // Guard damage reduction was removed: non-parried hits deal
        // the full incoming damage.
        assert_eq!(calculate_damage(15, false), (15, 0));
        assert_eq!(calculate_damage(25, false), (25, 0));
    }

    #[test]
    fn perfect_parry_reflects_damage_without_hurting_the_player() {
        assert_eq!(calculate_damage(15, true), (0, 15));
    }

    #[test]
    fn hit_half_size_never_falls_below_minimum() {
        let character = Character::new(100, 100, 0, 0, 0, Vec3::splat(0.1), Team::Enemy);
        assert_eq!(hit_half_size(&character), Vec3::splat(MIN_HIT_HALF_SIZE));
    }

    #[test]
    fn just_dodge_only_triggers_for_player_dodging_enemy_attacks() {
        let mut player = Character::new(100, 100, 0, 0, 0, Vec3::ONE, Team::Player);
        player.combat_state = super::super::CombatState::Dodging;
        // ロール開始直後（dodge_timer が満タン）＝ジャスト回避窓内。
        player.dodge_timer = super::super::DODGE_ACTIVE_SECS;
        assert!(is_just_dodge(Team::Enemy, &player));
        assert!(!is_just_dodge(Team::Player, &player));

        player.combat_state = super::super::CombatState::Idle;
        assert!(!is_just_dodge(Team::Enemy, &player));
    }

    /// ジャスト回避は「ロール開始から JUST_DODGE_WINDOW_SECS 以内」の
    /// ヒットだけに限定される。ロール後半の回避はダメージを無効化する
    /// （is_evading）がジャスト扱いにはならない。
    #[test]
    fn just_dodge_window_expires_late_in_the_roll() {
        let mut player = Character::new(100, 100, 0, 0, 0, Vec3::ONE, Team::Player);
        player.combat_state = super::super::CombatState::Dodging;

        // 窓の境界：残り時間が閾値をわずかに超える＝ジャスト。
        player.dodge_timer =
            super::super::DODGE_ACTIVE_SECS - super::super::JUST_DODGE_WINDOW_SECS + 0.01;
        assert!(is_just_dodge(Team::Enemy, &player));
        assert!(is_evading(Team::Enemy, &player));

        // 窓を過ぎたロール後半：回避は効くがジャストではない。
        player.dodge_timer =
            super::super::DODGE_ACTIVE_SECS - super::super::JUST_DODGE_WINDOW_SECS - 0.01;
        assert!(!is_just_dodge(Team::Enemy, &player));
        assert!(is_evading(Team::Enemy, &player));

        // ロール終了間際・タイマー0：回避状態でなければ両方false。
        player.dodge_timer = 0.0;
        assert!(!is_just_dodge(Team::Enemy, &player));
        // combat_state が Dodging のままでも dodge_timer = 0 なら
        // SILVER_PALACE_COMBAT_REWORK 下では i-frame が切れているため
        // 回避判定は false になる（タイマーはHUD/ジャスト判定専用）。
        assert!(!is_evading(Team::Enemy, &player));
    }

    // ------------------------------------------------------------------
    // apply_zone_damage の検証用プローブシステム。
    // パラメータをリソース経由で受け取り、本物の関数をそのまま呼ぶ。
    // ------------------------------------------------------------------

    #[derive(Resource)]
    struct ZoneProbe {
        center: Vec3,
        radius: f32,
        damage: i32,
        facing: Option<ZoneFacing>,
        only_target: Option<Entity>,
    }

    fn apply_probe_zone(
        probe: Res<ZoneProbe>,
        mut hits: Query<&mut AttackHits>,
        mut characters: Query<(Entity, &mut Character, &GlobalTransform)>,
    ) {
        let mut hits = hits.single_mut().unwrap();
        apply_zone_damage(
            &mut hits,
            probe.center,
            probe.radius,
            probe.damage,
            Team::Player,
            probe.facing,
            probe.only_target,
            None,
            &mut characters,
        );
    }

    fn spawn_enemy(app: &mut App, pos: Vec3) -> Entity {
        app.world_mut()
            .spawn((
                Character::new(100, 100, 0, 0, 0, Vec3::ONE, Team::Enemy),
                GlobalTransform::from_translation(pos),
            ))
            .id()
    }

    fn probe_app() -> App {
        let mut app = App::new();
        app.add_systems(Update, apply_probe_zone);
        app.world_mut().spawn(AttackHits {
            targets: Vec::new(),
        });
        app
    }

    fn damage_of(app: &App, entity: Entity) -> i32 {
        app.world()
            .get::<Character>(entity)
            .unwrap()
            .damage_detection_total
    }

    /// ホーミング武器の only_target：射程内に複数敵がいても
    /// 狙った1体にしかダメージが入らないこと。
    #[test]
    fn zone_damage_only_hits_the_locked_target() {
        let mut app = probe_app();
        let target = spawn_enemy(&mut app, Vec3::ZERO);
        let bystander = spawn_enemy(&mut app, Vec3::ZERO);
        app.insert_resource(ZoneProbe {
            center: Vec3::ZERO,
            radius: 3.0,
            damage: 10,
            facing: None,
            only_target: Some(target),
        });

        app.update();

        assert_eq!(damage_of(&app, target), 10);
        assert_eq!(damage_of(&app, bystander), 0);
    }

    #[test]
    fn zone_damage_records_the_contact_point_for_damage_numbers() {
        let mut app = probe_app();
        let target = spawn_enemy(&mut app, Vec3::ZERO);
        app.insert_resource(ZoneProbe {
            center: Vec3::new(1.0, 0.0, 0.0),
            radius: 0.6,
            damage: 10,
            facing: None,
            only_target: Some(target),
        });

        app.update();

        assert_eq!(
            app.world()
                .get::<Character>(target)
                .unwrap()
                .damage_detection_position,
            Some(Vec3::new(0.5, 0.0, 0.0)),
        );
    }

    /// ZoneFacing：攻撃者の正面コーン内だけがダメージを受け、
    /// 背後・横の敵は範囲内でも無傷であること。
    #[test]
    fn zone_damage_respects_the_attacker_facing_cone() {
        let mut app = probe_app();
        // ゾーン中心はプレイヤー正面（-Z）2m先。
        let center = Vec3::new(0.0, 0.0, -2.0);
        // 正面の敵（コーン内）。
        let front = spawn_enemy(&mut app, Vec3::new(0.0, 0.0, -2.0));
        // 真横の敵（半径内だがコーン外。正面- Zから約70°）。
        let side = spawn_enemy(&mut app, Vec3::new(3.0, 0.0, -1.0));
        // 背後の敵（半径内だが正面と逆）。
        let behind = spawn_enemy(&mut app, Vec3::new(0.0, 0.0, 0.5));
        app.insert_resource(ZoneProbe {
            center,
            radius: 3.0,
            damage: 10,
            facing: Some(ZoneFacing {
                origin: Vec3::ZERO,
                forward: Vec3::NEG_Z,
                max_angle: 1.1,
            }),
            only_target: None,
        });

        app.update();

        assert_eq!(damage_of(&app, front), 10);
        assert_eq!(damage_of(&app, side), 0);
        assert_eq!(damage_of(&app, behind), 0);
    }
}
