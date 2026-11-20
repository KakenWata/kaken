use crate::gameplay::character::Character;
use crate::gameplay::character::damage::{AttackHits, Team, apply_zone_damage};
use crate::gameplay::combat::CombatState;
use crate::gameplay::player::attack;
use crate::gameplay::sound::{play_combat_ice, play_combat_wind_cut, play_sword_summon};
use crate::gameplay::*;
use crate::menu::settings::GameSettings;
use avian3d::prelude::Position;

// ============================================================================
// Skill Constants
// ============================================================================

pub const ICE_CONE_DAMAGE: i32 = 25;
pub const ICE_CONE_DURATION: f32 = 1.5;
pub const ICE_CONE_RANGE: f32 = 4.0;

#[derive(States, Clone, Eq, PartialEq, Debug, Hash, Default)]
pub enum PlayerSkillBind {
    Binding,
    #[default]
    NotBinding,
}

/// Starts available player skills and advances their action states.
pub fn act_player_skill(
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<GameSettings>,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut next_state: ResMut<NextState<PlayerSkillBind>>,
    mut query: Query<(Entity, &Position, &Transform, &mut Character), With<Player>>,
    dragon_query: Query<Entity, With<crate::gameplay::Dragon>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
) {
    // Skills (and their bind state machine) freeze with the game world ([B3]).
    if pause_menu.open {
        return;
    }

    let bindings = &settings.key_bindings;

    for (player_entity, position, transform, mut character_data) in &mut query {
        let skill_transform = skill_origin_transform(position, transform);
        // ============================================================
        // Skill A - Homing Ice Swords
        // ============================================================
        if keys.just_pressed(bindings.skill_primary)
            && character_data.magic_a_cooldown <= 0.0
            && character_data.combat_state == CombatState::Idle
        {
            character_data.magic_a_cooldown = character_data.magic_a_max_cooldown;
            character_data.combat_state = CombatState::CastingSkillA;

            // Play sword summon sound
            play_sword_summon(&sound_assets, &sound_settings, &audio);

            // Find Dragon target.
            // If there is no Dragon, use the player as a fallback.
            let target_entity = dragon_query.single().unwrap_or(player_entity);

            // Spawn 3 homing ice swords.
            //
            // Each sword gets a different index so that
            // they can spawn at slightly different positions.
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
        // Skill B - Ice Range Attack
        // ============================================================
        if keys.just_pressed(bindings.skill_secondary)
            && character_data.magic_b_cooldown <= 0.0
            && character_data.combat_state == CombatState::Idle
        {
            character_data.magic_b_cooldown = character_data.magic_b_max_cooldown;
            character_data.combat_state = CombatState::CastingSkillB;

            // Play ice sound
            play_combat_ice(&sound_assets, &sound_settings, &audio);
            play_combat_wind_cut(&sound_assets, &sound_settings, &audio);

            // Spawn ice cone attack in front of player
            spawn_ice_cone_attack(
                &mut commands,
                &mut meshes,
                &mut materials,
                &skill_transform,
                player_entity,
            );

            character_data.skill_condition.skill_index = Some(2);
            character_data.skill_condition.time = 0.0;

            next_state.set(PlayerSkillBind::Binding);

            continue;
        }

        // ============================================================
        // Handle skill states
        // ============================================================
        match character_data.skill_condition.skill_index {
            Some(1) => {
                // Skill A - Homing Ice Swords
                let delta_time = time.delta_secs_f64();

                character_data.skill_condition.time += delta_time;

                if character_data.skill_condition.time > 1.5 {
                    character_data.skill_condition.skill_index = None;
                    character_data.combat_state = CombatState::Idle;

                    next_state.set(PlayerSkillBind::NotBinding);
                }
            }

            Some(2) => {
                // Skill B - Ice Range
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

/// Resets the skill bind state machine when a run starts. A skill interrupted
/// by game clear leaves the state at `Binding`, which gates `player_move` and
/// would leave the player unable to move on the next run.
pub fn reset_player_skill_bind(mut next_state: ResMut<NextState<PlayerSkillBind>>) {
    next_state.set(PlayerSkillBind::NotBinding);
}

fn skill_origin_transform(position: &Position, transform: &Transform) -> Transform {
    let mut skill_transform = *transform;
    skill_transform.translation = position.0;
    skill_transform
}

/// Advances combat cooldowns and returns expired attack combos to Idle.
pub fn decrease_cooltimes(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut query: Query<&mut Character, With<Player>>,
) {
    // Cooldowns are game world time: they stop while paused ([B3]).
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
    // Expiring the combo window resets both its step and attack state.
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
// Skill B: Ice Cone Attack
// ============================================================================

#[derive(Component)]
pub struct IceConeAttack {
    pub duration: f32,
    pub damage: i32,

    /// Enemies already hit by this attack (one hit per target).
    pub hit: AttackHits,
}

/// Creates the visible area attack and its timed damage zone.
pub fn spawn_ice_cone_attack(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    player_transform: &Transform,
    _owner: Entity,
) {
    // Get player's forward direction
    let forward = player_transform.forward();
    let position = player_transform.translation + forward * 2.0;

    // Spawn ice cone as a sphere collider (simplified cone representation)
    // Range: 8.0 units, damage: 25
    commands.spawn((
        IceConeAttack {
            duration: ICE_CONE_DURATION,
            damage: ICE_CONE_DAMAGE,
            hit: AttackHits {
                targets: Vec::new(),
            },
        },
        // Damage is applied by the zone check in update_ice_cone_attacks,
        // not through physics collision. See damage.rs apply_zone_damage.
        Transform::from_translation(position),
        GlobalTransform::default(),
        Collider::sphere(ICE_CONE_RANGE), // 8.0 diameter range
        RigidBody::Static,
        GameplayEntity,
        Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(16, 8))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgba(0.25, 0.8, 1.0, 0.28),
            emissive: LinearRgba::rgb(0.05, 0.2, 0.35),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        })),
    ));
}

/// Applies each ice cone hit once per target and removes expired attacks.
pub fn update_ice_cone_attacks(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut commands: Commands,
    mut query: Query<(Entity, &GlobalTransform, &mut IceConeAttack)>,
    mut characters: Query<(Entity, &mut Character, &GlobalTransform)>,
) {
    // The ice cone lifetime is game world time ([B3]).
    if pause_menu.open {
        return;
    }

    let dt = time.delta_secs();

    for (entity, transform, mut ice_cone) in query.iter_mut() {
        // Attack zone check: damage enemies inside the ice cone.
        // One hit per target per attack (see damage.rs apply_zone_damage).
        let damage = ice_cone.damage;
        apply_zone_damage(
            &mut ice_cone.hit,
            transform.translation(),
            ICE_CONE_RANGE,
            damage,
            Team::Player,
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
