//! クエスト目的地への誘導光（原神風ゴールデンナビ）。
//!
//! 現在のクエストステップに応じて目的地を決め、エレベーター誘導と
//! 同じグリッドA*（`elevator::find_guide_path`）で歩行経路を計算し、
//! 経路に沿って金色の光の粒（モート）を流す。さらに経路全体に
//! うっすらと光の帯（リボン）を敷き、目的地までのルートを常時表示する。
//!
//! * 経路計算はプレイヤーが `QUEST_GUIDE_REPATH_DISTANCE` 以上動いた時、
//!   または目的地・ステップが変わった時だけ行う（毎フレームは走らない）。
//! * A* の折れ線は Chaikin で滑らかにし、各セグメントを壁・地面
//!   プローブで検証してから採用する（検証失敗時は生の折れ線に戻す）。
//! * クエストステップ0「歩き回る」や経路が見つからない場合は非表示。

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::gameplay::fx::particles::{FxAssets, guide_streak_image};
use crate::gameplay::player::ground_stick::is_player_walkable_surface;
use crate::gameplay::ray_debug;
use crate::menu::hud::quest::current_quest_step;

use super::breakable::BreakableBarrel;
use super::dragon::crystal::{ArenaCenter, BreakableCrystal};
use super::elevator::{
    ElevatorGuidePath, ElevatorPhase, ElevatorState, GuideGroundProbe, find_guide_path,
    guide_mote_envelope, guide_mote_mesh, guide_mote_position, guide_rand, probe_guide_ground,
};
use super::quest::QuestState;
use super::{Dragon, GameplayEntity, PLAYER_COLLIDER_HALF_HEIGHT, PauseMenuState, Player};

// ============================================================================
// 定数（調整パラメータはここに集約）
// ============================================================================

/// モート同士の目標間隔[m]。粒同士が少し重なり合う「光の粒の道」にする。
pub const QUEST_GUIDE_MOTE_SPACING: f32 = 0.8;
/// モートの最大数。
pub const QUEST_GUIDE_MOTE_MAX_COUNT: usize = 170;
/// モート進行速度[m/s]。
pub const QUEST_GUIDE_MOTE_SPEED: f32 = 1.6;
/// モートのクアッド一辺サイズの範囲[m]。
pub const QUEST_GUIDE_MOTE_SIZE_MIN: f32 = 0.16;
pub const QUEST_GUIDE_MOTE_SIZE_MAX: f32 = 0.32;
/// 尻尾（残像ゴースト）を持つモートの割合（0.0-1.0）。
pub const QUEST_GUIDE_MOTE_TRAIL_CHANCE: f32 = 0.12;
/// ゴーストがモートの後ろを追うラグ[m]。
pub const QUEST_GUIDE_MOTE_TRAIL_LAGS: [f32; 2] = [0.3, 0.6];
/// モートの進行方向スケール（長さ・太さの比率）。
pub const QUEST_GUIDE_MOTE_STREAK_LEN: f32 = 1.0;
pub const QUEST_GUIDE_MOTE_STREAK_WIDTH: f32 = 1.0;
/// フェードイン/アウト距離は `guide_mote_envelope`（エレベーター誘導と共通）
/// の定数をそのまま使う。
/// 経路を再計算するプレイヤーの移動量[m]。
pub const QUEST_GUIDE_REPATH_DISTANCE: f32 = 1.5;
/// 目的地がこの距離[m]以上動いたら経路を再計算する（ドラゴン追従用）。
pub const QUEST_GUIDE_TARGET_MOVE_DISTANCE: f32 = 2.0;
/// 移動由来の再計算を許可する最小間隔[s]。
/// プレイヤー走行中（約0.4s/1.5m）やドラゴン追従で毎フレームA*が
/// 走らないよう、時間でもスロットルする。
pub const QUEST_GUIDE_REPATH_INTERVAL_PLAYER: f32 = 0.5;
pub const QUEST_GUIDE_REPATH_INTERVAL_TARGET: f32 = 0.75;
/// 壁判定レイの腰の高さ（エレベーター誘導と同じ考え方）。
const QUEST_GUIDE_WALL_RAY_HEIGHT: f32 = 0.9;
/// 光の帯（リボン）のストランド数。
/// 「完全につながった1本の帯」ではなく、微妙に違う薄い曲線を
/// 数枚重ねて、粒の流れに沿った曖昧な光の道に見せる。
const QUEST_GUIDE_RIBBON_STRANDS: usize = 5;
/// リボン中央の高さ[m]（経路点＝地面からのオフセット）。誘導モート
/// （地面 + GUIDE_MOTE_HEIGHT=0.9）とほぼ同じ高さに浮かせ、
/// 床に接して見えないようにする。
const QUEST_GUIDE_RIBBON_HEIGHT: f32 = 0.9;
/// ストランドごとの高さの刻み[m]。中央ストランドを基準に上下へ散らす。
const QUEST_GUIDE_RIBBON_HEIGHT_STEP: f32 = 0.07;
/// 各ストランドの半幅[m]。従来の 0.38 から大幅に細くして「薄い線」にする。
const QUEST_GUIDE_RIBBON_HALF_WIDTH: f32 = 0.11;
/// ストランドごとの横揺れ振幅[m]。互いに位相をずらして
/// うねりの位相が少しずつ違う「別々の曲線」に見せる。
const QUEST_GUIDE_RIBBON_LATERAL_AMP: f32 = 0.22;
/// 横揺れの空間周波数（経路全長に対する山の数）。
const QUEST_GUIDE_RIBBON_LATERAL_FREQ: f32 = 5.0;
/// ストランドごとの縦揺れ振幅[m]。
const QUEST_GUIDE_RIBBON_VERT_AMP: f32 = 0.045;
/// 縦揺れの空間周波数。
const QUEST_GUIDE_RIBBON_VERT_FREQ: f32 = 8.0;
/// リボンを地面からさらに浮かせる量[m]（z-fighting 防止の保険）。
const QUEST_GUIDE_RIBBON_LIFT: f32 = 0.03;
/// リボン1枚あたりの不透明度（unlit の base_color alpha）。
/// 複数枚重なるので1枚はかなり薄くする。
const QUEST_GUIDE_RIBBON_ALPHA: f32 = 0.07;
/// Chaikin スムージングの反復回数。1回で十分な丸みが出る。
const QUEST_GUIDE_SMOOTH_ITERATIONS: usize = 1;

// ============================================================================
// コンポーネント / リソース
// ============================================================================

/// クエスト誘導の共有状態。モート用メッシュ・マテリアル・経路を保持する。
#[derive(Resource, Default)]
pub struct QuestGuideState {
    /// モート用の単位クアッドメッシュ。
    mesh: Option<Handle<Mesh>>,
    /// ソフト円形テクスチャ。
    texture: Option<Handle<Image>>,
    /// モート用マテリアル。[0]=コア, [1]=メイン, [2]=グロー, [3]=ゴースト。
    materials: Vec<Handle<StandardMaterial>>,
    /// 光の帯（リボン）エンティティ群。経路再計算のたびに作り直す。
    /// 複数ストランドを重ねて「薄い曲線の集まり」に見せる。
    ribbons: Vec<Entity>,
    ribbon_materials: Vec<Handle<StandardMaterial>>,
    /// モートが進む経路（累積距離付きポリライン）。
    path: ElevatorGuidePath,
    /// パーティクルプールを再生成するたびに増えるシード。
    spawn_serial: u32,
}

/// 毎フレーム解決した「現在のクエストステップと誘導目的地」。
/// `resolve_quest_guide_target` が書き、`update_quest_guide` が読む。
/// システムの引数上限（16）を超えないよう、エンティティ走査と
/// 経路計算を2システムに分離するための中継リソース。
#[derive(Resource, Default)]
pub struct QuestGuideTarget {
    /// 現在のクエストステップ（全完了・プレイヤー不在なら None）。
    pub step: Option<usize>,
    /// 誘導目的地 `(座標, ゴール面の基準高さ)`。None なら誘導しない。
    pub goal: Option<(Vec3, f32)>,
}

/// 誘導モート（光の粒）。経路に沿ってプレイヤー側から
/// 目的地方向へ流れていく。
#[derive(Component)]
pub struct QuestGuideParticle {
    /// 経路に沿った進行距離[m]。0=プレイヤー側、path.length=目的地側。
    pub distance: f32,
    /// 進行速度[m/s]。
    pub speed: f32,
    /// クアッド一辺の基本サイズ[m]。
    pub size: f32,
    /// ゆらぎ・またたき・回転の位相シード（0.0-1.0）。
    pub seed: f32,
    /// 個別のまたたき速度[rad/s]。
    pub flicker_speed: f32,
    /// ビルボードのロール速度[rad/s]。
    pub roll_speed: f32,
}

/// モートの後ろを追う薄い光の残像クアッド。
#[derive(Component)]
pub struct QuestGuideMoteGhost {
    pub mote: Entity,
    pub lag: f32,
}

/// 光の帯（リボン）メッシュのルート。経路全体に敷く淡い金色の帯。
#[derive(Component)]
pub struct QuestGuideRibbon;

// ============================================================================
// 目的地解決
// ============================================================================

/// クエストステップとワールド状態から現在の誘導目的地を決める。
/// 戻り値は `(目的地座標, ゴール面の基準高さ)`。
///
/// * ステップ0「歩き回る」→ None（固定の目的地が無い）
/// * ステップ1「木箱を壊す」→ 最も近い未破壊の木箱
/// * ステップ2「ドラゴンのもとへ向かう」→ エレベーター到着後のみ闘技場
///   （到着前はエレベーター誘導が担当するため None）
/// * ステップ3「ドラゴンと戦う」→ ドラゴン（未出現なら闘技場中心）
/// * ステップ4「紫のクリスタルを壊す」→ 最も近い未破壊のクリスタル
///   （未出現ならドラゴン/闘技場中心）
pub(crate) fn quest_guide_target(
    step: usize,
    player_pos: Vec3,
    elevator: &ElevatorState,
    barrels: &[(Vec3, bool)],
    dragons: &[Vec3],
    crystals: &[(Vec3, bool)],
    arena_center: Vec3,
) -> Option<(Vec3, f32)> {
    let nearest = |items: &[(Vec3, bool)]| -> Option<Vec3> {
        items
            .iter()
            .filter(|(_, broken)| !*broken)
            .map(|(pos, _)| *pos)
            .min_by(|a, b| {
                let da = Vec2::new(a.x - player_pos.x, a.z - player_pos.z).length_squared();
                let db = Vec2::new(b.x - player_pos.x, b.z - player_pos.z).length_squared();
                da.total_cmp(&db)
            })
    };
    match step {
        // 歩き回る：行き先がないので誘導しない。
        0 => None,
        1 => nearest(barrels).map(|pos| (pos, pos.y)),
        2 => {
            // エレベーター到着前はエレベーター誘導に任せる。
            if elevator.phase != Some(ElevatorPhase::Arrived) {
                return None;
            }
            let pos = elevator.destination.unwrap_or(arena_center + Vec3::Y);
            Some((pos, pos.y))
        }
        3 => {
            // ドラゴンが空を飛んでいる間もあるため、ゴール面の基準高さは
            // 闘技場の床（ArenaCenter）を使う。XZ だけが誘導対象。
            let pos = dragons.first().copied().unwrap_or(arena_center + Vec3::Y);
            Some((pos, arena_center.y))
        }
        4 => {
            if let Some(pos) = nearest(crystals) {
                Some((pos, pos.y))
            } else {
                let pos = dragons.first().copied().unwrap_or(arena_center + Vec3::Y);
                Some((pos, arena_center.y))
            }
        }
        _ => None,
    }
}

// ============================================================================
// 経路スムージング（Chaikin + 安全性検証）
// ============================================================================

/// A* の折れ線を Chaikin で滑らかにする。
/// 生成した各点の高さは地面プローブで取り直し、全セグメントを
/// 壁プローブ＋地面プローブで検証する。1つでも通れなければ
/// スムージングを諦めて生の折れ線を返す（壁の中を通る曲線を防ぐ）。
fn smooth_guide_path(
    raw: &[Vec3],
    ground_probe: &dyn Fn(f32, f32, f32) -> GuideGroundProbe,
    wall_probe: &dyn Fn(Vec3, Vec3) -> bool,
) -> Vec<Vec3> {
    if raw.len() < 3 {
        return raw.to_vec();
    }

    // Chaikin: 各セグメントを 1/4・3/4 の2点に分割する。
    let mut smoothed: Vec<Vec3> = Vec::with_capacity(raw.len() * 2);
    smoothed.push(raw[0]);
    for pair in raw.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        smoothed.push(a.lerp(b, 0.25));
        smoothed.push(a.lerp(b, 0.75));
    }
    smoothed.push(*raw.last().unwrap());

    for _ in 0..QUEST_GUIDE_SMOOTH_ITERATIONS.saturating_sub(1) {
        let mut next: Vec<Vec3> = Vec::with_capacity(smoothed.len() * 2);
        next.push(smoothed[0]);
        for pair in smoothed.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            next.push(a.lerp(b, 0.25));
            next.push(a.lerp(b, 0.75));
        }
        next.push(*smoothed.last().unwrap());
        smoothed = next;
    }

    // 各点の高さを「直前の採用点の高さ」基準で地面へスナップし直す。
    // Miss/Blocked が出た時点でスムージング失敗とする。
    let mut result: Vec<Vec3> = Vec::with_capacity(smoothed.len());
    let mut baseline_y = raw[0].y;
    for p in &smoothed {
        match ground_probe(p.x, p.z, baseline_y) {
            GuideGroundProbe::Surface(y) => {
                result.push(Vec3::new(p.x, y, p.z));
                baseline_y = y;
            }
            _ => return raw.to_vec(),
        }
    }

    // 全セグメントの安全性を検証：腰の高さの水平レイで壁を、
    // 中点の地面プローブで歩行面を確認する。
    for pair in result.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let ray_y = a.y.min(b.y) + QUEST_GUIDE_WALL_RAY_HEIGHT;
        let from = Vec3::new(a.x, ray_y, a.z);
        let to = Vec3::new(b.x, ray_y, b.z);
        if wall_probe(from, to) {
            return raw.to_vec();
        }
        let mid = a.lerp(b, 0.5);
        if !matches!(
            ground_probe(mid.x, mid.z, a.y.min(b.y)),
            GuideGroundProbe::Surface(_)
        ) {
            return raw.to_vec();
        }
    }
    result
}

// ============================================================================
// 光の帯（リボン）メッシュ
// ============================================================================

/// ストランド `strand` / 全 `strands` 本目のリボンの形状パラメータ。
/// 高さ・横揺れ位相・縦揺れ位相をストランドごとにずらし、
/// 「微妙に違う薄い曲線」を決定的に生成する。
fn ribbon_strand_params(strand: usize, strands: usize) -> (f32, f32, f32, f32, f32, f32) {
    let center = (strands.saturating_sub(1)) as f32 * 0.5;
    let i = strand as f32;
    let height = QUEST_GUIDE_RIBBON_HEIGHT + (i - center) * QUEST_GUIDE_RIBBON_HEIGHT_STEP;
    // 位相は黄金比で散らし、ストランド間でうねりが重なりにくくする。
    let lateral_phase = i * 2.399_963;
    let vert_phase = i * std::f32::consts::GOLDEN_RATIO + 0.7;
    let lateral_freq = QUEST_GUIDE_RIBBON_LATERAL_FREQ + i * 0.35;
    let vert_freq = QUEST_GUIDE_RIBBON_VERT_FREQ + i * 0.5;
    (
        height,
        lateral_phase,
        lateral_freq,
        vert_phase,
        vert_freq,
        QUEST_GUIDE_RIBBON_HALF_WIDTH,
    )
}

/// 経路ポリラインに沿った「浮遊する帯」メッシュを生成する。
/// 地面には這わせず、誘導モートと同じ高さ（約0.9m）に浮かべ、
/// ストランドごとに位相の違う緩やかな蛇行を載せる。
/// 上面をカメラへ向ける必要はなく、両面描画のunlitマテリアルで
/// 淡く光らせる。UVのv成分に経路距離を入れておく（将来のスクロール用）。
fn guide_ribbon_mesh(path: &ElevatorGuidePath, strand: usize, strands: usize) -> Mesh {
    let n = path.points.len();
    if n < 2 || path.length <= 0.0 {
        return Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
    }
    let (base_height, lat_phase, lat_freq, vert_phase, vert_freq, half_width) =
        ribbon_strand_params(strand, strands);
    let mut positions = Vec::with_capacity(n * 2);
    let mut normals = Vec::with_capacity(n * 2);
    let mut uvs = Vec::with_capacity(n * 2);
    let mut indices = Vec::with_capacity((n - 1) * 6);
    for (i, &p) in path.points.iter().enumerate() {
        // 前後の点から接線を取り、水平の側方ベクトルを求める。
        let prev = path.points[i.saturating_sub(1)];
        let next = path.points[(i + 1).min(n - 1)];
        let tangent = (next - prev).normalize_or(Vec3::X);
        let side = {
            let s = Vec3::new(-tangent.z, 0.0, tangent.x);
            if s.length_squared() > 1e-4 {
                s.normalize()
            } else {
                Vec3::X
            }
        };
        // 経路距離に対する位相で横揺れ・縦揺れを与える。
        // モートの蛇行よりはるかに穏やかにし、線が暴れないようにする。
        // 高さは経路点（地面スナップ済み）からの「オフセット」として扱い、
        // モート（地面 + GUIDE_MOTE_HEIGHT）と同じ浮き方にする。
        let v = (path.cumulative[i] / path.length) * std::f32::consts::TAU;
        let lateral = (v * lat_freq + lat_phase).sin() * QUEST_GUIDE_RIBBON_LATERAL_AMP;
        let height_offset = base_height
            + (v * vert_freq + vert_phase).sin() * QUEST_GUIDE_RIBBON_VERT_AMP
            + QUEST_GUIDE_RIBBON_LIFT;
        let center = p + side * lateral;
        positions.push(center - side * half_width + Vec3::Y * height_offset);
        positions.push(center + side * half_width + Vec3::Y * height_offset);
        normals.push(Vec3::Y);
        normals.push(Vec3::Y);
        let uv_v = path.cumulative[i] / path.length;
        uvs.push([0.0, uv_v]);
        uvs.push([1.0, uv_v]);
        if i + 1 < n {
            let base = (i * 2) as u32;
            indices.extend_from_slice(&[base, base + 1, base + 2, base + 1, base + 3, base + 2]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

// ============================================================================
// メイン更新システム
// ============================================================================

/// 現在のクエストステップと誘導目的地を `QuestGuideTarget` に書き出す。
/// エンティティ走査だけを行い、重い経路計算（A*）は行わない。
pub fn resolve_quest_guide_target(
    quest: Res<QuestState>,
    elevator: Res<ElevatorState>,
    arena: Res<ArenaCenter>,
    players: Query<&Transform, With<Player>>,
    barrels: Query<(&Transform, &BreakableBarrel)>,
    dragons: Query<&Transform, With<Dragon>>,
    crystals: Query<(&GlobalTransform, &BreakableCrystal)>,
    mut target: ResMut<QuestGuideTarget>,
) {
    let step = current_quest_step(&quest);
    let player_pos = players.single().map(|t| t.translation).ok();
    target.step = step;
    target.goal = match (step, player_pos) {
        (Some(step), Some(player_pos)) => {
            let barrel_list: Vec<(Vec3, bool)> = barrels
                .iter()
                .map(|(t, b)| (t.translation, b.broken))
                .collect();
            let dragon_list: Vec<Vec3> = dragons.iter().map(|t| t.translation).collect();
            let crystal_list: Vec<(Vec3, bool)> = crystals
                .iter()
                .map(|(gt, c)| (gt.translation(), c.broken))
                .collect();
            quest_guide_target(
                step,
                player_pos,
                &elevator,
                &barrel_list,
                &dragon_list,
                &crystal_list,
                arena.0,
            )
        }
        _ => None,
    };
}

/// クエスト誘導モートを出すかどうか。
/// 「エレベーターまでの道のり」以外では道しるべを出さない要望のため
/// 現在は無効。エレベーター誘導（elevator::update_elevator_guide）が
/// エレベーターまでの経路を担当する。再有効化する場合は true に戻す。
pub const QUEST_GUIDE_ENABLED: bool = false;

/// クエスト目的地への誘導光を更新する。
/// 目的地の決定・経路計算・モートのプール再生成を担当し、
/// 実際の流れアニメーションは `animate_quest_guide_motes` が行う。
pub fn update_quest_guide(
    mut commands: Commands,
    pause_menu: Res<PauseMenuState>,
    target_res: Res<QuestGuideTarget>,
    mut guide: ResMut<QuestGuideState>,
    players: Query<(Entity, &Transform), With<Player>>,
    particles: Query<
        Entity,
        Or<(
            With<QuestGuideParticle>,
            With<QuestGuideMoteGhost>,
            With<QuestGuideRibbon>,
        )>,
    >,
    spatial_query: SpatialQuery,
    names: Query<&Name>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: Option<ResMut<Assets<Image>>>,
    fx_assets: Option<Res<FxAssets>>,
    time: Res<Time>,
    // 最後に経路を計算した (経過時間, プレイヤー位置, ステップ, 目的地)。
    mut last_repath: Local<Option<(f32, Vec3, usize, Vec3)>>,
) {
    if pause_menu.open || !QUEST_GUIDE_ENABLED {
        return;
    }

    // 既存の誘導要素（モート・ゴースト・リボン）を消すヘルパー的処理は
    // 各早期returnで共通なので、まず「出すか」を決める。
    let (Ok((player_entity, player_transform)), Some(step)) = (players.single(), target_res.step)
    else {
        for entity in particles.iter() {
            commands.entity(entity).despawn();
        }
        guide.path.clear();
        guide.ribbons.clear();
        *last_repath = None;
        return;
    };

    let player_position = player_transform.translation;

    // 目的地は resolve_quest_guide_target が毎フレーム解決済み。
    // 無い（歩き回る・エレベーター誘導に委譲中など）なら消す。
    let Some((goal, goal_ref_y)) = target_res.goal else {
        for entity in particles.iter() {
            commands.entity(entity).despawn();
        }
        guide.path.clear();
        guide.ribbons.clear();
        *last_repath = None;
        return;
    };

    // 再計算判定：ステップ変化は即時、プレイヤー移動・目的地移動は
    // それぞれの最小間隔を置いてから。毎フレームA*を走らせない。
    let now = time.elapsed_secs();
    let need_repath = match *last_repath {
        None => true,
        Some((last_time, last_pos, last_step, last_goal)) => {
            if last_step != step {
                true
            } else {
                let player_moved = (last_pos - player_position).length()
                    > QUEST_GUIDE_REPATH_DISTANCE
                    && now - last_time > QUEST_GUIDE_REPATH_INTERVAL_PLAYER;
                let target_moved = (last_goal - goal).length() > QUEST_GUIDE_TARGET_MOVE_DISTANCE
                    && now - last_time > QUEST_GUIDE_REPATH_INTERVAL_TARGET;
                player_moved || target_moved
            }
        }
    };
    if !need_repath {
        return;
    }

    let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
    let ground_probe = |x: f32, z: f32, baseline_y: f32| -> GuideGroundProbe {
        probe_guide_ground(&spatial_query, &names, &filter, x, z, baseline_y)
    };
    // 壁判定：歩行可能な面に当たれば通行不可（エレベーター構造は目的地側
    // なので障害物に数えない。クエスト誘導は地上〜闘技場が対象）。
    let wall_probe = |from: Vec3, to: Vec3| -> bool {
        let delta = to - from;
        let distance = delta.length();
        if distance < 1e-4 {
            return false;
        }
        ray_debug::cast_ray_predicate(
            &spatial_query,
            from,
            Dir3::new(delta / distance).unwrap_or(Dir3::X),
            distance,
            true,
            &filter,
            &|entity| names.get(entity).is_ok_and(is_player_walkable_surface),
        )
        .is_some()
    };

    let player_ground_y = player_position.y - PLAYER_COLLIDER_HALF_HEIGHT;
    // コライダーが一切無い環境（テスト等）では開始点のプローブが Miss に
    // なるため直進パスへフォールバックする。
    let raw_path = match ground_probe(player_position.x, player_position.z, player_ground_y) {
        GuideGroundProbe::Miss => vec![player_position, Vec3::new(goal.x, goal_ref_y, goal.z)],
        _ => find_guide_path(
            &ground_probe,
            &wall_probe,
            player_position,
            player_ground_y,
            goal,
            goal_ref_y,
        )
        .unwrap_or_default(),
    };

    // 既存の誘導要素を消してから再構築する
    // （リボンも particles クエリに含まれるためここで一緒に消える）。
    for entity in particles.iter() {
        commands.entity(entity).despawn();
    }
    guide.ribbons.clear();

    // 経路が見つからない場合は誘導光を出さない（誤誘導しない）。
    if raw_path.len() < 2 {
        guide.path.clear();
        *last_repath = Some((now, player_position, step, goal));
        return;
    }

    // A* の折れ線を Chaikin で滑らかにし、安全性を検証する。
    let path = smooth_guide_path(&raw_path, &ground_probe, &wall_probe);
    guide.path.build(&path);
    if guide.path.length <= 0.0 {
        *last_repath = Some((now, player_position, step, goal));
        return;
    }

    // 光の帯（リボン）を経路に沿って敷く。
    // 1本の帯ではなく、微妙に違う薄い曲線を数枚重ねる。
    if guide.ribbon_materials.is_empty() {
        guide.ribbon_materials = (0..QUEST_GUIDE_RIBBON_STRANDS)
            .map(|i| {
                // ストランドごとにほんの少しだけ明るさを変えて奥行きを出す。
                let jitter = 0.85 + 0.075 * ((i * 37 % 5) as f32);
                materials.add(StandardMaterial {
                    base_color: Color::LinearRgba(LinearRgba::new(
                        2.2 * jitter,
                        1.5 * jitter,
                        0.35 * jitter,
                        QUEST_GUIDE_RIBBON_ALPHA,
                    )),
                    unlit: true,
                    alpha_mode: AlphaMode::Blend,
                    cull_mode: None,
                    ..default()
                })
            })
            .collect();
    }
    let ribbon_materials = guide.ribbon_materials.clone();
    for strand in 0..QUEST_GUIDE_RIBBON_STRANDS {
        let ribbon_mesh = meshes.add(guide_ribbon_mesh(
            &guide.path,
            strand,
            QUEST_GUIDE_RIBBON_STRANDS,
        ));
        guide.ribbons.push(
            commands
                .spawn((
                    GameplayEntity,
                    QuestGuideRibbon,
                    Mesh3d(ribbon_mesh),
                    MeshMaterial3d(ribbon_materials[strand].clone()),
                    Transform::default(),
                ))
                .id(),
        );
    }

    // 共有アセットを初回だけ構築する。
    if guide.mesh.is_none() {
        guide.mesh = Some(meshes.add(guide_mote_mesh()));
    }
    if guide.texture.is_none() {
        guide.texture = fx_assets
            .as_ref()
            .map(|fx| fx.star_particle.clone())
            .or_else(|| {
                images
                    .as_mut()
                    .map(|images| images.add(guide_streak_image()))
            });
    }
    if guide.materials.is_empty() {
        let texture = guide.texture.clone();
        let make = |r: f32, g: f32, b: f32, a: f32| StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(r, g, b, a)),
            base_color_texture: texture.clone(),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        };
        guide.materials = vec![
            materials.add(make(3.4, 3.1, 2.4, 0.9)),
            materials.add(make(2.9, 2.0, 0.45, 0.85)),
            materials.add(make(2.6, 1.2, 0.1, 0.8)),
            materials.add(make(1.5, 0.95, 0.25, 0.45)),
        ];
    }
    let guide_materials = guide.materials.clone();
    let Some(mesh) = guide.mesh.clone() else {
        *last_repath = Some((now, player_position, step, goal));
        return;
    };

    // 経路長に応じた数のモートをプールする。
    let length = guide.path.length;
    let count =
        ((length / QUEST_GUIDE_MOTE_SPACING).ceil() as usize).clamp(4, QUEST_GUIDE_MOTE_MAX_COUNT);
    let mote_spacing = length / count as f32;
    let serial = guide.spawn_serial;
    guide.spawn_serial = serial.wrapping_add(1);
    for i in 0..count {
        let r = |salt: f32| guide_rand(i, serial, salt);
        let mat_roll = r(5.0);
        let mat = if mat_roll < 0.15 {
            0
        } else if mat_roll < 0.6 {
            1
        } else {
            2
        };
        let trail = r(6.0) < QUEST_GUIDE_MOTE_TRAIL_CHANCE;
        let distance = (i as f32 + 0.35 + r(1.0) * 0.3) * mote_spacing;
        let seed = r(4.0);
        let position = guide_mote_position(&guide.path, distance, seed, 0.0)
            .map(|(pos, _)| pos)
            .unwrap_or_default();
        let mote = commands
            .spawn((
                GameplayEntity,
                QuestGuideParticle {
                    distance,
                    speed: QUEST_GUIDE_MOTE_SPEED,
                    size: QUEST_GUIDE_MOTE_SIZE_MIN
                        + r(3.0) * (QUEST_GUIDE_MOTE_SIZE_MAX - QUEST_GUIDE_MOTE_SIZE_MIN),
                    seed,
                    flicker_speed: 3.0 + r(7.0) * 5.0,
                    roll_speed: (r(8.0) - 0.5) * 1.4,
                },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(guide_materials[mat].clone()),
                Transform::from_translation(position),
            ))
            .id();
        if trail {
            for lag in QUEST_GUIDE_MOTE_TRAIL_LAGS {
                commands.spawn((
                    GameplayEntity,
                    QuestGuideMoteGhost { mote, lag },
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(guide_materials[3].clone()),
                    Transform::default(),
                ));
            }
        }
    }
    *last_repath = Some((now, player_position, step, goal));
}

/// 誘導モートを経路に沿って流す。プレイヤー静止中も毎フレーム進行する。
pub fn animate_quest_guide_motes(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    guide: Res<QuestGuideState>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut motes: Query<(&mut QuestGuideParticle, &mut Transform)>,
) {
    if pause_menu.open {
        return;
    }
    let length = guide.path.length;
    if length <= 0.0 {
        return;
    }
    let Some(camera) = cameras.iter().next() else {
        return;
    };
    let cam_rot = camera.rotation();
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    for (mut mote, mut transform) in &mut motes {
        mote.distance = (mote.distance + mote.speed * dt).rem_euclid(length);
        let env = guide_mote_envelope(mote.distance, length);
        let flicker = 1.0 + (t * mote.flicker_speed + mote.seed * 47.0).sin() * 0.12;
        let Some((pos, tangent)) = guide_mote_position(&guide.path, mote.distance, mote.seed, t)
        else {
            transform.scale = Vec3::ZERO;
            continue;
        };
        transform.translation = pos;
        let local = cam_rot.inverse() * tangent;
        let angle = if local.x * local.x + local.y * local.y > 1e-6 {
            local.y.atan2(local.x)
        } else {
            0.0
        };
        transform.rotation = cam_rot
            * Quat::from_rotation_z(angle + (mote.seed - 0.5) * 0.4 + t * mote.roll_speed * 0.2);
        let s = mote.size * env * flicker;
        transform.scale = Vec3::new(
            s * QUEST_GUIDE_MOTE_STREAK_LEN,
            s * QUEST_GUIDE_MOTE_STREAK_WIDTH,
            1.0,
        );
    }
}

/// モートの後ろを追う残像ゴーストを更新する。
pub fn animate_quest_guide_mote_trails(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    guide: Res<QuestGuideState>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    motes: Query<&QuestGuideParticle>,
    mut ghosts: Query<(Entity, &QuestGuideMoteGhost, &mut Transform)>,
) {
    if pause_menu.open {
        return;
    }
    let length = guide.path.length;
    if length <= 0.0 {
        return;
    }
    let Some(camera) = cameras.iter().next() else {
        return;
    };
    let cam_rot = camera.rotation();
    let t = time.elapsed_secs();
    for (entity, ghost, mut transform) in &mut ghosts {
        let Ok(mote) = motes.get(ghost.mote) else {
            commands.entity(entity).despawn();
            continue;
        };
        let d = mote.distance - ghost.lag;
        let env = if d >= 0.0 {
            guide_mote_envelope(d, length)
        } else {
            0.0
        };
        let flicker = 1.0 + (t * mote.flicker_speed + mote.seed * 47.0).sin() * 0.12;
        let pos = if d >= 0.0 {
            guide_mote_position(&guide.path, d, mote.seed, t)
        } else {
            None
        };
        match pos {
            Some((pos, tangent)) if env > 0.001 => {
                transform.translation = pos;
                let local = cam_rot.inverse() * tangent;
                let angle = if local.x * local.x + local.y * local.y > 1e-6 {
                    local.y.atan2(local.x)
                } else {
                    0.0
                };
                transform.rotation = cam_rot
                    * Quat::from_rotation_z(
                        angle + (mote.seed - 0.5) * 0.4 + t * mote.roll_speed * 0.2,
                    );
                let s = mote.size * env * flicker * 0.65;
                transform.scale = Vec3::new(
                    s * QUEST_GUIDE_MOTE_STREAK_LEN,
                    s * QUEST_GUIDE_MOTE_STREAK_WIDTH,
                    1.0,
                );
            }
            _ => transform.scale = Vec3::ZERO,
        }
    }
}

/// InGame を抜ける際に誘導状態をリセットする。
/// エンティティ自体は `cleanup_gameplay`（GameplayEntity 連鎖削除）で消える。
pub fn reset_quest_guide(mut guide: ResMut<QuestGuideState>) {
    *guide = QuestGuideState::default();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_elevator(phase: ElevatorPhase, destination: Option<Vec3>) -> ElevatorState {
        ElevatorState {
            phase: Some(phase),
            destination,
            ..default()
        }
    }

    #[test]
    fn quest_guide_target_step0_has_no_destination() {
        let elevator = flat_elevator(ElevatorPhase::Idle, None);
        let target = quest_guide_target(
            0,
            Vec3::ZERO,
            &elevator,
            &[(Vec3::new(5.0, 0.0, 0.0), false)],
            &[Vec3::new(10.0, 0.0, 0.0)],
            &[(Vec3::new(8.0, 0.0, 0.0), false)],
            Vec3::new(20.0, 0.0, 0.0),
        );
        assert_eq!(target, None);
    }

    #[test]
    fn quest_guide_target_step1_picks_nearest_unbroken_barrel() {
        let elevator = flat_elevator(ElevatorPhase::Idle, None);
        let barrels = [
            (Vec3::new(30.0, 0.0, 0.0), false),
            (Vec3::new(5.0, 0.0, 0.0), false),
            (Vec3::new(2.0, 0.0, 0.0), true), // 破壊済みは除外
        ];
        let target = quest_guide_target(1, Vec3::ZERO, &elevator, &barrels, &[], &[], Vec3::ZERO);
        assert_eq!(target, Some((Vec3::new(5.0, 0.0, 0.0), 0.0)));
    }

    #[test]
    fn quest_guide_target_step1_no_barrels_returns_none() {
        let elevator = flat_elevator(ElevatorPhase::Idle, None);
        let target = quest_guide_target(1, Vec3::ZERO, &elevator, &[], &[], &[], Vec3::ZERO);
        assert_eq!(target, None);
    }

    #[test]
    fn quest_guide_target_step2_waits_for_elevator() {
        // 未到着（Idle）→ None（エレベーター誘導に委譲）。
        let elevator = flat_elevator(ElevatorPhase::Idle, None);
        let target = quest_guide_target(
            2,
            Vec3::ZERO,
            &elevator,
            &[],
            &[],
            &[],
            Vec3::new(0.0, 5.0, 20.0),
        );
        assert_eq!(target, None);

        // 到着済み → エレベーター目的地。
        let arrived = flat_elevator(ElevatorPhase::Arrived, Some(Vec3::new(1.0, 20.0, 2.0)));
        let target = quest_guide_target(
            2,
            Vec3::ZERO,
            &arrived,
            &[],
            &[],
            &[],
            Vec3::new(0.0, 5.0, 20.0),
        );
        assert_eq!(target, Some((Vec3::new(1.0, 20.0, 2.0), 20.0)));
    }

    #[test]
    fn quest_guide_target_step3_prefers_dragon() {
        let elevator = flat_elevator(ElevatorPhase::Arrived, None);
        let dragons = [Vec3::new(7.0, 12.0, 3.0)];
        let target = quest_guide_target(
            3,
            Vec3::ZERO,
            &elevator,
            &[],
            &dragons,
            &[],
            Vec3::new(0.0, 0.0, 20.0),
        );
        // ドラゴンのXZを目指し、高さの基準は闘技場床。
        assert_eq!(target, Some((Vec3::new(7.0, 12.0, 3.0), 0.0)));
    }

    #[test]
    fn quest_guide_target_step4_prefers_nearest_crystal() {
        let elevator = flat_elevator(ElevatorPhase::Arrived, None);
        let crystals = [
            (Vec3::new(50.0, 0.0, 0.0), false),
            (Vec3::new(4.0, 0.0, 0.0), false),
            (Vec3::new(1.0, 0.0, 0.0), true),
        ];
        let dragons = [Vec3::new(9.0, 0.0, 9.0)];
        let target = quest_guide_target(
            4,
            Vec3::ZERO,
            &elevator,
            &[],
            &dragons,
            &crystals,
            Vec3::ZERO,
        );
        assert_eq!(target, Some((Vec3::new(4.0, 0.0, 0.0), 0.0)));
    }

    #[test]
    fn smooth_guide_path_returns_raw_when_too_short() {
        let raw = vec![Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)];
        let out = smooth_guide_path(&raw, &|_, _, _| GuideGroundProbe::Surface(0.0), &|_, _| {
            false
        });
        assert_eq!(out, raw);
    }

    #[test]
    fn smooth_guide_path_falls_back_on_wall() {
        // 全コーナーを直線化する経路。壁プローブが常に「壁あり」を返すと
        // スムージングは破棄されて生の折れ線が返る。
        let raw = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 4.0),
            Vec3::new(8.0, 0.0, 4.0),
        ];
        let out = smooth_guide_path(&raw, &|_, _, _| GuideGroundProbe::Surface(0.0), &|_, _| {
            true
        });
        assert_eq!(out, raw);
    }

    #[test]
    fn smooth_guide_path_smooths_on_open_ground() {
        let raw = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 4.0),
            Vec3::new(8.0, 0.0, 4.0),
        ];
        let out = smooth_guide_path(&raw, &|_, _, _| GuideGroundProbe::Surface(0.0), &|_, _| {
            false
        });
        // Chaikin で点が増え、両端は保持される。
        assert!(out.len() > raw.len());
        assert_eq!(out.first(), raw.first());
        assert_eq!(out.last(), raw.last());
    }
}
