use crate::gameplay::character::Character;
use crate::gameplay::character::damage::{AttackHits, Team, apply_zone_damage};
use crate::gameplay::combat::CombatState;
use crate::gameplay::player::attack;
use crate::gameplay::sound::{play_combat_ice, play_combat_wind_cut, play_sword_summon};
use crate::gameplay::*;
use crate::menu::settings::GameSettings;

// ============================================================================
// Skill Constants
// ============================================================================

pub const ICE_CONE_DAMAGE: i32 = 25;
pub const ICE_CONE_DURATION: f32 = 1.5;
pub const ICE_CONE_RANGE: f32 = 4.0;
pub const SKILL_A_MP_COST: i32 = 20;
pub const SKILL_B_MP_COST: i32 = 30;
pub const MP_REGEN_PER_SECOND: f32 = 10.0;

#[derive(States, Clone, Eq, PartialEq, Debug, Hash, Default)]
pub enum PlayerSkillBind {
    Binding,
    #[default]
    NotBinding,
}

pub fn act_player_skill(
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<GameSettings>,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut next_state: ResMut<NextState<PlayerSkillBind>>,
    mut query: Query<(Entity, &mut Transform, &mut Character), With<Player>>,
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

    for (player_entity, transform, mut character_data) in &mut query {
        // ============================================================
        // Skill A - Homing Ice Swords
        // ============================================================
        if keys.just_pressed(bindings.skill_primary)
            && character_data.magic_a_cooldown <= 0.0
            && character_data.mp >= SKILL_A_MP_COST
            && character_data.combat_state == CombatState::Idle
        {
            character_data.mp -= SKILL_A_MP_COST;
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
                    &transform,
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
            && character_data.mp >= SKILL_B_MP_COST
            && character_data.combat_state == CombatState::Idle
        {
            character_data.mp -= SKILL_B_MP_COST;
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
                &transform,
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
        // Skill cooldowns (legacy, keeping for compatibility)
        for cooldown in &mut character_data.skill_cooltimes_sec {
            *cooldown = (*cooldown - delta_time).max(0.0);
        }

        if character_data.mp < character_data.max_mp {
            character_data.mp = (character_data.mp as f32 + MP_REGEN_PER_SECOND * delta_time)
                .min(character_data.max_mp as f32)
                .round() as i32;
        }

        // Individual combat cooldowns
        character_data.attack_cooldown = (character_data.attack_cooldown - delta_time).max(0.0);
        character_data.combo_timer = (character_data.combo_timer - delta_time).max(0.0);
        if character_data.combo_timer <= 0.0 {
            character_data.combo_step = 0;
        }
        character_data.magic_a_cooldown = (character_data.magic_a_cooldown - delta_time).max(0.0);
        character_data.magic_b_cooldown = (character_data.magic_b_cooldown - delta_time).max(0.0);
        character_data.guard_cooldown = (character_data.guard_cooldown - delta_time).max(0.0);
        character_data.sprint_cooldown = (character_data.sprint_cooldown - delta_time).max(0.0);
        character_data.dodge_cooldown = (character_data.dodge_cooldown - delta_time).max(0.0);
    }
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
