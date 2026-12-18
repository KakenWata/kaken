use bevy::prelude::*;

use crate::gameplay::constants::PLAYER_COLLIDER_HALF_HEIGHT;

pub(crate) const ELEVATOR_START_VISUAL: &str = "elevator";
pub(crate) const ELEVATOR_END_VISUAL: &str = "goal";
pub(crate) const ELEVATOR_PLATFORM_COLLIDER: &str = "elevator";

pub(crate) const ELEVATOR_SPEED: f32 = 2.0;
pub(crate) const HEIGHT_OFFSET: f32 = 20.0;
pub(crate) const ARRIVAL_DISTANCE: f32 = 0.25;
/// 誘導経路の標本化間隔[m]（フォールバック直進パス用）。
pub(crate) const GUIDE_PARTICLE_SPACING: f32 = 1.4;
pub(crate) const GUIDE_PARTICLE_MAX_COUNT: usize = 96;
/// モート（光の粒）の最大数。経路長に応じてこの範囲で増減する。
pub(crate) const GUIDE_MOTE_MAX_COUNT: usize = 170;
/// モート同士の目標間隔[m]。経路長をこの間隔で割った数だけ粒子を出す。
/// 参照画（miti.jpe）のように、粒同士が少しずつ重なり合う
/// 「光の粒が連なる道」に見せるため、粒サイズより狭めに取る。
pub(crate) const GUIDE_MOTE_SPACING: f32 = 0.5;
/// 経路をモート移動用に細分化する間隔[m]。
pub(crate) const GUIDE_PATH_SAMPLE_STEP: f32 = 0.4;
/// モートが地面から浮かせる基準高さ[m]。
pub(crate) const GUIDE_MOTE_HEIGHT: f32 = 0.9;
/// 出発側・到着側のフェードイン/アウト距離[m]。
pub(crate) const GUIDE_MOTE_FADE_IN: f32 = 3.0;
pub(crate) const GUIDE_MOTE_FADE_OUT: f32 = 4.5;
/// 進行方向に直交する蛇行の振幅[m]。
/// 大きすぎると粒子が経路から外れて「バラバラの針」に見えるため、
/// 経路に沿った帯状の流れを保てる範囲に抑える。
pub(crate) const GUIDE_MOTE_MEANDER: f32 = 0.3;
/// 上下の浮遊振幅[m]。
pub(crate) const GUIDE_MOTE_VERT_AMP: f32 = 0.16;
/// モート進行速度[m/s]。
/// 全モートを同一速度にして相対位置を固定する。
/// 速度に個体差を持たせると時間とともに間隔が開き、
/// 光の帯が途切れて「散らばった針」に見えてしまう。
pub(crate) const GUIDE_MOTE_SPEED: f32 = 1.6;
/// モートのクアッド一辺サイズの範囲[m]。
/// 細い針に見えないよう、ある程度大きめの光の塊にする。
pub(crate) const GUIDE_MOTE_SIZE_MIN: f32 = 0.28;
pub(crate) const GUIDE_MOTE_SIZE_MAX: f32 = 0.55;
/// 尻尾（残像ゴースト）を持つモートの割合（0.0-1.0）。
pub(crate) const GUIDE_MOTE_TRAIL_CHANCE: f32 = 0.55;
/// ゴーストがモートの後ろを追うラグ[m]。
pub(crate) const GUIDE_MOTE_TRAIL_LAGS: [f32; 2] = [0.45, 0.9];
/// 光の粒の長さ倍率（モート基本サイズに対する進行方向スケール）。
/// 参照画のような「丸い光の粒が連なる」見た目にするため、
/// 進行方向への伸長はごく僅かに留める。
pub(crate) const GUIDE_MOTE_STREAK_LEN: f32 = 1.3;
/// 光の粒の太さ倍率（進行方向に直交するスケール）。
pub(crate) const GUIDE_MOTE_STREAK_WIDTH: f32 = 1.0;
pub(crate) const GUIDE_DISMISS_DISTANCE: f32 = 2.8;
/// ガイド粒子の地面プローブ上端。基準地面高さからこの高さにレイ原点を置き、
/// それより上の屋根・オーバーハングには当たらないようにする。
pub(crate) const GUIDE_PROBE_UP: f32 = 1.2;
/// プローブ下端までの深さ。崖下の地面も拾えるよう深めに取る。
pub(crate) const GUIDE_PROBE_DOWN: f32 = 8.0;
/// 「段差を超える」とみなす基準地面からの最大上昇。プレイヤーの
/// ステップアップ上限（0.6m）に余裕を持たせた値。
pub(crate) const GUIDE_STEP_OVER_MAX_RISE: f32 = 0.7;
/// 経路グリッドの1辺の長さ[m]。小さいほど正確だが探索コストが増える。
pub(crate) const GUIDE_GRID_CELL: f32 = 2.0;
/// プレイヤー⇔エレベーターの外接矩形に足す探索余白[m]。
pub(crate) const GUIDE_GRID_MARGIN: f32 = 10.0;
/// 隣接セルへ「降りて」移れる高さ差の上限[m]。
/// 登りは GUIDE_STEP_OVER_MAX_RISE（プローブ側で強制）、
/// 降りは歩いて降りられる段差に留めて崖回りを防ぐ。
pub(crate) const GUIDE_MAX_STEP_DOWN: f32 = 3.0;
/// 障害物判定レイの腰の高さ。段差上限より少し上に取り、
/// ステップアップ可能な段差の側面を「壁」と誤判定しないようにする。
pub(crate) const GUIDE_WALL_RAY_HEIGHT: f32 = 0.9;
/// 1セルに記録する高さ面ラベルの上限（橋・地下道など多層構造の近似打ち切り）。
pub(crate) const GUIDE_MAX_LEVELS_PER_CELL: usize = 4;
/// 同一セル内で「同じ面」とみなす高さの差[m]。
pub(crate) const GUIDE_LEVEL_MERGE_EPS: f32 = 0.4;
/// エレベーター周辺で「到着」とみなす水平半径[m]。
pub(crate) const GUIDE_GOAL_RADIUS: f32 = 3.5;
/// ゴール面の高さ許容差。エレベーター基準高さからの上下[m]。
pub(crate) const GUIDE_GOAL_HEIGHT_TOLERANCE: f32 = 2.0;
/// 経路を再計算するプレイヤーの移動量[m]。これ未満なら粒子は据え置き。
pub(crate) const GUIDE_REPATH_DISTANCE: f32 = 1.5;
/// A* の展開回数上限（安全弁。超えたら経路なし扱い）。
pub(crate) const GUIDE_MAX_EXPANSIONS: usize = 6000;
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
    /// モート用の単位クアッドメッシュ。
    pub(crate) mesh: Option<Handle<Mesh>>,
    /// ソフト円形テクスチャ。FxAssets があればそれを使い、
    /// 無い環境（テスト等）では自前で生成して保持する。
    pub(crate) texture: Option<Handle<Image>>,
    /// モート用マテリアル。[0]=コア, [1]=メイン, [2]=グロー, [3]=ゴースト。
    pub(crate) materials: Vec<Handle<StandardMaterial>>,
    /// モートが進む経路（累積距離付きポリライン）。
    pub(crate) path: ElevatorGuidePath,
    /// パーティクルプールを再生成するたびに増えるシード。
    pub(crate) spawn_serial: u32,
}

/// モートが進む経路。ポリラインを等間隔に細分化し、
/// 累積距離で任意位置を高速にサンプルできるようにする。
/// ナビゲーション計算（A*）とは分離し、描画・移動ロジックは
/// このサンプルAPIだけを見ればよい構造にしてある。
#[derive(Default)]
pub(crate) struct ElevatorGuidePath {
    /// 細分化した経路点。
    pub(crate) points: Vec<Vec3>,
    /// 各点までの経路に沿った累積距離[m]。
    pub(crate) cumulative: Vec<f32>,
    /// 経路全長[m]。
    pub(crate) length: f32,
}

#[derive(Resource, Default)]
pub struct ElevatorDestinationGuideState {
    pub(crate) created: bool,
    pub(crate) mesh: Option<Handle<Mesh>>,
    pub(crate) material: Option<Handle<StandardMaterial>>,
    /// 光の柱（ビーム）用のメッシュとマテリアル。
    pub(crate) beam_mesh: Option<Handle<Mesh>>,
    pub(crate) beam_material: Option<Handle<StandardMaterial>>,
}

/// 誘導モート（光の粒）。経路に沿ってプレイヤー側から
/// エレベーター側へ実際に流れていく。個体ごとに速度・サイズ・
/// ゆらぎ位相・またたき速度が異なり、機械的な均一さを避ける。
#[derive(Component)]
pub(crate) struct ElevatorGuideParticle {
    /// 経路に沿った進行距離[m]。0=プレイヤー側、path.length=エレベーター側。
    pub(crate) distance: f32,
    /// 進行速度[m/s]。
    pub(crate) speed: f32,
    /// クアッド一辺の基本サイズ[m]。
    pub(crate) size: f32,
    /// ゆらぎ・またたき・回転の位相シード（0.0-1.0）。
    pub(crate) seed: f32,
    /// 個別のまたたき速度[rad/s]。
    pub(crate) flicker_speed: f32,
    /// ビルボードのロール速度[rad/s]。
    pub(crate) roll_speed: f32,
}

/// モートの後ろを追う薄い光の残像クアッド。
/// `mote` の進行距離から `lag`[m] だけ遅れた位置に表示する。
#[derive(Component)]
pub(crate) struct ElevatorGuideMoteGhost {
    pub(crate) mote: Entity,
    pub(crate) lag: f32,
}

#[derive(Component)]
pub(crate) struct ElevatorDestinationParticle {
    pub(crate) base_position: Vec3,
    pub(crate) phase: f32,
    /// true = 目的地の光の柱、false = 柱の頂上で脈打つ球。
    pub(crate) beam: bool,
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
