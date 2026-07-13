use avian3d::prelude::*;
use bevy::prelude::*;

use crate::AppState;
use crate::gameplay::scene::manage_map_proximity_colliders;
mod camera;
mod character;
mod dragon;
mod pause;
mod player;
mod scene;
mod skill;

pub const MOVE_SPEED: f32 = 8.0;
pub const DASH_SPEED: f32 = 14.0;
pub const JUMP_SPEED: f32 = 6.0;
pub const MOUSE_SENSITIVITY: f32 = 0.002;
pub const PLAYER_HEIGHT: f32 = 10.0;
pub(crate) const INITIAL_PITCH: f32 = -0.25;
pub const CAMERA_LOCAL_OFFSET: Vec3 = Vec3::new(0.0, 4.0, 10.0);
/// Horizontal orbit distance derived from the default camera offset.
pub const CAMERA_HORIZONTAL_DIST: f32 = CAMERA_LOCAL_OFFSET.z;
/// Base camera height above the player pivot at neutral pitch.
pub const CAMERA_HEIGHT_BASE: f32 = CAMERA_LOCAL_OFFSET.y;
/// Minimum allowed pitch (radians) - looking down limit.
pub const PITCH_MIN: f32 = -0.9;
/// Maximum allowed pitch (radians) - looking up limit.
pub const PITCH_MAX: f32 = 0.9;
const SKY_PMREM_EXR: &str = "sky/belfast_sunset_puresky_4k.exr";
const SKY_DOME_ROTATION: Vec3 = Vec3::new(
    std::f32::consts::FRAC_PI_6,
    std::f32::consts::FRAC_PI_6,
    -std::f32::consts::FRAC_PI_3,
);
const MAP_GLB: &str = "3d/map/mainMap.glb";
const MAP_COL_GLB: &str = "3d/map/mainMap_col.glb";
const DRAGON_GLTF: &str = "dragon/Dragon_Baked_Actions.glb";
const PLAYER_GLB: &str = "player/player.glb";

pub struct GameplayPlugin;

#[derive(Component)]
pub struct LodMeshes {
    pub high: Handle<Mesh>,
    pub low: Handle<Mesh>,
}

#[derive(Resource, Clone)]
pub struct PlayerAnimations {
    pub graph: AnimationGraphHandle,
    pub node: AnimationNodeIndex,
}

#[derive(Component)]
pub struct PlayerAnimPlayer(pub Entity);

impl Plugin for GameplayPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            .init_resource::<PauseMenuState>()
            .init_state::<player::skill::PlayerSkillBind>()
            .add_systems(
                OnEnter(AppState::InGame),
                (
                    scene::setup_game,
                    pause::setup_pause_menu.after(scene::setup_game),
                ),
            )
            .add_systems(
                Update,
                (
                    pause::toggle_pause_menu,
                    pause::pause_menu_buttons,
                    dragon::start_dragon_animation,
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
                    player::player_walk_animation.run_if(in_state(AppState::InGame)),
                ),
            )
            .add_systems(
                PostUpdate,
                camera::update_camera_pitch.run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                FixedUpdate,
                manage_map_proximity_colliders
                    .run_if(in_state(AppState::InGame))
                    .before(PhysicsSystems::StepSimulation),
            )
            .add_systems(Update, skill::decrease_cooltimes)
            .add_systems(OnExit(AppState::InGame), pause::cleanup_gameplay);
    }
}

#[derive(Component)]
pub(crate) struct GameplayEntity;

#[derive(Component)]
pub struct Player;

#[derive(Component)]
pub struct LocalPlayer;

#[derive(Component)]
pub struct ThirdPersonCamera;

#[derive(Component)]
struct Dragon;

#[derive(Component)]
pub struct LookAngles {
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Resource, Clone)]
struct DragonAnimations {
    graph: AnimationGraphHandle,
    node: AnimationNodeIndex,
}

#[derive(Resource, Default)]
pub struct PauseMenuState {
    pub open: bool,
}

#[derive(Component)]
struct PauseMenuRoot;

#[derive(Component)]
struct PauseQuitButton;

#[derive(Component)]
struct PauseHomeButton;