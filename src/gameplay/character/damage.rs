//! Damage / hit detection.
//!
//! # Hit detection rules ([B5] in memo2.txt)
//!
//! 1. **Attack zone (primary).** Every attack runs
//!    [`apply_zone_damage`]: a sphere of `radius` around the attack's centre is
//!    tested against the *hit volume* of every character of the opposing team.
//!    The attack anchors its centre on its owner
//!    (`player/attack.rs`: the player's front for melee, the flying sword for
//!    homing swords, the spawn point for skill B).
//! 2. **Hit volume (data).** The box is centred on the character's
//!    `GlobalTransform` and its full size comes from
//!    `Character.damage_detection_scale`. It is data, not a hardcoded radius, so
//!    a boss can be hit while it hovers above the attacker and a small character
//!    stays small. `scene.rs` owns those numbers.
//! 3. **One hit per attack per target.** The attack entity tracks its victims in
//!    `AttackHits`, so a long lived zone cannot tick damage every frame.
//! 4. **Damage is applied in one place.** Zones only accumulate
//!    `Character.damage_detection_total`; [`damage_detection`] applies it with
//!    guard reduction, arms the invincibility window, plays the hit sound and
//!    handles the HP 0 transitions (GameClear / GameOver).
//! 5. **Invincibility belongs to the victim.** `Character.invincibility_timer`
//!    (armed by [`damage_detection`], ticked by [`tick_invincibility_timers`]) is
//!    the only invincibility source.
//! 6. **Physics collision is only a fallback.** [`DamageArea`] +
//!    [`damage_detection_collision_start`] stay as an extra route for colliders
//!    that really touch (e.g. a charging boss), but nothing has to rely on
//!    `On<CollisionStart>`: it never fires for a static target that an attack
//!    collider does not physically overlap ([B1] root cause).
//!
//! `SpatialQuery` shape casts are deliberately *not* used for the zone: the
//! physics colliders do not cover the attack volume (the boss collider is a
//! 4x4x4 box at y = 10 while the fight happens on the arena floor), so a physics
//! query would miss exactly like `CollisionStart` did.

use super::*;
use crate::gameplay::sound::{play_combat_parry, play_combat_sword_hit};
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

/// Tracks which enemies a single attack entity has already damaged.
///
/// Each attack entity carrying this component damages each enemy exactly once.
/// Damage is accumulated into `Character.damage_detection_total` and applied by
/// the `damage_detection` system, so guard reduction / invincibility / death
/// handling stay in a single place.
#[derive(Component)]
pub struct AttackHits {
    pub targets: Vec<Entity>,
}

/// Invincibility window granted after a character takes a hit.
///
/// Armed by `damage_detection`, counted down by `tick_invincibility_timers`.
pub const INVINCIBILITY_DURATION: std::time::Duration = std::time::Duration::from_millis(500);

/// Smallest half extent of a hit volume, in world units.
///
/// Used when `Character.damage_detection_scale` is degenerate (all zeroes) so
/// that such a character is still hittable at its centre.
pub const MIN_HIT_HALF_SIZE: f32 = 0.2;

/// Half extents (x, y, z) of a character's hit volume.
///
/// `Character.damage_detection_scale` stores the **full size** (width, height,
/// depth) of the volume that attacks are tested against, so the box used for
/// hit detection is half of that. The box is centred on the character's
/// `GlobalTransform` translation.
pub fn hit_half_size(character: &Character) -> Vec3 {
    let half = character.damage_detection_scale * 0.5;
    Vec3::new(
        half.x.max(MIN_HIT_HALF_SIZE),
        half.y.max(MIN_HIT_HALF_SIZE),
        half.z.max(MIN_HIT_HALF_SIZE),
    )
}

/// Damage all characters of the opposing `team` whose hit volume is touched by
/// the attack zone (a sphere of `radius` centred on `center`).
///
/// This is the primary melee/zone hit-detection path. See [B1] / [B5] in
/// memo2.txt for why it exists:
///
/// * The boss is a `RigidBody::Static` collider that never moves on its own,
///   so a physics `CollisionStart` between a swing and the boss practically
///   never fires (the physics broadphase only reports *new* contacts).
/// * The boss also hovers ~10 units above the arena floor while the player
///   attacks from the ground, so a check against the boss entity's origin
///   alone can never connect.
///
/// Both problems are solved by testing the attack sphere against the target's
/// hit volume (`Character.damage_detection_scale`), which is a data driven box
/// that can be as tall/large as the character needs (see `scene.rs` for the
/// dragon and player values). The physics path
/// (`damage_detection_collision_start` + `DamageArea`) is kept as an
/// additional route for colliders that really do touch, e.g. a charging boss.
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
            continue; // No friendly fire
        }

        // Each attack damages each enemy only once.
        if hits.targets.contains(&entity) {
            continue;
        }

        // Sphere (attack zone) vs axis aligned box (hit volume):
        // clamp the attack centre into the box; if the clamped point is within
        // `radius` of the centre, the sphere touches the box.
        let to_center = center - transform.translation();
        let half = hit_half_size(&character);
        let closest = to_center.clamp(-half, half);

        if (to_center - closest).length_squared() <= radius_sq {
            hits.targets.push(entity);
            character.damage_detection_total += damage;
        }
    }
}

// ============================================================================
// Hit Feedback Components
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

pub fn damage_detection_collision_start(
    event: On<collision_events::CollisionStart>,
    mut characters: Query<&mut Character>,
    damage_areas: Query<&DamageArea>,
) {
    let entity1 = event.collider1;
    let entity2 = event.collider2;

    if let Ok(mut character) = characters.get_mut(entity1) {
        if let Ok(damage_area) = damage_areas.get(entity2) {
            // Only apply damage if teams are different
            if character.team != damage_area.team {
                character.damage_detection_total += damage_area.damage;
            }
        }
    }
    if let Ok(mut character) = characters.get_mut(entity2) {
        if let Ok(damage_area) = damage_areas.get(entity1) {
            // Only apply damage if teams are different
            if character.team != damage_area.team {
                character.damage_detection_total += damage_area.damage;
            }
        }
    }
}

pub fn damage_detection(
    mut characters: Query<(Entity, &mut Character, &mut Transform)>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    mut commands: Commands,
    mut screen_shake: ResMut<crate::gameplay::camera::ScreenShake>,
    ui_font: Res<crate::UiFont>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
    mut next_state: ResMut<NextState<crate::AppState>>,
) {
    // No damage is applied while the pause menu is open: the world is frozen
    // ([B3]).
    if pause_menu.open {
        return;
    }

    let mut reflected_damage = 0;

    for (entity, mut character, transform) in characters.iter_mut() {
        if character.invincibility_timer.remaining_secs() > 0.0
            || character.damage_detection_total == 0
        {
            continue;
        }

        // Calculate damage with guard reduction (only for Player)
        let damage_reduction = if character.team == Team::Player {
            calculate_guard_damage_reduction(character.guard_level)
        } else {
            0.0 // Enemy doesn't have guard
        };

        // Play damage sound
        play_combat_sword_hit(&sound_assets, &sound_settings, &audio);

        // Play parry sound if guard was active (only for Player)
        if character.team == Team::Player && character.guard_level != super::GuardLevel::None {
            play_combat_parry(&sound_assets, &sound_settings, &audio);
        }

        let incoming_damage = character.damage_detection_total;
        let is_perfect_parry =
            character.team == Team::Player && character.guard_level == super::GuardLevel::Level3;
        let applied_damage = if is_perfect_parry {
            reflected_damage =
                (incoming_damage as f32 * super::PARRY_DAMAGE_MULTIPLIER).round() as i32;
            0
        } else {
            ((incoming_damage as f32) * (1.0 - damage_reduction)).floor() as i32
        };
        character.hp -= applied_damage;

        // Clamp HP to 0 and arm the invincibility window.
        if character.hp < 0 {
            character.hp = 0;
        }

        // NOTE: the previous code called `Timer::set(Box::new(Duration))`. That
        // call resolves to `Reflect::set` (the argument type matches
        // `Box<dyn Reflect>`), which fails at runtime because a `Duration` is
        // not a `Timer` - the returned `Err` was discarded, so the hit was
        // never protected and the field was never really written. The real
        // timer API is used here instead, and `tick_invincibility_timers`
        // counts the window down again.
        character
            .invincibility_timer
            .set_duration(INVINCIBILITY_DURATION);
        character.invincibility_timer.reset();

        // Spawn damage number
        if applied_damage > 0 {
            spawn_damage_number(
                &mut commands,
                &ui_font,
                transform.translation,
                applied_damage,
            );
        }

        // Spawn hit flash effect
        spawn_hit_flash(&mut commands, entity, transform.scale);
        crate::gameplay::camera::trigger_screen_shake(&mut screen_shake, 0.035);

        // Apply reset: damage_detection_total was consumed above.
        // Without this reset the same hit would be applied again after
        // the 0.5s invincibility window expires (repeat-damage bug).
        character.damage_detection_total = 0;

        // Despawn enemy if HP reaches 0
        if character.hp <= 0 && character.team == Team::Enemy {
            commands.entity(entity).despawn();

            // Check if this is the dragon (enemy) and transition to GameClear
            // Since the dragon is the only enemy, despawning it means game clear
            next_state.set(crate::AppState::GameClear);
        }

        // Check if player died and transition to GameOver
        if character.hp <= 0 && character.team == Team::Player {
            next_state.set(crate::AppState::GameOver);
        }
    }

    if reflected_damage > 0 {
        for (_, mut character, _) in characters.iter_mut() {
            if character.team == Team::Enemy {
                character.damage_detection_total += reflected_damage;
                break;
            }
        }
    }
}

// ============================================================================
// Hit Feedback Systems
// ============================================================================

/// Count down each character's invincibility window.
///
/// `damage_detection` arms `Character.invincibility_timer` for
/// `INVINCIBILITY_DURATION` after every hit. Nothing used to advance that
/// timer, so the window would never expire once it started (permanent
/// invincibility = "HP stops dropping"). This system is the single place that
/// owns the countdown, see [B1] / [B7] in memo2.txt.
pub fn tick_invincibility_timers(
    time: Res<Time>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    mut characters: Query<&mut Character>,
) {
    // Game world time is stopped while the pause menu is open ([B3]).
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

pub fn update_damage_numbers(
    time: Res<Time>,
    mut commands: Commands,
    mut query: Query<(Entity, &mut DamageNumber, &mut Transform)>,
) {
    for (entity, mut damage_number, mut transform) in query.iter_mut() {
        damage_number.timer.tick(time.delta());

        // Float upward
        transform.translation.y += time.delta_secs() * 2.0;

        if damage_number.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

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
