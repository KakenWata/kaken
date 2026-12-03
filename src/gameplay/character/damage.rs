use super::*;
use crate::gameplay::sound::{play_combat_guard, play_combat_parry, play_combat_sword_hit};
use avian3d::collision::*;

#[derive(Component)]
pub struct DamageArea {
    pub damage: i32,
    pub team: Team,
}

#[derive(Component)]
pub struct DamageDetectionArea {
    pub team: Team,
}

#[derive(Component)]
pub struct AttackHits {
    pub targets: Vec<Entity>,
}

pub const INVINCIBILITY_DURATION: std::time::Duration = std::time::Duration::from_millis(500);

pub const MIN_HIT_HALF_SIZE: f32 = 0.2;

// 1ヒット分のHPダメージと反射ダメージを返す。
fn calculate_damage(
    incoming_damage: i32,
    damage_reduction: f32,
    perfect_parry: bool,
) -> (i32, i32) {
    if perfect_parry {
        (
            0,
            (incoming_damage as f32 * super::PARRY_DAMAGE_MULTIPLIER).round() as i32,
        )
    } else {
        (
            ((incoming_damage as f32) * (1.0 - damage_reduction)).floor() as i32,
            0,
        )
    }
}

/// キャラクターのヒットボックス全体サイズを半幅に変換したもの。
pub fn hit_half_size(character: &Character) -> Vec3 {
    let half = character.damage_detection_scale * 0.5;

    Vec3::new(
        half.x.max(MIN_HIT_HALF_SIZE),
        half.y.max(MIN_HIT_HALF_SIZE),
        half.z.max(MIN_HIT_HALF_SIZE),
    )
}

fn is_just_dodge(team: Team, character: &Character) -> bool {
    team == Team::Enemy
        && character.team == Team::Player
        && character.combat_state == super::CombatState::Dodging
}

/// 主たる攻撃判定ゾーンのダメージ経路。
pub fn apply_zone_damage(
    hits: &mut AttackHits,
    center: Vec3,
    radius: f32,
    damage: i32,
    team: Team,
    characters: &mut Query<(Entity, &mut Character, &GlobalTransform)>,
) {
    let radius_sq = radius * radius;

    for (entity, mut character, transform) in characters.iter_mut() {
        if character.team == team {
            continue;
        }

        if hits.targets.contains(&entity) {
            continue;
        }

        let to_center = center - transform.translation();
        let half = hit_half_size(&character);
        let closest = to_center.clamp(-half, half);
        let distance_sq = (to_center - closest).length_squared();

        if distance_sq <= radius_sq {
            if is_just_dodge(team, &character) {
                hits.targets.push(entity);
                info!(
                    "[JUST回避] target={:?}, attack_center={:?}, target_pos={:?}",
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

            info!(
                "[ZONE HIT] target={:?}, accumulated_damage={}",
                entity, character.damage_detection_total,
            );
        }
    }
}

// ============================================================================
// ヒットフィードバック用コンポーネント
// ============================================================================

#[derive(Component)]
pub struct DamageNumber {
    pub damage: i32,
    pub timer: Timer,
}

#[derive(Component)]
pub struct HitFlash {
    pub timer: Timer,
    pub flash_color: Color,
    pub base_scale: Vec3,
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
    mut characters: Query<&mut Character>,
    damage_areas: Query<&DamageArea>,
) {
    let entity1 = event.collider1;
    let entity2 = event.collider2;

    if let Ok(mut character) = characters.get_mut(entity1) {
        if let Ok(damage_area) = damage_areas.get(entity2) {
            if character.team != damage_area.team {
                info!(
                    "[COLLISION DAMAGE] target={:?}, team={:?}, \
                     damage={}, accumulated_before={}",
                    entity1, character.team, damage_area.damage, character.damage_detection_total,
                );

                character.damage_detection_total += damage_area.damage;
            }
        }
    }

    if let Ok(mut character) = characters.get_mut(entity2) {
        if let Ok(damage_area) = damage_areas.get(entity1) {
            if character.team != damage_area.team {
                info!(
                    "[COLLISION DAMAGE] target={:?}, team={:?}, \
                     damage={}, accumulated_before={}",
                    entity2, character.team, damage_area.damage, character.damage_detection_total,
                );

                character.damage_detection_total += damage_area.damage;
            }
        }
    }
}

/// 累積ダメージを適用し、無敵処理と死亡遷移を行う。
pub fn damage_detection(
    mut characters: Query<(Entity, &mut Character, &mut Transform)>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    mut commands: Commands,
    mut screen_shake: ResMut<crate::gameplay::camera::ScreenShake>,
    ui_font: Res<crate::UiFont>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
    fx_assets: Res<crate::gameplay::fx::particles::FxAssets>,
    mut next_state: ResMut<NextState<crate::AppState>>,
) {
    if pause_menu.open {
        return;
    }

    let mut reflected_damage = 0;

    for (entity, mut character, transform) in characters.iter_mut() {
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

        if invincibility_remaining > 0.0 {
            info!(
                "[DAMAGE SKIPPED: INVINCIBLE] entity={:?}, \
                 team={:?}, pending_damage={}, remaining={:.3}s",
                entity, character.team, incoming_damage, invincibility_remaining,
            );

            continue;
        }

        let damage_reduction = if character.team == Team::Player {
            calculate_guard_damage_reduction(character.guard_level)
        } else {
            0.0
        };

        play_combat_sword_hit(&sound_assets, &sound_settings, &audio);

        let is_perfect_parry =
            character.team == Team::Player && character.guard_level == super::GuardLevel::Level3;

        if character.team == Team::Player && character.guard_level != super::GuardLevel::None {
            if is_perfect_parry {
                play_combat_parry(&sound_assets, &sound_settings, &audio);
            } else {
                play_combat_guard(&sound_assets, &sound_settings, &audio);
            }
        }

        let (applied_damage, parried_damage) =
            calculate_damage(incoming_damage, damage_reduction, is_perfect_parry);
        if parried_damage > 0 {
            reflected_damage = parried_damage;
        }

        character.hp -= applied_damage;

        if character.hp < 0 {
            character.hp = 0;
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
            spawn_damage_number(
                &mut commands,
                &ui_font,
                transform.translation,
                applied_damage,
            );
        }

        spawn_hit_flash(&mut commands, entity, transform.scale);

        // ヒット位置にチーム別のパーティクルを出す。
        crate::gameplay::fx::particles::spawn_effect(
            &mut commands,
            &fx_assets,
            match character.team {
                Team::Player => crate::gameplay::fx::particles::FxKind::HitPlayer,
                Team::Enemy => crate::gameplay::fx::particles::FxKind::HitIce,
            },
            transform.translation + Vec3::Y * 1.0,
        );

        crate::gameplay::camera::trigger_screen_shake(&mut screen_shake, 0.035);

        // このヒットを消費し、無敵期間後に再適用されないようにする。
        character.damage_detection_total = 0;

        if character.hp <= 0 && character.team == Team::Enemy {
            info!(
                "[DEATH] Enemy entity={:?} reached HP 0; despawning and \
                 requesting GameClear",
                entity,
            );

            commands.entity(entity).despawn();
            next_state.set(crate::AppState::GameClear);
        }

        if character.hp <= 0 && character.team == Team::Player {
            info!(
                "[DEATH] Player entity={:?} reached HP 0; \
                 requesting GameOver",
                entity,
            );

            next_state.set(crate::AppState::GameOver);
        }
    }

    if reflected_damage > 0 {
        for (entity, mut character, _) in characters.iter_mut() {
            if character.team == Team::Enemy {
                info!(
                    "[PARRY REFLECT] target={:?}, reflected_damage={}, \
                     accumulated_before={}",
                    entity, reflected_damage, character.damage_detection_total,
                );

                character.damage_detection_total += reflected_damage;
                break;
            }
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

fn spawn_damage_number(
    commands: &mut Commands,
    ui_font: &crate::UiFont,
    target_position: Vec3,
    damage: i32,
) {
    let screen_position = Vec3::new(target_position.x * 40.0, target_position.y * 40.0, 100.0);

    commands.spawn((
        DamageNumber {
            damage,
            timer: Timer::from_seconds(1.0, TimerMode::Once),
        },
        Text2d::new(damage.to_string()),
        TextFont {
            font: FontSource::Handle(ui_font.0.clone()),
            font_size: FontSize::Px(24.0),
            ..default()
        },
        TextColor(Color::srgb(1.0, 0.85, 0.2)),
        Transform::from_translation(screen_position),
    ));
}

fn spawn_hit_flash(commands: &mut Commands, target_entity: Entity, base_scale: Vec3) {
    commands.entity(target_entity).insert(HitFlash {
        timer: Timer::from_seconds(0.2, TimerMode::Once),
        flash_color: Color::srgba(1.0, 0.0, 0.0, 0.5),
        base_scale,
    });
}

/// ダメージ数値を上に移動させ、1秒後に削除する。
pub fn update_damage_numbers(
    time: Res<Time>,
    mut commands: Commands,
    mut query: Query<(Entity, &mut DamageNumber, &mut Transform)>,
) {
    for (entity, mut damage_number, mut transform) in query.iter_mut() {
        damage_number.timer.tick(time.delta());

        transform.translation.y += time.delta_secs() * 2.0;

        if damage_number.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

/// ヒット時のスケールパルスをアニメーションさせ、終了時に元に戻す。
pub fn update_hit_flashes(
    time: Res<Time>,
    mut commands: Commands,
    mut query: Query<(Entity, &mut HitFlash, &mut Transform)>,
) {
    for (entity, mut hit_flash, mut transform) in query.iter_mut() {
        hit_flash.timer.tick(time.delta());

        if hit_flash.timer.is_finished() {
            transform.scale = hit_flash.base_scale;
            commands.entity(entity).remove::<HitFlash>();
        } else {
            let progress = hit_flash.timer.fraction();
            let pulse = (std::f32::consts::PI * progress).sin() * 0.12;

            transform.scale = hit_flash.base_scale * (1.0 + pulse);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damage_is_reduced_and_floored() {
        assert_eq!(calculate_damage(15, 0.2, false), (12, 0));
        assert_eq!(calculate_damage(25, 0.5, false), (12, 0));
        assert_eq!(calculate_damage(10, 1.0, false), (0, 0));
    }

    #[test]
    fn perfect_parry_reflects_damage_without_hurting_the_player() {
        assert_eq!(calculate_damage(15, 0.0, true), (0, 15));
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
        assert!(is_just_dodge(Team::Enemy, &player));
        assert!(!is_just_dodge(Team::Player, &player));

        player.combat_state = super::super::CombatState::Idle;
        assert!(!is_just_dodge(Team::Enemy, &player));
    }
}
