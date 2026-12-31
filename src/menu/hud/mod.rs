pub mod combat_debug;
pub mod combat_gauges;
pub mod damage_direction;
pub mod datetime;
pub mod debug_column;
pub mod dragon_debug;
pub mod fps;
pub mod hp;
pub mod objective;
pub mod perf;
pub mod position;
pub mod quest;
pub mod score;
pub mod skill;
pub mod tutorial;

use bevy::prelude::*;

use crate::AppState;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        // 右上カラムを先に作り、各オーバーレイをその子にして
        // 縦積みで重なりを防ぐ。chain で生成順を保証する。
        app.add_systems(
            Startup,
            (
                debug_column::setup_debug_overlay_column,
                fps::setup_fps_overlay,
                position::setup_position_overlay,
                perf::setup_perf_overlay,
                dragon_debug::setup_dragon_debug_overlay,
                datetime::setup_datetime_overlay,
                combat_debug::setup_combat_debug_overlay,
            )
                .chain(),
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
                dragon_debug::update_dragon_debug,
                dragon_debug::sync_dragon_debug_visibility,
                datetime::update_datetime_overlay,
                datetime::sync_datetime_overlay_visibility,
                combat_debug::update_combat_debug,
                combat_debug::sync_combat_debug_visibility,
            ),
        )
        .add_systems(OnEnter(AppState::InGame), skill::setup_skill_hud)
        .add_systems(OnEnter(AppState::InGame), score::setup_score_hud)
        .add_systems(OnEnter(AppState::InGame), hp::setup_hp_bars)
        .add_systems(
            OnEnter(AppState::InGame),
            combat_gauges::setup_combat_gauges,
        )
        .add_systems(
            OnEnter(AppState::InGame),
            damage_direction::setup_damage_direction,
        )
        .add_systems(OnEnter(AppState::InGame), quest::setup_quest_log)
        .add_systems(
            OnEnter(AppState::InGame),
            objective::setup_objective_indicator,
        )
        .add_systems(OnEnter(AppState::InGame), tutorial::setup_controls_tutorial)
        .add_systems(
            Update,
            (
                skill::skill_button_interaction.run_if(in_state(AppState::InGame)),
                skill::update_skill_cooldown_display.run_if(in_state(AppState::InGame)),
                skill::update_combo_display.run_if(in_state(AppState::InGame)),
                hp::update_hp_bars.run_if(in_state(AppState::InGame)),
                hp::sync_dragon_hp_bar_visibility.run_if(in_state(AppState::InGame)),
                hp::update_player_hurt_flash.run_if(in_state(AppState::InGame)),
                combat_gauges::update_combat_gauges.run_if(in_state(AppState::InGame)),
                combat_gauges::update_timing_bar.run_if(in_state(AppState::InGame)),
                damage_direction::update_damage_direction.run_if(in_state(AppState::InGame)),
                quest::update_quest_log.run_if(in_state(AppState::InGame)),
                tutorial::dismiss_controls_tutorial.run_if(in_state(AppState::InGame)),
                tutorial::update_barrel_attack_prompt
                    .run_if(in_state(AppState::InGame)),
                score::update_score_hud.run_if(in_state(AppState::InGame)),
            ),
        )
        .add_systems(OnExit(AppState::InGame), skill::cleanup_skill_hud)
        .add_systems(OnExit(AppState::InGame), score::cleanup_score_hud)
        .add_systems(OnExit(AppState::InGame), hp::cleanup_hp_bars)
        .add_systems(
            OnExit(AppState::InGame),
            combat_gauges::cleanup_combat_gauges,
        )
        .add_systems(
            OnExit(AppState::InGame),
            damage_direction::cleanup_damage_direction,
        )
        .add_systems(OnExit(AppState::InGame), quest::cleanup_quest_log)
        .add_systems(
            OnExit(AppState::InGame),
            objective::cleanup_objective_indicator,
        )
        .add_systems(
            OnExit(AppState::InGame),
            tutorial::cleanup_controls_tutorial,
        );
    }
}
