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
pub mod cursor;

pub mod elevator;
pub mod ik;
mod pause;
pub mod player;
mod scene;
pub mod sound;
use crate::menu::settings::{
    cooldown_debug_toggle_button, fov_stepper_buttons, fps_toggle_button, fullscreen_toggle_button,
    keybind_buttons, keybind_capture, mouse_sensitivity_stepper_buttons,
    player_position_toggle_button, settings_reset_button, settings_save_button,
    settings_tab_buttons, sync_settings_ui_labels, update_settings_content, volume_stepper_buttons,
};
use camera::GameCameraPlugin;
use ik::IkPlugin;
pub use sound::SoundPlugin;

pub struct GameplayPlugin;
#[derive(Resource, Clone)]
pub struct PlayerAnimations {
    pub graph: AnimationGraphHandle,
    pub idle_node: AnimationNodeIndex,
    pub walk_node: AnimationNodeIndex,
    pub sprint_node: AnimationNodeIndex,
    pub sprint_left_node: AnimationNodeIndex,
    pub jog_diagonal_node: AnimationNodeIndex,
    pub side_step_node: AnimationNodeIndex,
    pub jump_node: AnimationNodeIndex,
    pub roll_node: AnimationNodeIndex,
    pub guard_node: AnimationNodeIndex,
    pub cast_node: AnimationNodeIndex,
}

impl Plugin for GameplayPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            .add_plugins(GameCameraPlugin)
            .add_plugins(SoundPlugin)
            .add_plugins(IkPlugin)
            .init_resource::<PauseMenuState>()
            .init_resource::<player::animation_test::PlayerAnimationTest>()
            .init_state::<player::skill::PlayerSkillBind>()
            .init_resource::<elevator::ElevatorState>()
            .add_systems(Startup, player::animation_test::start_animation_test_app)
            .add_systems(
                FixedUpdate,
                (
                    elevator::initialize_elevator,
                    elevator::elevator_system,
                )
                    .chain()
                    .run_if(in_state(AppState::InGame))
                    .after(manage_map_proximity_colliders)
                    .before(PhysicsSystems::StepSimulation),
            )
            .add_systems(
                FixedUpdate,
                elevator::sync_elevator_rider
                    .run_if(in_state(AppState::InGame))
                    .after(PhysicsSystems::StepSimulation),
            )
            .add_systems(OnEnter(AppState::Loading), scene::setup_game)
            .add_systems(OnEnter(AppState::InGame), scene::fix_map_materials)
            .add_systems(OnEnter(AppState::InGame), pause::setup_pause_menu)
            .add_systems(
                Update,
                (
                    pause::toggle_pause_menu,
                    pause::pause_menu_buttons,
                    dragon::update_dragon_behavior.run_if(in_state(AppState::InGame)),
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
                    player::player_footsteps
                        .run_if(in_state(AppState::InGame))
                        .after(player::player_move),
                    player::skill::act_player_skill.run_if(in_state(AppState::InGame)),
                    player::skill::update_ice_cone_attacks.run_if(in_state(AppState::InGame)),
                    player::animation_test::control_player_animation_test
                        .run_if(in_state(AppState::InGame))
                        .before(player::player_animation),
                    player::player_animation
                        .run_if(in_state(AppState::InGame))
                        .after(player::player_move),
                    player::animation_test::report_player_animation_test
                        .run_if(in_state(AppState::InGame))
                        .after(player::player_animation),
                ),
            )
            // Settings UI: active in-game as well as in the start menu.
            .add_systems(
                Update,
                (
                    crate::menu::settings::settings_tab_buttons,
                    crate::menu::settings::update_settings_content,
                    crate::menu::settings::fps_toggle_button,
                    crate::menu::settings::cooldown_debug_toggle_button,
                    crate::menu::settings::player_position_toggle_button,
                    crate::menu::settings::ik_debug_toggle_button,
                    crate::menu::settings::terrain_colors_toggle_button,
                    crate::menu::settings::fullscreen_toggle_button,
                    crate::menu::settings::fov_stepper_buttons,
                    crate::menu::settings::mouse_sensitivity_stepper_buttons,
                    crate::menu::settings::volume_stepper_buttons,
                    crate::menu::settings::keybind_buttons,
                    crate::menu::settings::keybind_capture,
                    crate::menu::settings::settings_reset_button,
                    crate::menu::settings::settings_save_button,
                    crate::menu::settings::sync_settings_ui_labels,
                )
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                map::update_terrain_debug_colors.run_if(in_state(AppState::InGame)),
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
                (
                    manage_map_proximity_colliders,
                    map::recover_players_inside_terrain,
                )
                    .chain()
                    .run_if(in_state(AppState::InGame))
                    .before(PhysicsSystems::StepSimulation),
            )
            .add_systems(
                Update,
                pause::pause_settings_back_button.run_if(in_state(AppState::InGame)),
            )
            .add_systems(Update, player::skill::decrease_cooltimes)
            .add_systems(
                OnExit(AppState::InGame),
                (pause::cleanup_gameplay, elevator::reset_elevator),
            )
            .add_observer(character::damage::damage_detection_collision_start);

        // Optional automated combat verification.
        if combat_selftest::selftest_enabled() {
            let selftest = combat_selftest::CombatSelfTest::from_env();

            info!(
                "combat_selftest: enabled - mode {:?}: the player is held in front of the boss",
                selftest.mode()
            );

            app.insert_resource(selftest);

            app.insert_resource(bevy::winit::WinitSettings {
                focused_mode: bevy::winit::UpdateMode::Continuous,
                unfocused_mode: bevy::winit::UpdateMode::Continuous,
            });
        }
    }
}
