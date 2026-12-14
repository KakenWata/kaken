use bevy::prelude::*;

use crate::gameplay::constants::PLAYER_COLLIDER_HALF_HEIGHT;

pub(crate) const ELEVATOR_START_VISUAL: &str = "elevator";
pub(crate) const ELEVATOR_END_VISUAL: &str = "goal";
pub(crate) const ELEVATOR_PLATFORM_COLLIDER: &str = "elevator";

pub(crate) const ELEVATOR_SPEED: f32 = 2.0;
pub(crate) const HEIGHT_OFFSET: f32 = 20.0;
pub(crate) const ARRIVAL_DISTANCE: f32 = 0.25;
pub(crate) const GUIDE_PARTICLE_SPACING: f32 = 5.0;
pub(crate) const GUIDE_PARTICLE_MAX_COUNT: usize = 48;
pub(crate) const GUIDE_PARTICLE_RADIUS: f32 = 0.14;
pub(crate) const GUIDE_PARTICLE_GROUND_OFFSET: f32 = 0.65;
pub(crate) const GUIDE_DISMISS_DISTANCE: f32 = 2.8;
/// ガイド粒子の地面プローブ上端。基準地面高さからこの高さにレイ原点を置き、
/// それより上の屋根・オーバーハングには当たらないようにする。
pub(crate) const GUIDE_PROBE_UP: f32 = 1.2;
/// プローブ下端までの深さ。崖下の地面も拾えるよう深めに取る。
pub(crate) const GUIDE_PROBE_DOWN: f32 = 8.0;
/// 「段差を超える」とみなす基準地面からの最大上昇。プレイヤーの
/// ステップアップ上限（0.6m）に余裕を持たせた値。
pub(crate) const GUIDE_STEP_OVER_MAX_RISE: f32 = 0.7;
/// 障害物をよける際の横オフセット量（経路垂直方向、正負で左右）。
pub(crate) const GUIDE_AVOID_OFFSETS: [f32; 4] = [1.5, -1.5, 3.0, -3.0];
// GLBエレベーターコライダーの最上部頂点はローカルY=1.0で、Yスケールは
// 0.101197585のため、乗り場の天面はトランスポート原点から約0.1012m上にある。
// コライダーの下部スカート/シャフト形状とは分けて扱う。
pub(crate) const PLATFORM_TOP_OFFSET: f32 = 0.101197585;
pub(crate) const PLATFORM_RADIUS: f32 = 2.0;
pub(crate) const PLAYER_HALF_EXTENT: f32 = 0.3;
pub(crate) const PLAYER_HALF_HEIGHT: f32 = PLAYER_COLLIDER_HALF_HEIGHT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevatorPhase {
    Idle,
    Moving,
    Arrived,
}

#[derive(Resource, Default)]
pub struct ElevatorState {
    pub start: Option<Vec3>,
    pub destination: Option<Vec3>,
    pub platform: Option<Entity>,
    pub phase: Option<ElevatorPhase>,
    pub(crate) rider: Option<Entity>,
    pub(crate) last_platform_position: Option<Vec3>,
    pub(crate) init_complete: bool,
    pub(crate) missing_nodes_logged: bool,
    pub(crate) colliders_logged: bool,
    pub(crate) moving_log_timer: f32,
}

#[derive(Resource, Default)]
pub struct ElevatorGuideState {
    pub(crate) created: bool,
    pub(crate) dismissed: bool,
    pub(crate) mesh: Option<Handle<Mesh>>,
    pub(crate) material: Option<Handle<StandardMaterial>>,
}

#[derive(Resource, Default)]
pub struct ElevatorDestinationGuideState {
    pub(crate) created: bool,
    pub(crate) mesh: Option<Handle<Mesh>>,
    pub(crate) material: Option<Handle<StandardMaterial>>,
}

#[derive(Component)]
pub(crate) struct ElevatorGuideParticle;

#[derive(Component)]
pub(crate) struct ElevatorDestinationParticle {
    pub(crate) base_position: Vec3,
    pub(crate) phase: f32,
}

#[derive(Component)]
pub struct ElevatorTransport;

/// 移動プラットフォームに付け替えられたGLBコライダーメッシュを示す。
#[derive(Component)]
pub(crate) struct ElevatorPlatformCollider;

pub fn reset_elevator(
    mut state: ResMut<ElevatorState>,
    guide: Option<ResMut<ElevatorGuideState>>,
    dest_guide: Option<ResMut<ElevatorDestinationGuideState>>,
) {
    *state = ElevatorState::default();
    if let Some(mut guide) = guide {
        *guide = ElevatorGuideState::default();
    }
    if let Some(mut dest_guide) = dest_guide {
        *dest_guide = ElevatorDestinationGuideState::default();
    }
}
