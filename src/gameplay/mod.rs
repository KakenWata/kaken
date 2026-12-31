use avian3d::prelude::*;
use bevy::prelude::*;

use crate::AppState;
use crate::gameplay::map::manage_map_proximity_colliders;
pub(crate) mod camera;
pub mod character;
pub use character::Character;
pub(crate) mod breakable;
mod combat;
pub use combat::DefenseResultKind;
mod combat_selftest;
mod constants;
pub use constants::*;
mod components;
pub use components::*;
pub use difficulty::Difficulty;
mod debug_flags;
mod difficulty;
mod hierarchy_debug;
mod dragon;
pub use dragon::attack::TelegraphMarker;
pub use dragon::{DragonAct, DragonBehavior, DragonBehaviorState, DragonSpawnIntro, TelegraphKind};
// コンバットデバッグHUD（menu::hud::combat_debug）用の内部参照。
pub(crate) use dragon::attack::{DragonAttack, DragonSwoop};
pub(crate) use dragon::get_pattern_by_act;
mod ground_probe;
mod map;
pub use map::{MapColliderScene, MapSceneRoot};
pub mod cursor;
pub mod dragon_capture;
pub mod fx;
mod mesh;
pub(crate) mod physics_debug;

pub mod elevator;
pub mod ik;
pub mod parry_capture;
mod pause;
pub mod player;
pub mod quest;
pub mod quest_guide;
pub(crate) mod ray_debug;
pub mod run_stats;
mod scene;
pub mod sound;
pub mod time_attack;
mod victory;
use crate::gameplay::scene::initialize_player_collider;
use camera::GameCameraPlugin;
use fx::FxPlugin;
use ik::IkPlugin;
pub use sound::SoundPlugin;

pub struct GameplayPlugin;

/// 固定更新レート（Hz）。小さい値ほど物理サブステップと
/// FixedUpdateのレイキャスト負荷が減る。Bevyのデフォルトに戻すには
/// `64.0` にする。
const FIXED_UPDATE_HZ: f64 = 50.0;

#[derive(Resource, Clone)]
pub struct PlayerAnimations {
    pub graph: AnimationGraphHandle,
    pub idle_node: AnimationNodeIndex,
    pub walk_node: AnimationNodeIndex,
    pub sprint_node: AnimationNodeIndex,
    pub run_node: AnimationNodeIndex,
    pub sprint_left_node: AnimationNodeIndex,
    pub jog_diagonal_node: AnimationNodeIndex,
    pub side_step_node: AnimationNodeIndex,
    pub jump_node: AnimationNodeIndex,
    pub roll_node: AnimationNodeIndex,
    pub guard_node: AnimationNodeIndex,
    pub cast_node: AnimationNodeIndex,
    pub attack_slash1_node: AnimationNodeIndex,
    pub attack_slash3_node: AnimationNodeIndex,
    pub attack_slash4_node: AnimationNodeIndex,
    pub attack_slash5_node: AnimationNodeIndex,
    pub attack_heavy_node: AnimationNodeIndex,
    pub attack_impact_node: AnimationNodeIndex,
    pub attack_spin_node: AnimationNodeIndex,
    pub attack_slide_node: AnimationNodeIndex,
    pub attack_jump_node: AnimationNodeIndex,
    /// 被弾フリンチ（`PLAYER_HURT_GLB`）。
    pub hurt_node: AnimationNodeIndex,
    /// 死亡モーション（`PLAYER_DEATH_GLB`）。
    pub death_node: AnimationNodeIndex,
}

/// Dev タブの Collider Debug 設定を PhysicsGizmos の有効/無効に反映する。
fn sync_collider_debug_gizmos(
    settings: Res<crate::menu::settings::GameSettings>,
    mut store: ResMut<GizmoConfigStore>,
) {
    let enabled = settings.show_collider_debug;
    let config = store.config_mut::<PhysicsGizmos>().0;
    if config.enabled != enabled {
        config.enabled = enabled;
    }
}

impl Plugin for GameplayPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(FIXED_UPDATE_HZ))
            .init_resource::<fx::flame::FlameAssets>()
            .init_asset::<fx::flame::FlameMaterial>()
            .init_asset::<fx::flame::FlameComparisonMaterial>()
            .add_plugins((
                bevy::pbr::MaterialPlugin::<fx::flame::FlameMaterial>::default(),
                bevy::pbr::MaterialPlugin::<fx::flame::FlameComparisonMaterial>::default(),
            ))
            .add_plugins(PhysicsPlugins::default())
            // コライダーのワイヤーフレーム表示。
            // 既定では無効で、Dev タブの Collider Debug で切り替える。
            .add_plugins(PhysicsDebugPlugin)
            .insert_gizmo_config(
                PhysicsGizmos::colliders(Color::srgb(0.3, 0.9, 0.5)),
                GizmoConfig {
                    enabled: false,
                    ..default()
                },
            )
            .add_systems(First, ray_debug::prepare_ray_debug)
            .add_systems(First, debug_flags::prepare_debug_flags)
            .add_systems(Last, ray_debug::draw_ray_debug)
            .add_systems(
                Last,
                (
                    physics_debug::draw_contact_debug,
                    physics_debug::draw_velocity_debug,
                ),
            )
            .add_plugins(GameCameraPlugin)
            .add_plugins(bevy_hanabi::HanabiPlugin)
            .add_plugins(FxPlugin)
            .add_plugins(SoundPlugin)
            .add_plugins(IkPlugin)
            .init_resource::<PauseMenuState>()
            .init_resource::<PauseBlurState>()
            .init_resource::<CaptureInputLock>()
            .init_resource::<CaptureMoveDrive>()
            .init_resource::<player::animation_test::PlayerAnimationTest>()
            .init_resource::<player::walking_bob_test::WalkingBobTest>()
            .init_state::<player::skill::PlayerSkillBind>()
            .init_resource::<elevator::ElevatorState>()
            .init_resource::<elevator::ElevatorGuideState>()
            .init_resource::<elevator::ElevatorDestinationGuideState>()
            .init_resource::<player::weapon::WeaponAttachmentDiagnostics>()
            .init_resource::<scene::DragonEncounterSpawn>()
            .init_resource::<time_attack::RunTimer>()
            .init_resource::<run_stats::RunStats>()
            .init_resource::<dragon::crystal::CrystalWaveTracker>()
            .init_resource::<dragon::crystal::ArenaCenter>()
            .init_resource::<Difficulty>()
            .init_resource::<dragon::DragonFlightCeiling>()
            .init_resource::<victory::PendingVictory>()
            .init_resource::<player::head::HairSwayMemory>()
            .init_resource::<character::damage::PendingPlayerGameOver>()
            .init_resource::<ground_probe::PlayerGroundProbe>()
            .init_resource::<quest::QuestState>()
            .init_resource::<player::ground_stick::IslandKillPlane>()
            .init_resource::<quest_guide::QuestGuideState>()
            .init_resource::<quest_guide::QuestGuideTarget>()
            .add_systems(
                Startup,
                (
                    player::animation_test::start_animation_test_app,
                    player::walking_bob_test::start_walking_bob_test,
                ),
            )
            .add_systems(
                FixedPostUpdate,
                (elevator::initialize_elevator, elevator::elevator_system)
                    .chain()
                    .run_if(in_state(AppState::InGame))
                    .before(PhysicsSystems::StepSimulation),
            )
            .add_systems(
                FixedPostUpdate,
                player::player_move_and_slide
                    .run_if(in_state(AppState::InGame))
                    .after(elevator::elevator_system)
                    .before(PhysicsSystems::StepSimulation),
            )
            // move_and_slide の結果を Position にも反映する。
            // Writeback の position_to_transform が古い Position で
            // Transform を上書きしないよう、必ず Writeback より前に置く。
            .add_systems(
                FixedPostUpdate,
                player::player_sync_position
                    .run_if(in_state(AppState::InGame))
                    .after(player::player_move_and_slide)
                    .before(PhysicsSystems::Writeback),
            )
            .add_systems(
                FixedPostUpdate,
                elevator::sync_elevator_rider
                    .run_if(in_state(AppState::InGame))
                    .after(PhysicsSystems::StepSimulation),
            )
            .add_systems(OnEnter(AppState::Loading), scene::setup_game)
            // マップの両面描画化はGLB非同期ロードを待つため Update で処理する。
            .add_systems(
                Update,
                scene::fix_map_materials.run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                OnEnter(AppState::InGame),
                player::skill::reset_player_skill_bind,
            )
            .add_systems(
                OnEnter(AppState::InGame),
                (time_attack::start_run_timer, run_stats::reset_run_stats),
            )
            .add_systems(
                Update,
                time_attack::tick_run_timer.run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                run_stats::start_run_stats_tracking
                    .run_if(in_state(AppState::InGame))
                    .before(player::attack::handle_normal_attack)
                    .before(character::damage::damage_detection),
            )
            .add_systems(
                Update,
                (
                    quest::update_quest_progress,
                    quest::despawn_barrel_quest_barrier_when_cleared,
                )
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(OnEnter(AppState::InGame), pause::setup_pause_menu)
            .add_systems(
                OnEnter(AppState::InGame),
                (quest::reset_quest, quest::spawn_barrel_quest_barrier),
            )
            .add_systems(
                OnEnter(AppState::InGame),
                player::ground_stick::reset_island_kill_plane,
            )
            .add_systems(
                OnExit(AppState::InGame),
                player::animation_test::reset_player_animation_test,
            )
            .add_systems(
                Update,
                ground_probe::probe_player_ground
                    .run_if(in_state(AppState::InGame))
                    .before(ik::update_ik_grounding)
                    .before(player::player_animation)
                    .before(player::player_footsteps),
            )
            .add_systems(
                Update,
                (
                    // ポーズメニューは InGame 専用。StartMenu の設定パネルも
                    // SettingsPanel コンポーネントを持つため、状態制限がないと
                    // Esc で設定パネルだけ閉じてメニューが戻らず画面が空になる。
                    pause::toggle_pause_menu.run_if(in_state(AppState::InGame)),
                    pause::sync_physics_with_pause_menu
                        .run_if(in_state(AppState::InGame))
                        .after(pause::toggle_pause_menu),
                    pause::pause_menu_buttons.run_if(in_state(AppState::InGame)),
                    pause::sync_pause_blur_image.run_if(in_state(AppState::InGame)),
                    pause::pause_menu_item_glow.run_if(in_state(AppState::InGame)),
                    elevator::update_elevator_guide.run_if(in_state(AppState::InGame)),
                    elevator::update_elevator_destination_guide.run_if(in_state(AppState::InGame)),
                    scene::spawn_dragon_after_elevator_arrival
                        .run_if(in_state(AppState::InGame))
                        .before(dragon::update_dragon_behavior),
                    // ドラゴン戦テスト：専用アリーナ（床＋壁）を生成する。
                    scene::setup_dragon_test_arena
                        .run_if(in_state(AppState::InGame))
                        .run_if(resource_exists::<combat_selftest::DragonArenaTest>)
                        .before(scene::spawn_dragon_after_elevator_arrival),
                    // ドラゴン戦テスト：エレベーター到着扱いにして即出現させる。
                    scene::dragon_test_prepare_elevator
                        .run_if(in_state(AppState::InGame))
                        .run_if(resource_exists::<combat_selftest::DragonArenaTest>),
                    // ドラゴン戦テスト：ドラゴン出現後にプレイヤーをアリーナへ置く。
                    scene::place_player_for_dragon_test
                        .run_if(in_state(AppState::InGame))
                        .run_if(resource_exists::<combat_selftest::DragonArenaTest>),
                    // ドラゴン戦テスト：足元オフセット実測用のデバッグログ。
                    scene::dragon_test_log_dragon_feet
                        .run_if(in_state(AppState::InGame))
                        .run_if(resource_exists::<combat_selftest::DragonArenaTest>),
                    dragon::update_dragon_behavior.run_if(in_state(AppState::InGame)),
                    dragon::update_dragon_stagger
                        .run_if(in_state(AppState::InGame))
                        .after(dragon::update_dragon_behavior)
                        .before(dragon::plan_dragon_steering)
                        .before(dragon::attack::spawn_dragon_attacks),
                    dragon::plan_dragon_steering
                        .run_if(in_state(AppState::InGame))
                        .after(dragon::update_dragon_behavior),
                    dragon::apply_dragon_steering
                        .run_if(in_state(AppState::InGame))
                        .after(dragon::plan_dragon_steering),
                    dragon::attack::spawn_dragon_attacks
                        .run_if(in_state(AppState::InGame))
                        .after(dragon::update_dragon_behavior),
                    dragon::attack::update_dragon_lunge
                        .run_if(in_state(AppState::InGame))
                        .after(dragon::attack::spawn_dragon_attacks),
                    dragon::attack::update_dragon_swoop
                        .run_if(in_state(AppState::InGame))
                        .after(dragon::attack::spawn_dragon_attacks),
                    dragon::attack::update_dragon_attacks
                        .run_if(in_state(AppState::InGame))
                        .after(dragon::attack::update_dragon_lunge),
                ),
            )
            // タプル上限（20システム）対策で火炎モデル更新は別登録。
            .add_systems(
                Update,
                (
                    dragon::attack::clamp_dragon_lunge_distance
                        .run_if(in_state(AppState::InGame))
                        .after(dragon::attack::spawn_dragon_attacks)
                        .before(dragon::attack::update_dragon_lunge),
                    dragon::attack::update_dragon_fire_blasts
                        .run_if(in_state(AppState::InGame))
                        .after(dragon::attack::update_dragon_attacks),
                ),
            )
            // 炎シェーダー素材のロード監視＋プレーンへのマテリアル割当＋時間進行。
            .add_systems(
                Update,
                (
                    fx::flame::setup_flame_assets,
                    fx::flame::apply_flame_materials.run_if(in_state(AppState::InGame)),
                    fx::flame::play_baked_flame_animations
                        .run_if(in_state(AppState::InGame))
                        .after(fx::flame::setup_flame_assets),
                    fx::flame::update_flame_cards.run_if(in_state(AppState::InGame)),
                    fx::flame::update_flame_time
                        .run_if(in_state(AppState::InGame))
                        .after(fx::flame::setup_flame_assets),
                    fx::flame::update_flame_comparison_time
                        .run_if(in_state(AppState::InGame))
                        .after(fx::flame::setup_flame_assets),
                ),
            )
            .add_systems(
                Update,
                // クエスト誘導：目的地解決→経路計算の順で chained。
                (
                    quest_guide::resolve_quest_guide_target,
                    quest_guide::update_quest_guide,
                )
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                // 誘導モートの流れ → 残像ゴーストの順で更新する。
                (
                    elevator::animate_guide_motes.after(elevator::update_elevator_guide),
                    elevator::animate_guide_mote_trails,
                    quest_guide::animate_quest_guide_motes,
                    quest_guide::animate_quest_guide_mote_trails,
                )
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (
                    // ドラゴン出現シーケンス（空からの滑空・着地）。
                    scene::update_dragon_spawn_intro.run_if(in_state(AppState::InGame)),
                    (
                        dragon::attack::update_telegraph_markers,
                        dragon::attack::update_telegraph_timing_rings,
                        dragon::origin_glow::update_attack_origin_glows,
                    )
                        .run_if(in_state(AppState::InGame)),
                    dragon::update_dragon_facing
                        .run_if(in_state(AppState::InGame))
                        .after(dragon::plan_dragon_steering),
                    dragon::update_dragon_idle_roars.run_if(in_state(AppState::InGame)),
                    dragon::ensure_dragon_procedural_rig
                        .run_if(in_state(AppState::InGame))
                        .before(dragon::dragon_animation),
                    dragon::dragon_animation.run_if(in_state(AppState::InGame)),
                    dragon::update_placeholder_animator.run_if(in_state(AppState::InGame)),
                    player::player_look.run_if(in_state(AppState::InGame)),
                    // 詠唱中（PlayerSkillBind::Binding）も player_move を
                    // 動かし、移動しながらスキル発動できるようにする。
                    // 移動速度は combat_state に応じた倍率で調整される。
                    player::player_move
                        .run_if(in_state(AppState::InGame))
                        .after(player::player_look),
                    player::apply_root_motion
                        .run_if(in_state(AppState::InGame))
                        .after(player::player_move),
                    player::player_footsteps
                        .run_if(in_state(AppState::InGame))
                        .after(player::player_move),
                    player::skill::act_player_skill.run_if(in_state(AppState::InGame)),
                    player::skill::update_ice_cone_attacks.run_if(in_state(AppState::InGame)),
                    player::skill::update_ice_wave_volley.run_if(in_state(AppState::InGame)),
                    player::target_marker::update_target_marker.run_if(in_state(AppState::InGame)),
                    player::animation_test::control_player_animation_test
                        .run_if(in_state(AppState::InGame))
                        .before(player::player_animation),
                    player::weapon::attach_sword_to_right_hand.run_if(in_state(AppState::InGame)),
                    player::animation::apply_player_animation_masks
                        .run_if(in_state(AppState::InGame))
                        .before(player::player_animation),
                    player::player_animation
                        .run_if(in_state(AppState::InGame))
                        .after(player::player_move)
                        .after(player::attack::handle_normal_attack),
                    player::animation_test::report_player_animation_test
                        .run_if(in_state(AppState::InGame))
                        .after(player::player_animation),
                ),
            )
            .add_systems(
                Update,
                dragon::ensure_dragon_skinned_mesh_bounds.run_if(in_state(AppState::InGame)),
            )
            // 設定UI：ゲーム中だけでなくスタートメニューでも有効
            .add_systems(
                Update,
                (
                    crate::menu::settings::settings_tab_buttons,
                    crate::menu::settings::update_settings_content,
                    crate::menu::settings::credit_readme_button,
                    crate::menu::settings::readme_close_button,
                    crate::menu::settings::fps_toggle_button,
                    crate::menu::settings::cooldown_debug_toggle_button,
                    crate::menu::settings::player_position_toggle_button,
                    crate::menu::settings::ik_debug_toggle_button,
                    crate::menu::settings::ray_debug_toggle_button,
                    crate::menu::settings::terrain_colors_toggle_button,
                    crate::menu::settings::collider_debug_toggle_button,
                    crate::menu::settings::settings_toggle_button,
                    crate::menu::settings::quality_cycle_button,
                    crate::menu::settings::flame_method_cycle_button,
                    crate::menu::settings::fullscreen_toggle_button,
                    (
                        crate::menu::settings::fov_stepper_buttons,
                        crate::menu::settings::mouse_sensitivity_stepper_buttons,
                        crate::menu::settings::ambient_brightness_stepper_buttons,
                        crate::menu::settings::color_strength_stepper_buttons,
                        crate::menu::settings::scroll_developer_tab,
                    ),
                )
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (
                    crate::menu::settings::keybind_buttons,
                    crate::menu::settings::keybind_capture,
                    crate::menu::settings::settings_reset_button,
                    crate::menu::settings::settings_save_button,
                    crate::menu::settings::sync_settings_ui_labels,
                    crate::menu::settings::sync_ambient_brightness_label,
                    crate::menu::settings::sync_collider_debug_label,
                    crate::menu::settings::sync_generic_toggle_labels,
                    crate::menu::settings::sync_flame_method_label,
                    (
                        crate::menu::settings::volume_slider_interaction,
                        crate::menu::settings::sync_volume_sliders,
                    )
                        .chain(),
                )
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                sync_collider_debug_gizmos.run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (
                    scene::follow_sky_dome,
                    map::update_terrain_debug_colors,
                    map::update_map_collider_gizmo_lod,
                )
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (
                    player::attack::update_homing_swords,
                    player::attack::update_sword_attacks,
                    player::attack::handle_normal_attack
                        .after(player::attack::update_sword_attacks),
                    player::attack::handle_parry,
                    player::guard_shield::update_guard_shield.after(player::attack::handle_parry),
                    player::mesh_colors::update_player_mesh_colors
                        .before(player::parry_glow::update_player_parry_body_glow),
                    player::parry_glow::update_player_parry_body_glow
                        .after(player::attack::handle_parry),
                    player::parry_counter_ring::update_parry_counter_ring
                        .after(player::attack::handle_parry),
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
                character::damage::damage_detection
                    .run_if(in_state(AppState::InGame))
                    .after(player::player_move)
                    .after(player::attack::handle_normal_attack)
                    .after(player::attack::handle_parry)
                    .after(player::attack::update_sword_attacks)
                    .after(player::attack::update_homing_swords)
                    .after(player::skill::act_player_skill)
                    .after(player::skill::update_ice_cone_attacks)
                    .after(dragon::attack::update_dragon_attacks)
                    .after(dragon::attack::update_dragon_swoop)
                    .after(dragon::attack::update_dragon_fire_blasts),
            )
            .add_systems(
                Update,
                character::damage::update_parry_popups.run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (
                    breakable::initialize_barrel_pieces,
                    breakable::snap_barrels_to_ground,
                    breakable::tick_breakable_lifetime,
                    breakable::tick_barrel_debris_fade,
                )
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                breakable::detect_breakable_hits
                    .run_if(in_state(AppState::InGame))
                    .after(player::attack::update_sword_attacks)
                    .after(player::attack::update_homing_swords)
                    .after(player::skill::update_ice_cone_attacks),
            )
            .add_systems(
                Update,
                (
                    dragon::crystal::update_crystal_waves,
                    dragon::crystal::tick_crystal_waves,
                    dragon::crystal::update_crystal_link_beams,
                )
                    .run_if(in_state(AppState::InGame))
                    .after(dragon::update_dragon_behavior),
            )
            .add_systems(
                Update,
                dragon::crystal::detect_crystal_hits
                    .run_if(in_state(AppState::InGame))
                    .after(player::attack::update_sword_attacks)
                    .after(player::attack::update_homing_swords)
                    .after(player::skill::update_ice_cone_attacks),
            )
            .add_systems(
                Update,
                victory::update_victory_sequence.run_if(in_state(AppState::InGame)),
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
                Update,
                character::damage::update_pending_player_game_over
                    .run_if(in_state(AppState::InGame)),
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
                FixedUpdate,
                player::step_up_small_obstacles
                    .run_if(in_state(AppState::InGame))
                    .after(PhysicsSystems::StepSimulation),
            )
            .add_systems(
                FixedUpdate,
                player::stabilize_grounded_vertical_motion
                    .run_if(in_state(AppState::InGame))
                    .after(PhysicsSystems::StepSimulation)
                    .after(elevator::sync_elevator_rider),
            )
            .add_systems(
                FixedUpdate,
                player::recover_players_from_falls
                    .run_if(in_state(AppState::InGame))
                    .after(player::stabilize_grounded_vertical_motion),
            )
            .add_systems(
                Update,
                (pause::pause_settings_back_button,).run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                player::skill::decrease_cooltimes.run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (
                    player::head::attach_head_to_player,
                    player::head::align_attached_head,
                    player::head::setup_head_sway_nodes,
                    player::head::update_head_sway,
                )
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                OnExit(AppState::InGame),
                (
                    pause::cleanup_gameplay,
                    elevator::reset_elevator,
                    quest_guide::reset_quest_guide,
                    character::damage::cleanup_damage_numbers,
                ),
            )
            .add_observer(character::damage::damage_detection_collision_start)
            .add_systems(
                PostUpdate,
                initialize_player_collider.after(TransformSystems::Propagate),
            )
            // 剣振りに連動する腕振り：アニメーション評価（AnimationSystems）の
            // 後・Transform伝播の前にボーンへ追加回転を掛ける。
            .add_systems(
                PostUpdate,
                (
                    player::attack::resolve_sword_arm_bones,
                    player::attack::animate_sword_arm_swing,
                    // 背中収納/抜刀：アニメーション評価の後・Transform伝播の前に
                    // 剣ピボットのローカル姿勢と親（Hand_R/Chest）を更新する。
                    player::weapon::update_sword_sheath,
                )
                    .chain()
                    .run_if(in_state(AppState::InGame))
                    .after(bevy::app::AnimationSystems)
                    .before(TransformSystems::Propagate),
            );
        app.add_systems(
            PostUpdate,
            (
                dragon::probe_dragon_skinned_mesh_clearance,
                dragon::apply_dragon_skinned_mesh_clearance,
            )
                .chain()
                .run_if(in_state(AppState::InGame))
                .after(bevy::app::AnimationSystems)
                .before(TransformSystems::Propagate),
        );
        // B0004（ChildOf の親に GlobalTransform 無し）の発生源特定用診断。
        app.add_systems(Last, hierarchy_debug::diagnose_broken_childof);
        // 任意の自動戦闘検証。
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

        // ドラゴン戦テスト：プレイヤーが実際に遊べる検証モード。
        // 自動化はせず、アリーナにドラゴンを即出現させて
        // プレイヤーをその近くへ置くだけ。
        if combat_selftest::dragon_test_enabled() {
            info!("dragon_test: enabled - spawning the dragon on the arena immediately");

            app.insert_resource(combat_selftest::DragonArenaTest::default());

            app.insert_resource(bevy::winit::WinitSettings {
                focused_mode: bevy::winit::UpdateMode::Continuous,
                unfocused_mode: bevy::winit::UpdateMode::Continuous,
            });
        }
    }
}
