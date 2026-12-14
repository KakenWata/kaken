pub mod fps;
pub mod hp;
pub mod perf;
pub mod position;
pub mod quest;
pub mod skill;
pub mod tutorial;

use bevy::prelude::*;

use crate::AppState;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Startup,
            (fps::setup_fps_overlay, position::setup_position_overlay, perf::setup_perf_overlay),
        )
        .init_resource::<perf::PerfMonitor>()
        .add_systems(
            Update,
            (
                fps::update_fps_overlay,
                fps::update_fps_graph,
                fps::sync_fps_overlay_visibility,
                position::update_position_overlay,
                position::sync_position_overlay_visibility,
                perf::update_perf_overlay,
                perf::sync_perf_overlay_visibility,
            ),
        )
        .add_systems(OnEnter(AppState::InGame), skill::setup_skill_hud)
        .add_systems(OnEnter(AppState::InGame), hp::setup_hp_bars)
        .add_systems(OnEnter(AppState::InGame), quest::setup_quest_log)
        .add_systems(
            OnEnter(AppState::InGame),
            tutorial::setup_controls_tutorial,
        )
        .add_systems(
            Update,
            (
                skill::skill_button_interaction.run_if(in_state(AppState::InGame)),
                skill::update_skill_cooldown_display.run_if(in_state(AppState::InGame)),
                skill::update_combo_display.run_if(in_state(AppState::InGame)),
                hp::update_hp_bars.run_if(in_state(AppState::InGame)),
                hp::sync_dragon_hp_bar_visibility.run_if(in_state(AppState::InGame)),
                quest::update_quest_log.run_if(in_state(AppState::InGame)),
                tutorial::dismiss_controls_tutorial.run_if(in_state(AppState::InGame)),
            ),
        )
        .add_systems(OnExit(AppState::InGame), skill::cleanup_skill_hud)
        .add_systems(OnExit(AppState::InGame), hp::cleanup_hp_bars)
        .add_systems(OnExit(AppState::InGame), quest::cleanup_quest_log)
        .add_systems(OnExit(AppState::InGame), tutorial::cleanup_controls_tutorial);
    }
}
