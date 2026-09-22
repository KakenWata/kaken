use avian3d::prelude::*;
use bevy::prelude::*;

use crate::AppState;
use crate::gameplay::map::manage_map_proximity_colliders;
mod camera;
pub mod character;
pub use character::Character;
mod combat;
pub use combat::*;
mod combat_selftest;
mod constants;
pub use constants::*;
mod components;
pub use components::*;
mod dragon;
mod map;
pub use map::{MapChunkCulling, MapColliderRoot, MapColliderScene, MapSceneRoot};
mod mesh;
pub use mesh::mesh_to_trimesh;
mod pause;
pub mod player;
mod scene;
pub mod sound;
pub use sound::SoundPlugin;

use camera::GameCameraPlugin;

pub struct GameplayPlugin;
#[derive(Resource, Clone)]
pub struct PlayerAnimations {
    pub graph: AnimationGraphHandle,
    pub node: AnimationNodeIndex,
}

impl Plugin for GameplayPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            .add_plugins(GameCameraPlugin)
            .add_plugins(SoundPlugin)
            .init_resource::<PauseMenuState>()
            .init_state::<player::skill::PlayerSkillBind>()
            .add_systems(OnEnter(AppState::Loading), scene::setup_game)
            .add_systems(OnEnter(AppState::InGame), pause::setup_pause_menu)
            .add_systems(
                Update,
                (
                    pause::toggle_pause_menu,
                    pause::pause_menu_buttons,
                    dragon::start_dragon_animation,
                    dragon::update_dragon_behavior.run_if(in_state(AppState::InGame)),
                    // Dragon attack entity hook: the attack is spawned immediately
                    // after the state transition so the damage path and visuals stay aligned.
                    dragon::attack::spawn_dragon_attacks
                        .run_if(in_state(AppState::InGame))
                        .after(dragon::update_dragon_behavior),
                    dragon::attack::update_dragon_lunge
                        .run_if(in_state(AppState::InGame))
                        .after(dragon::attack::spawn_dragon_attacks),
                    dragon::attack::update_dragon_attacks
                        .run_if(in_state(AppState::InGame))
                        .after(dragon::attack::update_dragon_lunge),
                    dragon::attack::update_telegraph_markers.run_if(in_state(AppState::InGame)),
                    dragon::update_placeholder_animator.run_if(in_state(AppState::InGame)),
                    player::player_look.run_if(in_state(AppState::InGame)),
                    player::player_move
                        .run_if(
                            |app_state: Option<Res<State<AppState>>>,
                             player_skill_bind: Option<
                                Res<State<player::skill::PlayerSkillBind>>,
                            >| {
                                app_state.map_or(false, |s| *s.get() == AppState::InGame)
                                    && player_skill_bind.map_or(false, |s| {
                                        *s.get() == player::skill::PlayerSkillBind::NotBinding
                                    })
                            },
                        )
                        .after(player::player_look),
                    player::skill::act_player_skill.run_if(in_state(AppState::InGame)),
                    player::skill::update_ice_cone_attacks.run_if(in_state(AppState::InGame)),
                    player::player_walk_animation.run_if(in_state(AppState::InGame)),
                ),
            )
            .add_systems(
                Update,
                (
                    player::attack::update_homing_swords,
                    player::attack::update_sword_attacks,
                    player::attack::handle_normal_attack,
                    player::attack::handle_guard,
                )
                    .run_if(in_state(AppState::InGame)),
            )
            // Dev only ([C8]): automated combat verification harness. Inactive
            // unless KAKEN_COMBAT_SELFTEST is set (see combat_selftest.rs). It
            // injects real attack input, so it has to run before the attack
            // input handler.
            .add_systems(
                Update,
                combat_selftest::drive_combat_selftest
                    .run_if(resource_exists::<combat_selftest::CombatSelfTest>)
                    .before(player::attack::handle_normal_attack),
            )
            .add_systems(
                Update,
                character::damage::damage_detection.run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                character::damage::tick_invincibility_timers.run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                character::damage::update_damage_numbers.run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                character::damage::update_hit_flashes.run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                FixedUpdate,
                manage_map_proximity_colliders
                    .run_if(in_state(AppState::InGame))
                    .before(PhysicsSystems::StepSimulation),
            )
            .add_systems(Update, player::skill::decrease_cooltimes)
            .add_systems(OnExit(AppState::InGame), pause::cleanup_gameplay)
            .add_observer(character::damage::damage_detection_collision_start);

        // Opt-in combat verification harness ([C8]). It only starts when the
        // env var is set to an explicit truthy value like "1" or "player".
        // A stale/empty value must not turn the harness on during normal runs.
        if combat_selftest::selftest_enabled() {
            let selftest = combat_selftest::CombatSelfTest::from_env();
            info!(
                "combat_selftest: enabled - mode {:?}: the player is held in front of the boss",
                selftest.mode()
            );
            app.insert_resource(selftest);
            // The harness runs with the game window in the background, where
            // Bevy's default settings throttle the update rate (the measured
            // combat rate becomes meaningless). Force continuous updates for
            // the test run only.
            app.insert_resource(bevy::winit::WinitSettings {
                focused_mode: bevy::winit::UpdateMode::Continuous,
                unfocused_mode: bevy::winit::UpdateMode::Continuous,
            });
        }
    }
}

#[derive(Resource, Clone)]
struct DragonAnimations {
    graph: AnimationGraphHandle,
    node: AnimationNodeIndex,
}
