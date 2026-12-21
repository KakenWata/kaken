use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::gameplay::fx::particles::{FxAssets, guide_streak_image};
use crate::gameplay::player::ground_stick::is_player_walkable_surface;
use crate::gameplay::quest::QuestState;
use crate::gameplay::ray_debug;
use crate::gameplay::{GameplayEntity, MIN_GROUND_NORMAL_Y, PauseMenuState, Player};
use crate::menu::hud::quest::quest_allows_elevator;

use super::state::*;

/// ガイド粒子1点分の地面プローブ結果。
pub(crate) enum GuideGroundProbe {
    /// コライダーに一切当たらなかった（地面なし・テスト環境など）。
    Miss,
    /// 歩行可能な面が見つからなかった、または段差上限を超える天面だった。
    Blocked,
    /// 採用できる歩行面の高さ。
    Surface(f32),
}

/// 指定XZの列について、基準地面高さ `baseline_y` 付近の歩行可能な面を探す。
///
/// レイは `baseline_y + GUIDE_PROBE_UP` から下向きに飛ばすため、
/// その上にある屋根・オーバーハングの天面には当たらず、
/// 橋や建物の下にある地面を正しく拾える。
pub(crate) fn probe_guide_ground(
    spatial_query: &SpatialQuery,
    names: &Query<&Name>,
    filter: &SpatialQueryFilter,
    x: f32,
    z: f32,
    baseline_y: f32,
) -> GuideGroundProbe {
    let origin = Vec3::new(x, baseline_y + GUIDE_PROBE_UP, z);
    let Some(hit) = ray_debug::cast_ray_predicate(
        spatial_query,
        origin,
        Dir3::NEG_Y,
        GUIDE_PROBE_UP + GUIDE_PROBE_DOWN,
        true,
        filter,
        &|entity| names.get(entity).is_ok_and(is_player_walkable_surface),
    ) else {
        return GuideGroundProbe::Miss;
    };

    // 上向きでない面（壁・下面）は歩行面ではない。
    if hit.normal.y < MIN_GROUND_NORMAL_Y {
        return GuideGroundProbe::Blocked;
    }

    let surface_y = origin.y - hit.distance;
    // 基準地面から登れない高さの天面（ビルの屋根など）は障害物として扱う。
    // 段差上限以内の天面は「超える」対象なのでそのまま採用する。
    if surface_y - baseline_y > GUIDE_STEP_OVER_MAX_RISE {
        return GuideGroundProbe::Blocked;
    }

    GuideGroundProbe::Surface(surface_y)
}

// ============================================================================
// グリッドA*経路探査
// ============================================================================
//
// プレイヤー→エレベーターの誘導経路を、歩行可能な面だけを通る
// ようグリッドA*で求める。各セルは「高さ面ラベル」を持ち、
// 橋・段差・地下道のような多層構造を近似的に扱う。
//
// * 地面プローブ：隣接セルの面を「現在地の高さ」を基準に探すため、
//   段差を登ったり降りたりする経路が自然に選ばれる。
// * 壁プローブ：隣接セル間を腰の高さで結ぶ水平レイが何かに
//   当たればその辺は通行不可（建物・柱・柵などを回り込む）。
// * 地面が見つからないセル（Miss）は通行不可。崖や穴の上は
//   絶対に経路を引かない。

/// A* の優先度付きキュー項目（f が小さいものから取り出す最小ヒープ）。
#[derive(Clone, Copy)]
struct GuideQueueEntry {
    /// f = g + ヒューリスティック。
    f: f32,
    /// スタートからの実コスト。
    g: f32,
    cell: IVec2,
    /// セル内の高さ面ラベルindex。
    level: usize,
}

impl PartialEq for GuideQueueEntry {
    fn eq(&self, other: &Self) -> bool {
        self.f == other.f && self.g == other.g && self.cell == other.cell && self.level == other.level
    }
}
impl Eq for GuideQueueEntry {}
impl PartialOrd for GuideQueueEntry {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for GuideQueueEntry {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // BinaryHeap は最大取り出しなので f/g を反転して最小ヒープにする。
        other
            .f
            .total_cmp(&self.f)
            .then_with(|| other.g.total_cmp(&self.g))
    }
}

/// セル内の1つの高さ面に対応する探索状態。
struct GuideNavLevel {
    /// この面のワールド高さ。
    surface_y: f32,
    /// この面へ至る最小コスト。
    g: f32,
    /// 親ノード（セル＋レベルindex）。スタートは None。
    parent: Option<(IVec2, usize)>,
    /// 確定済み（これより良い経路は来ない）。
    closed: bool,
}

/// グリッド上の1セル。高さの異なる面を別ノードとして保持する。
#[derive(Default)]
struct GuideNavCell {
    levels: Vec<GuideNavLevel>,
}

/// 探索グリッドの範囲定義。
struct GuideNavGrid {
    /// セル(0,0)の最小コーナー（ワールドXZ）。
    min: Vec2,
    /// セル数 (x, y)。y成分はワールドZ方向。
    dims: IVec2,
}

impl GuideNavGrid {
    fn new(start: Vec2, goal: Vec2) -> Self {
        let lo = start.min(goal) - Vec2::splat(GUIDE_GRID_MARGIN);
        let hi = start.max(goal) + Vec2::splat(GUIDE_GRID_MARGIN);
        let min = (lo / GUIDE_GRID_CELL).floor() * GUIDE_GRID_CELL;
        let dims = ((hi - min) / GUIDE_GRID_CELL).ceil().as_ivec2() + IVec2::ONE;
        Self { min, dims }
    }

    fn cell_of(&self, p: Vec2) -> IVec2 {
        ((p - self.min) / GUIDE_GRID_CELL).floor().as_ivec2()
    }

    fn contains(&self, cell: IVec2) -> bool {
        cell.x >= 0 && cell.y >= 0 && cell.x < self.dims.x && cell.y < self.dims.y
    }

    /// セル中心のワールドXZ座標。
    fn center(&self, cell: IVec2) -> Vec2 {
        self.min + (cell.as_vec2() + Vec2::splat(0.5)) * GUIDE_GRID_CELL
    }
}

/// 4近傍の移動方向（x成分=ワールドX、y成分=ワールドZ）。
const GUIDE_NAV_DIRS: [IVec2; 4] = [
    IVec2::new(1, 0),
    IVec2::new(-1, 0),
    IVec2::new(0, 1),
    IVec2::new(0, -1),
];

/// プレイヤー→エレベーターの歩行経路をグリッドA*で求める。
///
/// * `ground_probe(x, z, baseline_y)`：そのXZの、基準高さから見た
///   歩行面を返す（`probe_guide_ground` と同じ契約）。
/// * `wall_probe(from, to)`：腰の高さの水平線分が通行不可なら true。
///
/// 見つかった経路はセル中心を結んだ折れ線（ワールド座標、
/// y は各点の歩行面高さ）。経路が無ければ None。
pub(crate) fn find_guide_path(
    ground_probe: &dyn Fn(f32, f32, f32) -> GuideGroundProbe,
    wall_probe: &dyn Fn(Vec3, Vec3) -> bool,
    start: Vec3,
    start_ground_y: f32,
    goal: Vec3,
    goal_ref_y: f32,
) -> Option<Vec<Vec3>> {
    use std::collections::{BinaryHeap, HashMap};

    let start_xz = Vec2::new(start.x, start.z);
    let goal_xz = Vec2::new(goal.x, goal.z);
    let grid = GuideNavGrid::new(start_xz, goal_xz);
    let start_cell = grid.cell_of(start_xz);
    if !grid.contains(start_cell) {
        return None;
    }

    let heuristic = |cell: IVec2| -> f32 {
        let c = grid.center(cell);
        (c.x - goal_xz.x).abs() + (c.y - goal_xz.y).abs()
    };

    let mut cells: HashMap<IVec2, GuideNavCell> = HashMap::new();
    cells.insert(
        start_cell,
        GuideNavCell {
            levels: vec![GuideNavLevel {
                surface_y: start_ground_y,
                g: 0.0,
                parent: None,
                closed: false,
            }],
        },
    );

    let mut open = BinaryHeap::new();
    open.push(GuideQueueEntry {
        f: heuristic(start_cell),
        g: 0.0,
        cell: start_cell,
        level: 0,
    });

    let mut expansions = 0usize;
    let mut goal_node: Option<(IVec2, usize)> = None;

    while let Some(entry) = open.pop() {
        // 確定処理：より良い経路が既に入っているか、確定済みなら捨てる。
        let Some(cell) = cells.get_mut(&entry.cell) else {
            continue;
        };
        let Some(level) = cell.levels.get_mut(entry.level) else {
            continue;
        };
        if level.closed || entry.g > level.g + 0.001 {
            continue;
        }
        level.closed = true;
        let (surface_y, current_g) = (level.surface_y, level.g);
        expansions += 1;
        if expansions > GUIDE_MAX_EXPANSIONS {
            return None;
        }

        // ゴール判定：エレベーターの近くで、かつエレベーター床に
        // 近い高さの面に立てること（屋上や地下への誤到着を防ぐ）。
        let center = grid.center(entry.cell);
        let goal_distance = Vec2::new(center.x - goal_xz.x, center.y - goal_xz.y).length();
        if goal_distance <= GUIDE_GOAL_RADIUS
            && (surface_y - goal_ref_y).abs() <= GUIDE_GOAL_HEIGHT_TOLERANCE
        {
            goal_node = Some((entry.cell, entry.level));
            break;
        }

        for dir in GUIDE_NAV_DIRS {
            let neighbor = entry.cell + dir;
            if !grid.contains(neighbor) {
                continue;
            }
            let ncenter = grid.center(neighbor);

            // 隣接セルの歩行面を「現在の面の高さ」基準で探す。
            // Miss（地面なし）と Blocked（登れない/非歩行面）は通行不可。
            // 登りはプローブ側の段差上限で弾かれ、降りはここで制限する。
            let GuideGroundProbe::Surface(neighbor_y) =
                ground_probe(ncenter.x, ncenter.y, surface_y)
            else {
                continue;
            };
            if surface_y - neighbor_y > GUIDE_MAX_STEP_DOWN {
                continue;
            }

            // 腰の高さの水平レイで壁・柱・柵などを検出する。
            // 低い方の面を基準に取ることで、段差の側面を誤判定しない。
            let ray_y = surface_y.min(neighbor_y) + GUIDE_WALL_RAY_HEIGHT;
            let from = Vec3::new(center.x, ray_y, center.y);
            let to = Vec3::new(ncenter.x, ray_y, ncenter.y);
            if wall_probe(from, to) {
                continue;
            }

            let g = current_g + GUIDE_GRID_CELL;
            let neighbor_cell = cells.entry(neighbor).or_default();
            // 同じ高さの面が既にあればそこへ、無ければ新しい面ラベルを足す。
            if let Some(index) = neighbor_cell
                .levels
                .iter()
                .position(|l| (l.surface_y - neighbor_y).abs() < GUIDE_LEVEL_MERGE_EPS)
            {
                let level = &mut neighbor_cell.levels[index];
                if g < level.g - 0.001 {
                    level.g = g;
                    level.parent = Some((entry.cell, entry.level));
                    level.closed = false;
                    open.push(GuideQueueEntry {
                        f: g + heuristic(neighbor),
                        g,
                        cell: neighbor,
                        level: index,
                    });
                }
            } else if neighbor_cell.levels.len() < GUIDE_MAX_LEVELS_PER_CELL {
                neighbor_cell.levels.push(GuideNavLevel {
                    surface_y: neighbor_y,
                    g,
                    parent: Some((entry.cell, entry.level)),
                    closed: false,
                });
                let index = neighbor_cell.levels.len() - 1;
                open.push(GuideQueueEntry {
                    f: g + heuristic(neighbor),
                    g,
                    cell: neighbor,
                    level: index,
                });
            }
        }
    }

    // ゴールに辿り着けなければ経路なし。
    let (mut cell, mut level_index) = goal_node?;
    let mut path = Vec::new();
    loop {
        let level = &cells[&cell].levels[level_index];
        let c = grid.center(cell);
        path.push(Vec3::new(c.x, level.surface_y, c.y));
        match level.parent {
            Some((parent_cell, parent_level)) => {
                cell = parent_cell;
                level_index = parent_level;
            }
            None => break,
        }
    }
    path.reverse();

    // 両端を実際の位置に置き換える（セル中心ではなく立っている場所）。
    if let Some(first) = path.first_mut() {
        *first = Vec3::new(start.x, start_ground_y, start.z);
    }
    if let Some(last) = path.last_mut() {
        let y = last.y;
        *last = Vec3::new(goal.x, y, goal.z);
    }
    Some(path)
}

/// モート用の単位XY平面クアッド（法線+Z、片面）。
/// 実際のサイズは Transform.scale、見た目はソフト円形テクスチャと
/// カメラ向きビルボード回転で決まる。
pub(crate) fn guide_mote_mesh() -> Mesh {
    let positions = [
        Vec3::new(-0.5, -0.5, 0.0),
        Vec3::new(0.5, -0.5, 0.0),
        Vec3::new(0.5, 0.5, 0.0),
        Vec3::new(-0.5, 0.5, 0.0),
    ];
    let normals = [Vec3::Z; 4];
    let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let indices = [0u32, 1, 2, 0, 2, 3];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions.to_vec())
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals.to_vec())
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs.to_vec())
    .with_inserted_indices(Indices::U32(indices.to_vec()))
}

/// 決定論的な疑似乱数（0.0-1.0）。パーティクルの個体差を
/// フレーム間で安定させるためインデックス＋シードから生成する。
pub(crate) fn guide_rand(index: usize, seed: u32, salt: f32) -> f32 {
    let v = (index as f32 * 12.9898 + seed as f32 * 78.233 + salt * 37.719)
        .sin()
        .abs();
    (v * 43758.5453).fract()
}

/// 経路に沿った距離 `distance` のフェード係数（0.0-1.0）。
/// 出発側・到着側でスムーズに0へ落ち、粒子の出現/消滅を自然にする。
pub(crate) fn guide_mote_envelope(distance: f32, length: f32) -> f32 {
    if length <= 0.0 {
        return 0.0;
    }
    let fi = (distance / GUIDE_MOTE_FADE_IN).clamp(0.0, 1.0);
    let fo = ((length - distance) / GUIDE_MOTE_FADE_OUT).clamp(0.0, 1.0);
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    smooth(fi) * smooth(fo)
}

/// モートの経路上位置＋小さな蛇行・上下の浮遊と、
/// 光の筋を向けるための経路接線を返す。
/// `seed` で個体ごとの揺れ方を変え、全体としてはエレベーターへ
/// 向かう直線的な流れを保つ。
pub(crate) fn guide_mote_position(
    path: &ElevatorGuidePath,
    distance: f32,
    seed: f32,
    t: f32,
) -> Option<(Vec3, Vec3)> {
    let (base, tangent) = path.sample(distance)?;
    // 進行方向に直交する水平方向へ控えめに蛇行させる。
    // 垂直区間（エレベーター昇降）では接線がYを向くため、
    // 水平成分が取れない場合はX方向を側方とみなす。
    let side = Vec3::new(-tangent.z, 0.0, tangent.x);
    let side = if side.length_squared() > 1e-4 {
        side.normalize()
    } else {
        Vec3::X
    };
    let lateral = ((t * (0.6 + seed * 0.5) + seed * 41.0).sin()
        + 0.5 * (t * 1.7 + seed * 23.0).sin())
        * GUIDE_MOTE_MEANDER;
    let vertical = (t * 1.2 + seed * 31.0).sin() * GUIDE_MOTE_VERT_AMP;
    Some((
        base + side * lateral + Vec3::Y * (GUIDE_MOTE_HEIGHT + vertical),
        tangent,
    ))
}

impl ElevatorGuidePath {
    pub(crate) fn clear(&mut self) {
        self.points.clear();
        self.cumulative.clear();
        self.length = 0.0;
    }

    /// ポリラインを GUIDE_PATH_SAMPLE_STEP 間隔で細分化して構築する。
    /// A* の折れ線をそのまま補間するだけなので、経路計算とは独立。
    pub(crate) fn build(&mut self, path: &[Vec3]) {
        self.clear();
        if path.len() < 2 {
            return;
        }
        let mut acc = 0.0f32;
        self.points.push(path[0]);
        self.cumulative.push(0.0);
        for pair in path.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let len = a.distance(b);
            if len < 1e-5 {
                continue;
            }
            // このセグメント内で次に打つべき標本の経路距離。
            let rem = acc % GUIDE_PATH_SAMPLE_STEP;
            let mut next = acc + if rem < 1e-4 {
                GUIDE_PATH_SAMPLE_STEP
            } else {
                GUIDE_PATH_SAMPLE_STEP - rem
            };
            while next < acc + len - 1e-4 {
                let t = ((next - acc) / len).clamp(0.0, 1.0);
                self.points.push(a.lerp(b, t));
                self.cumulative.push(next);
                next += GUIDE_PATH_SAMPLE_STEP;
            }
            acc += len;
        }
        // 終点は必ず含める。
        if self
            .points
            .last()
            .is_none_or(|p| p.distance(*path.last().unwrap()) > 0.01)
        {
            self.points.push(*path.last().unwrap());
            self.cumulative.push(acc);
        }
        self.length = acc;
    }

    /// 経路距離 `distance` の位置と接線（進行方向）を返す。
    /// 範囲外は両端にクランプする。
    pub(crate) fn sample(&self, distance: f32) -> Option<(Vec3, Vec3)> {
        if self.length <= 0.0 || self.points.len() < 2 {
            return None;
        }
        let d = distance.clamp(0.0, self.length);
        let idx = self
            .cumulative
            .partition_point(|&c| c <= d)
            .saturating_sub(1)
            .min(self.points.len() - 2);
        let seg = self.cumulative[idx + 1] - self.cumulative[idx];
        let t = if seg > 1e-5 {
            ((d - self.cumulative[idx]) / seg).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let pos = self.points[idx].lerp(self.points[idx + 1], t);
        let tangent = (self.points[idx + 1] - self.points[idx]).normalize_or(Vec3::X);
        Some((pos, tangent))
    }
}

/// 経路折れ線を GUIDE_PARTICLE_SPACING 間隔の点列へ標本化する。
/// 点数が GUIDE_PARTICLE_MAX_COUNT を超える場合は間隔を広げる。
pub(crate) fn resample_guide_path(path: &[Vec3]) -> Vec<Vec3> {
    if path.len() < 2 {
        return path.to_vec();
    }
    let total: f32 = path
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum();
    let spacing = (total / GUIDE_PARTICLE_MAX_COUNT as f32).max(GUIDE_PARTICLE_SPACING);
    if total <= spacing {
        return vec![*path.last().unwrap()];
    }

    let mut points = Vec::new();
    let mut next_at = spacing;
    let mut acc = 0.0f32;
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let len = a.distance(b);
        if len < 1e-5 {
            continue;
        }
        while acc + len >= next_at {
            let t = ((next_at - acc) / len).clamp(0.0, 1.0);
            points.push(a.lerp(b, t));
            next_at += spacing;
        }
        acc += len;
    }
    // 最後の点（エレベーター位置）は必ず含める。
    if points.last().is_none_or(|p| p.distance(*path.last().unwrap()) > 0.5) {
        points.push(*path.last().unwrap());
    }
    points.truncate(GUIDE_PARTICLE_MAX_COUNT);
    points
}

pub(crate) fn guide_path_points(player_position: Vec3, elevator_position: Vec3) -> Vec<Vec3> {
    let start = Vec2::new(player_position.x, player_position.z);
    let end = Vec2::new(elevator_position.x, elevator_position.z);
    let distance = start.distance(end);
    if distance <= GUIDE_DISMISS_DISTANCE {
        return Vec::new();
    }

    let count = (distance / GUIDE_PARTICLE_SPACING)
        .ceil()
        .clamp(1.0, GUIDE_PARTICLE_MAX_COUNT as f32) as usize;
    (1..=count)
        .map(|index| {
            let progress = index as f32 / count as f32;
            let horizontal = start.lerp(end, progress);
            Vec3::new(
                horizontal.x,
                player_position
                    .y
                    .lerp(elevator_position.y + PLATFORM_TOP_OFFSET, progress),
                horizontal.y,
            )
        })
        .collect()
}

/// 経路上への水平投影を返す（経路距離, 水平距離）。
pub(super) fn project_onto_guide_path(
    position: Vec3,
    path: &ElevatorGuidePath,
) -> Option<(f32, f32)> {
    if path.points.len() < 2 {
        return None;
    }

    let position = Vec2::new(position.x, position.z);
    path.points
        .windows(2)
        .enumerate()
        .map(|(index, pair)| {
            let start = Vec2::new(pair[0].x, pair[0].z);
            let end = Vec2::new(pair[1].x, pair[1].z);
            let segment = end - start;
            let length_squared = segment.length_squared();
            let progress = if length_squared > f32::EPSILON {
                ((position - start).dot(segment) / length_squared).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let distance = path.cumulative[index]
                + (path.cumulative[index + 1] - path.cumulative[index]) * progress;
            (distance, position.distance(start + segment * progress))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

pub(super) fn trim_guide_path_before(path: &mut ElevatorGuidePath, distance: f32) {
    let Some((start, _)) = path.sample(distance) else {
        return;
    };
    let mut remaining = vec![start];
    remaining.extend(
        path.points
            .iter()
            .zip(&path.cumulative)
            .filter(|(_, point_distance)| **point_distance > distance + 1e-3)
            .map(|(point, _)| *point),
    );
    path.build(&remaining);
}

/// プレイヤーからエレベーターまでの誘導モート（光の粒）を表示する。
///
/// 経路はグリッドA*（`find_guide_path`）で求め、歩行可能な面だけを
/// 通る・障害物を迂回する・段差を登るルートになる。
/// 計算した経路は `ElevatorGuidePath` へ細分化して格納し、
/// 実際の粒子の移動・描画は `animate_guide_motes` /
/// `animate_guide_mote_trails` が担当する（経路計算と分離）。
/// プレイヤーが GUIDE_REPATH_DISTANCE 以上動き、かつ経路から外れた時だけ
/// 再計算する。経路上の移動では既存の粒子を使い続ける。
pub(crate) fn update_elevator_guide(
    mut commands: Commands,
    pause_menu: Res<PauseMenuState>,
    elevator: Res<ElevatorState>,
    // クエスト未完了時はエレベーターが起動しないため誘導もしない。
    // テスト等で未挿入なら従来通り誘導する。
    quest: Option<Res<QuestState>>,
    mut guide: ResMut<ElevatorGuideState>,
    players: Query<(Entity, &Transform), With<Player>>,
    particles: Query<
        Entity,
        Or<(With<ElevatorGuideParticle>, With<ElevatorGuideMoteGhost>)>,
    >,
    mut motes: Query<(Entity, &mut ElevatorGuideParticle)>,
    ghosts: Query<(Entity, &ElevatorGuideMoteGhost)>,
    spatial_query: SpatialQuery,
    names: Query<&Name>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: Option<ResMut<Assets<Image>>>,
    fx_assets: Option<Res<FxAssets>>,
    // 最後に経路を計算したプレイヤー位置。
    mut last_repath: Local<Option<Vec3>>,
) {
    if pause_menu.open {
        return;
    }

    // エレベーターの初期化前にガイドを消さない。
    // initialize_elevator が走るまでは phase が None であり、
    // それを「アイドル以外」と扱うとガイド粒子が永久に隠れてしまう。
    if elevator.phase.is_none() {
        return;
    }

    if elevator.phase != Some(ElevatorPhase::Idle) {
        for entity in particles.iter() {
            commands.entity(entity).despawn();
        }
        guide.dismissed = true;
        guide.path.clear();
        *last_repath = None;
        return;
    }

    // クエストの「歩き回る」「木箱を壊す」未完了の間はエレベーターが
    // 起動しない（control.rs と同じ条件）。動かないエレベーターへ
    // 誘導しないよう、誘導粒子を出さない。
    let quest_unlocked = quest
        .as_ref()
        .is_none_or(|quest| quest_allows_elevator(quest));
    if !quest_unlocked {
        for entity in particles.iter() {
            commands.entity(entity).despawn();
        }
        guide.path.clear();
        *last_repath = None;
        return;
    }

    let (Ok((player_entity, player_transform)), Some(elevator_start)) =
        (players.single(), elevator.start)
    else {
        for entity in particles.iter() {
            commands.entity(entity).despawn();
        }
        guide.path.clear();
        *last_repath = None;
        return;
    };

    let player_position = player_transform.translation;
    let player_horizontal = Vec2::new(player_position.x, player_position.z);
    let elevator_horizontal = Vec2::new(elevator_start.x, elevator_start.z);
    if player_horizontal.distance(elevator_horizontal) <= GUIDE_DISMISS_DISTANCE {
        for entity in particles.iter() {
            commands.entity(entity).despawn();
        }
        guide.dismissed = true;
        guide.path.clear();
        return;
    }

    // 経路上を進んだ分だけ起点を前へ移し、通り過ぎたモートと残像を片付ける。
    if let Some((progress, distance_from_path)) =
        project_onto_guide_path(player_position, &guide.path)
    {
        if distance_from_path <= GUIDE_REPATH_DISTANCE
            && progress > GUIDE_PATH_TRIM_DISTANCE
        {
            let trim = progress.min((guide.path.length - 0.1).max(0.0));
            trim_guide_path_before(&mut guide.path, trim);
            for (entity, mut mote) in &mut motes {
                if mote.distance <= trim {
                    commands.entity(entity).despawn();
                    for (ghost_entity, ghost) in &ghosts {
                        if ghost.mote == entity {
                            commands.entity(ghost_entity).despawn();
                        }
                    }
                } else {
                    mote.distance -= trim;
                }
            }
        }
    }

    if guide.dismissed {
        for entity in particles.iter() {
            commands.entity(entity).despawn();
        }
        guide.path.clear();
        return;
    }

    // 再計算間隔：前回の確認位置から一定距離動いていなければ、
    // 経路チェックもA*も行わない。モート自体の流れは毎フレーム進める。
    let moved_since_repath = match *last_repath {
        None => true,
        Some(last) => {
            (last - player_position).length_squared()
                >= GUIDE_REPATH_DISTANCE * GUIDE_REPATH_DISTANCE
        }
    };
    if !moved_since_repath {
        return;
    }
    *last_repath = Some(player_position);
    if guide.path.length > 0.0 {
        if let Some((_, distance_from_path)) = project_onto_guide_path(player_position, &guide.path) {
            if distance_from_path <= GUIDE_REPATH_DISTANCE {
                return;
            }
        }
    }

    let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
    let ground_probe = |x: f32, z: f32, baseline_y: f32| -> GuideGroundProbe {
        probe_guide_ground(&spatial_query, &names, &filter, x, z, baseline_y)
    };
    // 壁判定：歩行面・エレベーター構造物に当たれば通行不可。
    // 草カードや goal などの非歩行コライダーは障害物に数えない。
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
            &|entity| {
                names.get(entity).is_ok_and(|name| {
                    is_player_walkable_surface(name)
                        || name.as_str().contains("elevator")
                })
            },
        )
        .is_some()
    };

    let player_ground_y = player_position.y - PLAYER_HALF_HEIGHT;
    // コライダーが一切無い環境（テスト等）では開始点のプローブが Miss に
    // なるため、従来の直進パスへフォールバックする。実際のマップでは
    // 必ず地面が見つかるので A* 経路（地面の無い場所を通らない）が使われる。
    let path = match ground_probe(player_position.x, player_position.z, player_ground_y) {
        GuideGroundProbe::Miss => guide_path_points(player_position, elevator_start),
        _ => find_guide_path(
                &ground_probe,
                &wall_probe,
                player_position,
                player_ground_y,
                elevator_start,
                elevator_start.y,
            )
            .map(|path| resample_guide_path(&path))
            .unwrap_or_default(),
    };

    // 経路をモート移動用に細分化してリソースへ格納する。
    let previous_length = guide.path.length;
    guide.path.build(&path);

    // 経路が見つからない場合は古い誘導を消す（誤った場所へ誘導しない）。
    if guide.path.length <= 0.0 {
        for entity in particles.iter() {
            commands.entity(entity).despawn();
        }
        guide.created = true;
        return;
    }

    // 再経路探索では既存モートを新しい経路へ引き継ぎ、全消去・再生成を避ける。
    let has_motes = motes.iter().next().is_some();
    if has_motes {
        for (_, mut mote) in &mut motes {
            let progress = if previous_length > f32::EPSILON {
                (mote.distance / previous_length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            mote.distance = progress * guide.path.length;
        }
        guide.created = true;
        return;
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
            // unlit マテリアルは emissive が無視され base_color が
            // そのまま出力色になる（Bevy PBR 仕様）。
            // 光らせるには base_color に HDR 値を入れてブルームに拾わせる。
            base_color: Color::LinearRgba(LinearRgba::new(r, g, b, a)),
            base_color_texture: texture.clone(),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        };
        guide.materials = vec![
            // コア（#FFF9C4 系の明るい光）。
            materials.add(make(3.4, 3.1, 2.4, 0.9)),
            // メイン（#FFD54F 系の黄金色）。
            materials.add(make(2.9, 2.0, 0.45, 0.85)),
            // グロー（#FFB300 系の深い琥珀色）。
            materials.add(make(2.6, 1.2, 0.1, 0.8)),
            // ゴースト（薄い残像。尾を引くモート用）。
            materials.add(make(1.5, 0.95, 0.25, 0.45)),
        ];
    }
    let Some(mesh) = guide.mesh.clone() else {
        return;
    };
    let guide_materials = guide.materials.clone();

    // 経路長に応じた数のモートをプールする。
    // 個体差（速度・サイズ・位相）は guide_rand で決定論的に割り振る。
    let length = guide.path.length;
    let count = ((length / GUIDE_MOTE_SPACING).ceil() as usize)
        .clamp(4, GUIDE_MOTE_MAX_COUNT);
    let serial = guide.spawn_serial;
    guide.spawn_serial = serial.wrapping_add(1);
    let mote_spacing = length / count as f32;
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
        let trail = r(6.0) < GUIDE_MOTE_TRAIL_CHANCE;
        let distance = (i as f32 + 0.35 + r(1.0) * 0.3) * mote_spacing;
        let seed = r(4.0);
        // 初回フレームから経路上の正しい位置に置く
        // （アニメーション系が未登録の環境でも破綻しない）。
        let position = guide_mote_position(&guide.path, distance, seed, 0.0)
            .map(|(pos, _)| pos)
            .unwrap_or_default();
        let mote = commands
            .spawn((
                GameplayEntity,
                ElevatorGuideParticle {
                    distance,
                    speed: GUIDE_MOTE_SPEED,
                    size: GUIDE_MOTE_SIZE_MIN
                        + r(3.0) * (GUIDE_MOTE_SIZE_MAX - GUIDE_MOTE_SIZE_MIN),
                    seed,
                    flicker_speed: 3.0 + r(7.0) * 5.0,
                    roll_speed: (r(8.0) - 0.5) * 1.4,
                },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(guide_materials[mat].clone()),
                Transform::from_translation(position),
            ))
            .id();
        // 尾を引くモートには、少し遅れて追従する薄い残像を付ける。
        if trail {
            for lag in GUIDE_MOTE_TRAIL_LAGS {
                commands.spawn((
                    GameplayEntity,
                    ElevatorGuideMoteGhost { mote, lag },
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(guide_materials[3].clone()),
                    Transform::default(),
                ));
            }
        }
    }
    guide.created = true;
}

/// 誘導モートを経路に沿って流す。
/// プレイヤーが静止していても毎フレーム進行・蛇行・浮遊・
/// またたきを更新する（流れは止まらない）。
pub(crate) fn animate_guide_motes(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    guide: Res<ElevatorGuideState>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut motes: Query<(&mut ElevatorGuideParticle, &mut Transform)>,
) {
    if pause_menu.open {
        return;
    }
    let length = guide.path.length;
    if length <= 0.0 {
        for (_, mut transform) in &mut motes {
            transform.scale = Vec3::ZERO;
        }
        return;
    }
    let Some(camera) = cameras.iter().next() else {
        for (_, mut transform) in &mut motes {
            transform.scale = Vec3::ZERO;
        }
        return;
    };
    let cam_rot = camera.rotation();
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    for (mut mote, mut transform) in &mut motes {
        mote.distance = (mote.distance + mote.speed * dt).rem_euclid(length);
        let env = guide_mote_envelope(mote.distance, length);
        // 個別のまたたき。位相はシードでずらし周期も個体差を持たせる。
        // 振幅は小さく抑え、粒子が明滅して消えて見えるのを防ぐ。
        let flicker = 1.0 + (t * mote.flicker_speed + mote.seed * 47.0).sin() * 0.12;
        let Some((pos, tangent)) =
            guide_mote_position(&guide.path, mote.distance, mote.seed, t)
        else {
            transform.scale = Vec3::ZERO;
            continue;
        };
        transform.translation = pos;
        // カメラ面内で経路接線へ光の筋を揃える。
        // 接線をカメラローカルへ変換し、スクリーン上の進行方向角を取る。
        let local = cam_rot.inverse() * tangent;
        let angle = if local.x * local.x + local.y * local.y > 1e-6 {
            local.y.atan2(local.x)
        } else {
            0.0
        };
        // 個体ごとの角度ジッター＋ゆっくりしたロールで機械的な均一さを避ける。
        transform.rotation = cam_rot
            * Quat::from_rotation_z(
                angle + (mote.seed - 0.5) * 0.4 + t * mote.roll_speed * 0.2,
            );
        // 筋状に伸ばす：進行方向を長く、直交方向を細く。
        let s = mote.size * env * flicker;
        transform.scale = Vec3::new(
            s * GUIDE_MOTE_STREAK_LEN,
            s * GUIDE_MOTE_STREAK_WIDTH,
            1.0,
        );
    }
}

/// モートの後ろを追う残像ゴーストを更新する。
/// モートより `lag`[m] だけ遅れた経路位置に小さく薄く表示し、
/// 粒子が尾を引いて流れて見えるようにする。
pub(crate) fn animate_guide_mote_trails(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    guide: Res<ElevatorGuideState>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    motes: Query<&ElevatorGuideParticle>,
    mut ghosts: Query<(Entity, &ElevatorGuideMoteGhost, &mut Transform)>,
) {
    if pause_menu.open {
        return;
    }
    let length = guide.path.length;
    if length <= 0.0 {
        for (entity, _, _) in &mut ghosts {
            commands.entity(entity).despawn();
        }
        return;
    }
    let Some(camera) = cameras.iter().next() else {
        for (_, _, mut transform) in &mut ghosts {
            transform.scale = Vec3::ZERO;
        }
        return;
    };
    let cam_rot = camera.rotation();
    let t = time.elapsed_secs();
    for (entity, ghost, mut transform) in &mut ghosts {
        let Ok(mote) = motes.get(ghost.mote) else {
            // 親モートが消えた（経路再計算など）ら残像も消す。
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
                    s * GUIDE_MOTE_STREAK_LEN,
                    s * GUIDE_MOTE_STREAK_WIDTH,
                    1.0,
                );
            }
            _ => transform.scale = Vec3::ZERO,
        }
    }
}

/// 目的地マーカーの光の柱の高さと半径。
const DESTINATION_BEAM_HEIGHT: f32 = 8.0;
const DESTINATION_BEAM_RADIUS: f32 = 0.6;
/// 柱の頂上に置く発光球の半径。
const DESTINATION_ORB_RADIUS: f32 = 0.22;
/// 光の柱の下端を地面から浮かせる量（めり込み防止）。
const DESTINATION_BEAM_LIFT: f32 = 0.03;

/// 待機中は乗り場、移動中は到着地点に「光の柱」マーカーを表示する。
/// 地面から伸びる先細りのビームと、その頂上で脈打つ小さな発光球の2点構成。
pub(crate) fn update_elevator_destination_guide(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    elevator: Res<ElevatorState>,
    mut dest_guide: ResMut<ElevatorDestinationGuideState>,
    mut particles: Query<(Entity, &mut Transform, &ElevatorDestinationParticle), Without<Player>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if pause_menu.open {
        return;
    }

    let target = match elevator.phase {
        Some(ElevatorPhase::Idle) => elevator.start,
        Some(ElevatorPhase::Moving) => elevator.destination,
        Some(ElevatorPhase::Arrived) | None => None,
    };
    let Some(destination) = target else {
        for (entity, _, _) in &particles {
            commands.entity(entity).despawn();
        }
        dest_guide.created = false;
        dest_guide.target = None;
        return;
    };

    if dest_guide.target != Some(destination) {
        for (entity, _, _) in &particles {
            commands.entity(entity).despawn();
        }
        dest_guide.created = false;
        dest_guide.target = Some(destination);
    }

    if !dest_guide.created {
        // 地面から上へ先細りになる半透明の光柱。
        let beam_mesh = dest_guide
            .beam_mesh
            .get_or_insert_with(|| {
                meshes.add(
                    Cone::new(DESTINATION_BEAM_RADIUS, DESTINATION_BEAM_HEIGHT)
                        .mesh()
                        .build(),
                )
            })
            .clone();
        let beam_material = dest_guide
            .beam_material
            .get_or_insert_with(|| {
                materials.add(StandardMaterial {
                    // unlit は base_color が出力色。HDR値で光らせる。
                    base_color: Color::LinearRgba(LinearRgba::new(3.0, 1.4, 0.55, 0.30)),
                    emissive: LinearRgba::rgb(3.0, 1.4, 0.55),
                    unlit: true,
                    alpha_mode: AlphaMode::Blend,
                    double_sided: true,
                    ..default()
                })
            })
            .clone();
        // 柱の頂上に置く発光球。
        let orb_mesh = dest_guide
            .mesh
            .get_or_insert_with(|| meshes.add(Sphere::new(1.0).mesh().uv(8, 6)))
            .clone();
        let orb_material = dest_guide
            .material
            .get_or_insert_with(|| {
                materials.add(StandardMaterial {
                    // unlit は base_color が出力色。HDR値で光らせる。
                    base_color: Color::LinearRgba(LinearRgba::rgb(3.0, 1.6, 0.7)),
                    emissive: LinearRgba::rgb(3.0, 1.6, 0.7),
                    unlit: true,
                    ..default()
                })
            })
            .clone();

        // コーンの中心が柱の中点になるよう配置する。
        let beam_base =
            destination + Vec3::Y * (DESTINATION_BEAM_LIFT + DESTINATION_BEAM_HEIGHT * 0.5);
        commands.spawn((
            GameplayEntity,
            ElevatorDestinationParticle {
                base_position: beam_base,
                phase: 0.0,
                beam: true,
            },
            Mesh3d(beam_mesh),
            MeshMaterial3d(beam_material),
            Transform::from_translation(beam_base),
        ));

        let orb_position = destination
            + Vec3::Y
                * (DESTINATION_BEAM_LIFT
                    + DESTINATION_BEAM_HEIGHT
                    + DESTINATION_ORB_RADIUS * 0.5);
        commands.spawn((
            GameplayEntity,
            ElevatorDestinationParticle {
                base_position: orb_position,
                phase: 1.7,
                beam: false,
            },
            Mesh3d(orb_mesh),
            MeshMaterial3d(orb_material),
            Transform::from_translation(orb_position)
                .with_scale(Vec3::splat(DESTINATION_ORB_RADIUS)),
        ));
        dest_guide.created = true;
    } else {
        // 光の柱は太さを脈打たせ、頂上の球は上下に漂いながら脈打つ。
        for (_, mut transform, particle) in &mut particles {
            if particle.beam {
                let pulse = 1.0 + (time.elapsed_secs() * 2.2 + particle.phase).sin() * 0.06;
                transform.scale = Vec3::new(pulse, 1.0, pulse);
            } else {
                let bob = (time.elapsed_secs() * 3.0 + particle.phase).sin() * 0.3;
                let pulse =
                    0.9 + (time.elapsed_secs() * 4.0 + particle.phase).sin().abs() * 0.4;
                transform.translation = particle.base_position + Vec3::Y * bob;
                transform.scale = Vec3::splat(DESTINATION_ORB_RADIUS * pulse);
            }
        }
    }
}

