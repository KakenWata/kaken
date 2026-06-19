use avian3d::prelude::*;
use bevy::prelude::*;

use crate::AppState;
use crate::gameplay::scene_setup::manage_map_proximity_colliders;
mod camera;
mod character;
mod dragon_animation;
mod pause_menu;
mod player;
mod scene_setup;
mod skill;

const MOVE_SPEED: f32 = 8.0;
const DASH_SPEED: f32 = 14.0;
const JUMP_SPEED: f32 = 6.0;
const MOUSE_SENSITIVITY: f32 = 0.002;
const PLAYER_HEIGHT: f32 = 10.0;
const INITIAL_PITCH: f32 = -0.25;
const TPS_CAMERA_OFFSET: Vec3 = Vec3::new(0.0, 15.0, 6.0);
const SKY_PMREM_EXR: &str = "sky/belfast_sunset_puresky_4k.exr";
const SKY_DOME_ROTATION: Vec3 = Vec3::new(
    std::f32::consts::FRAC_PI_6,
    std::f32::consts::FRAC_PI_6,
    -std::f32::consts::FRAC_PI_3,
);
// const MAP_GLB: &str = "3d/tent-blockbench/source/model.gltf";
const MAP_GLB: &str = "3d/map/mainMap.glb";
const MAP_COL_GLB: &str = "3d/map/mainMap_col.glb";
const DRAGON_GLTF: &str = "dragon/Dragon_Baked_Actions.glb";

pub struct GameplayPlugin;
#[derive(Component)]
pub struct LodMeshes {
    pub high: Handle<Mesh>,
    pub low: Handle<Mesh>,
}
pub fn update_lod_system(
    player_query: Query<&GlobalTransform, With<Player>>,
    mut query: Query<(&GlobalTransform, &mut Mesh3d, &LodMeshes)>,
) {
    let Ok(player_tx) = player_query.single() else {
        return;
    };
    let player_pos = player_tx.translation();

    for (transform, mut mesh3d, lods) in query.iter_mut() {
        let dist = player_pos.distance_squared(transform.translation());
        // 50m�̓��i2500.0�j�Ŕ���
        let new_handle = if dist < 2500.0 { &lods.high } else { &lods.low };

        if mesh3d.0 != *new_handle {
            mesh3d.0 = new_handle.clone();
        }
    }
}
impl Plugin for GameplayPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            .init_resource::<PauseMenuState>()
            .add_systems(
                OnEnter(AppState::InGame),
                (scene_setup::setup_game, pause_menu::setup_pause_menu).chain(),
            )
            .add_systems(
                Update,
                (
                    pause_menu::toggle_pause_menu,
                    pause_menu::pause_menu_buttons,
                    pause_menu::grab_cursor_on_start,
                    dragon_animation::start_dragon_animation,
                    (
                        player::player_look,
                        player::player_move,
                        camera::update_third_person_camera,
                        player::player_skill::act_player_skill,
                    )
                        .chain(),
                )
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                FixedUpdate,
                (manage_map_proximity_colliders)
                    .run_if(in_state(AppState::InGame))
                    .before(PhysicsSystems::StepSimulation),
            )
            .add_systems(Update, skill::decrease_cooltimes)
            .add_systems(OnExit(AppState::InGame), pause_menu::cleanup_gameplay);
    }
}

#[derive(Component)]
struct GameplayEntity;

#[derive(Component)]
struct Player;

#[derive(Component)]
struct ThirdPersonCamera;

#[derive(Component)]
struct Dragon;

#[derive(Component)]
struct LookAngles {
    yaw: f32,
    pitch: f32,
}

#[derive(Resource, Clone)]
struct DragonAnimations {
    graph: AnimationGraphHandle,
    node: AnimationNodeIndex,
}

#[derive(Resource, Default)]
struct PauseMenuState {
    open: bool,
}

#[derive(Component)]
struct PauseMenuRoot;

#[derive(Component)]
struct PauseQuitButton;

#[derive(Component)]
struct PauseHomeButton;
