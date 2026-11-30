use super::mesh::mesh_to_trimesh;
use super::*;
use crate::CullingTimer;
use crate::gameplay::constants::PLAYER_COLLIDER_HALF_HEIGHT;
use crate::menu::settings::GameSettings;
use rand::random;

const TERRAIN_RECOVERY_MAX_DISTANCE: f32 = 12.0;
const TERRAIN_RECOVERY_CLEARANCE: f32 = 0.02;

#[derive(Component)]
pub struct MapSceneRoot;

#[derive(Component)]
pub(super) struct OriginalTerrainMaterial(Handle<StandardMaterial>);

#[derive(Resource)]
pub struct MapColliderScene(pub Entity);

#[derive(Component)]
pub struct MapChunkCulling;

#[derive(Component)]
pub struct MapColliderRoot;

#[derive(Component)]
pub(super) struct MapColliderSourceProcessed;

/// Collider Debug のLOD制御用。スポーン時に実際のコライダー
/// 三角形数を保持し、距離とポリゴン数でワイヤーフレーム/AABB/非表示を
/// 切り替える。これがないと全メッシュの全三角形エッジを毎フレーム
/// 描くことになり FPS が壊滅する。
#[derive(Component)]
pub(super) struct MapColliderGizmo {
    triangles: u32,
}

/// カメラからこの距離より遠いマップコライダーは gizmo を描かない。
const COLLIDER_GIZMO_CULL_DISTANCE: f32 = 30.0;
/// ワイヤーフレームを描く最大距離。これより遠いコライダーは
/// AABB ボックスだけにする。遠距離でも全エッジの線分生成コストは
/// 変わらないので、距離で切ることが重要。
const COLLIDER_GIZMO_WIREFRAME_DISTANCE: f32 = 18.0;
/// この三角形数を超えるコライダーは近くてもワイヤーフレームではなく
/// AABB のワイヤーフレームだけを描く。
const COLLIDER_GIZMO_MAX_WIREFRAME_TRIS: u32 = 2000;
const COLLIDER_GIZMO_WIREFRAME_COLOR: Color = Color::srgb(0.3, 0.9, 0.5);
const COLLIDER_GIZMO_AABB_COLOR: Color = Color::srgba(0.3, 0.9, 0.5, 0.35);

fn collider_triangle_count(collider: &Collider) -> u32 {
    match collider.shape().as_typed_shape() {
        avian3d::parry::shape::TypedShape::TriMesh(tri) => tri.indices().len() as u32,
        _ => 0,
    }
}

/// Collider Debug ON の間、マップコライダーの PhysicsGizmos 描画を
/// 距離・ポリゴン数で削減する。DebugRender の色フィールドを直接
/// 更新するのでコンポーネントの付け外しは不要。
pub(super) fn update_map_collider_gizmo_lod(
    settings: Res<GameSettings>,
    camera: Query<&GlobalTransform, With<Camera3d>>,
    mut colliders: Query<(&ColliderAabb, &MapColliderGizmo, &mut DebugRender)>,
) {
    if !settings.show_collider_debug {
        return;
    }
    let Ok(camera) = camera.single() else {
        return;
    };
    let cam_pos = camera.translation();

    for (aabb, gizmo, mut debug_render) in &mut colliders {
        // AABB 上のカメラに最も近い点までの距離でカリング判定する。
        let closest = Vec3::new(
            cam_pos.x.clamp(aabb.min.x, aabb.max.x),
            cam_pos.y.clamp(aabb.min.y, aabb.max.y),
            cam_pos.z.clamp(aabb.min.z, aabb.max.z),
        );
        let distance = cam_pos.distance(closest);

        let (collider_color, aabb_color) = if distance > COLLIDER_GIZMO_CULL_DISTANCE {
            (None, None)
        } else if distance > COLLIDER_GIZMO_WIREFRAME_DISTANCE
            || gizmo.triangles > COLLIDER_GIZMO_MAX_WIREFRAME_TRIS
        {
            (None, Some(COLLIDER_GIZMO_AABB_COLOR))
        } else {
            (Some(COLLIDER_GIZMO_WIREFRAME_COLOR), None)
        };

        if debug_render.collider_color != collider_color {
            debug_render.collider_color = collider_color;
        }
        if debug_render.aabb_color != aabb_color {
            debug_render.aabb_color = aabb_color;
        }
    }
}

pub(super) fn is_floor(name: &Name) -> bool {
    let n = name.as_str();
    // grass_cardは当たり判定を無効化
    if n.contains("grass_card") {
        return false;
    }
    // goalは当たり判定を無効化
    if n == "goal" {
        return false;
    }
    n.contains("geometry_520")
        || n.contains("geometry_521")
        || n.starts_with("Landscape")
        || n.starts_with("平面")
        || n.contains("ground")
        // dirt系の地形メッシュも下面の三角形を除去して
        // 歩行面として扱う。でなければ下面が不可視の天井になり
        // カプセルが地形の隙間に引っかかる。
        || n.contains("island_dirt")
        || n.contains("_dirt")
        // stone_arena31は1.5万枚超の高さ場メッシュ。
        // 床扱いにしないと下面三角形を含む全三角形のtrimeshになり、
        // 微小な凹凸の接触でキャラクターが勝手に跳ねる。
        || n.contains("stone_arena31")
        || n == "円柱.001"
}

fn is_moving_platform_collider(name: &Name) -> bool {
    name.as_str() == "elevator"
}

fn transform_vertices_to_root(vertices: &mut [Vec3], transform: Mat4) {
    for vertex in vertices {
        *vertex = transform.transform_point3(*vertex);
    }
}

fn orient_floor_trimesh_up(vertices: &[Vec3], indices: &mut Vec<[u32; 3]>) -> (bool, usize) {
    let mut faces = indices
        .iter()
        .filter_map(|triangle| {
            let a = *vertices.get(triangle[0] as usize)?;
            let b = *vertices.get(triangle[1] as usize)?;
            let c = *vertices.get(triangle[2] as usize)?;
            let normal = (b - a).cross(c - a);
            normal
                .is_finite()
                .then_some(((a.y + b.y + c.y) / 3.0, normal.y))
        })
        .collect::<Vec<_>>();
    if faces.is_empty() {
        return (false, indices.len());
    }

    faces.sort_by(|left, right| right.0.total_cmp(&left.0));
    let top_face_count = faces.len().div_ceil(10);
    let top_surface_orientation = faces
        .iter()
        .take(top_face_count)
        .map(|(_, normal_y)| normal_y)
        .sum::<f32>();
    let flipped = top_surface_orientation < 0.0;
    if flipped {
        for triangle in indices.iter_mut() {
            triangle.swap(1, 2);
        }
    }

    let triangle_count = indices.len();

    indices.retain(|triangle| {
        let [a, b, c] = triangle.map(|index| vertices[index as usize]);
        let normal = (b - a).cross(c - a);

        if !normal.is_finite() {
            return false;
        }

        let normal_length = normal.length();

        if normal_length <= f32::EPSILON {
            return false;
        }

        let normal_y = normal.y / normal_length;

        normal_y >= -0.05
    });

    (flipped, triangle_count - indices.len())
}

/// 高密度な地面メッシュを高さ場グリッドにリサンプルする際の
/// 目標セル数(総セル数の平方根ではなくセル総数)。
/// 粗すぎるとセル境界の折れ目にカプセルが引っかかり、
/// めり込み回復と減速が起きる。3600セル(一辺約60)で
/// 実用上十分な滑らかさを確保しつつ元メッシュの1/5〜1/7に抑える。
const FLOOR_HEIGHTFIELD_TARGET_CELLS: usize = 3600;
/// この三角形数を超える床メッシュだけ簡略化する。
/// 小さいメッシュ(600〜700枚)はそのままの方が形状を保てる。
const FLOOR_HEIGHTFIELD_MIN_SOURCE_TRIS: usize = 4000;
/// 高さ場簡略化の有効/無効。
/// 無効化の経緯: 高さ場は単一値しか表現できないため、元メッシュの
/// 垂直な崖・急斜面が「急な坂」に変換され、MoveAndSlide が
/// (a) 水平成分をブロックする見えない壁、(b) 射影で上向き速度を
/// 生じさせる射出坂、として作用する不具合が確認された。
/// KinematicCharacterController 移行で動的ソルバーの減速問題は
/// 解消済みのため、床メッシュも正確な元トライメッシュを使う。
const FLOOR_HEIGHTFIELD_SIMPLIFY_ENABLED: bool = false;
/// NaNセルを近傍高さで補完する最大距離(グリッドセル数)。
/// 三角形の隙間やメッシュ境界の小さな穴だけを塞ぎ、
/// 島の輪郭外や大きな窪みは穴のまま残す。遠くまで埋めると
/// 見た目に地面がない場所へ透明な床が生成されてしまう。
const FLOOR_HEIGHTFIELD_MAX_FILL_RADIUS: usize = 2;

/// 上向き三角形の高さをXZ一様グリッドにラスタライズし、
/// 各グリッド頂点で最大高さを採用した高さ場メッシュを生成する。
///
/// grassground02(約2万枚)のような高密度trimeshでは、カプセル底面が
/// 三角形エッジの微小な凹凸に常時接触し、傾いた接触法線の位置補正が
/// 水平速度を毎ステップ押し戻してダッシュが半減する。
/// コライダー専用に粗い高さ場へ置き換えることでこれを緩和する。
/// 視覚メッシュには影響しない。
fn simplify_floor_heightfield(
    vertices: &[Vec3],
    indices: &[[u32; 3]],
) -> Option<(Vec<Vec3>, Vec<[u32; 3]>)> {
    if indices.len() < FLOOR_HEIGHTFIELD_MIN_SOURCE_TRIS || vertices.is_empty() {
        return None;
    }

    let mut min = Vec2::splat(f32::MAX);
    let mut max = Vec2::splat(f32::MIN);
    for vertex in vertices {
        // truncate()は(zを落とす)のでXZ成分を明示的に取る。
        let xz = Vec2::new(vertex.x, vertex.z);
        min = min.min(xz);
        max = max.max(xz);
    }
    let span = max - min;
    if !(span.x > 0.0 && span.y > 0.0) {
        return None;
    }

    let max_span = span.x.max(span.y);
    let cell = max_span / (FLOOR_HEIGHTFIELD_TARGET_CELLS as f32).sqrt();
    let nx = (span.x / cell).ceil() as usize + 1;
    let nz = (span.y / cell).ceil() as usize + 1;
    if nx == 0 || nz == 0 || nx.saturating_mul(nz) > 8_000_000 {
        return None;
    }

    // 各グリッド頂点の高さ。NaN = そのXZ位置を覆う三角形なし。
    let mut heights = vec![f32::NAN; nx * nz];

    for triangle in indices {
        let [ia, ib, ic] = *triangle;
        let (a, b, c) = (
            vertices[ia as usize],
            vertices[ib as usize],
            vertices[ic as usize],
        );
        // 垂直に近い面(崖・壁)は高さ場に焼き付けない。
        // わずかでも上向き成分があれば這うような斜面として採用する
        // (厳しすぎると緩斜面が抜けて穴になりすり抜ける)。
        let normal = (b - a).cross(c - a);
        if normal.y <= normal.length() * 0.05 {
            continue;
        }

        let tri_min = Vec2::new(
            a.x.min(b.x).min(c.x),
            a.z.min(b.z).min(c.z),
        );
        let tri_max = Vec2::new(
            a.x.max(b.x).max(c.x),
            a.z.max(b.z).max(c.z),
        );
        let i0 = ((tri_min.x - min.x) / cell).floor().max(0.0) as usize;
        let i1 = ((tri_max.x - min.x) / cell).ceil().min((nx - 1) as f32) as usize;
        let j0 = ((tri_min.y - min.y) / cell).floor().max(0.0) as usize;
        let j1 = ((tri_max.y - min.y) / cell).ceil().min((nz - 1) as f32) as usize;

        let e1 = Vec2::new(b.x - a.x, b.z - a.z);
        let e2 = Vec2::new(c.x - a.x, c.z - a.z);
        let denom = e1.x * e2.y - e1.y * e2.x;
        if denom.abs() <= f32::EPSILON {
            continue;
        }

        for j in j0..=j1 {
            for i in i0..=i1 {
                let p = Vec2::new(min.x + i as f32 * cell, min.y + j as f32 * cell);
                let ap = p - Vec2::new(a.x, a.z);
                let u = (ap.x * e2.y - ap.y * e2.x) / denom;
                let v = (e1.x * ap.y - e1.y * ap.x) / denom;
                if u >= -0.001 && v >= -0.001 && u + v <= 1.001 {
                    let y = a.y + u * (b.y - a.y) + v * (c.y - a.y);
                    let slot = &mut heights[j * nx + i];
                    if slot.is_nan() || y > *slot {
                        *slot = y;
                    }
                }
            }
        }
    }

    // NaNセルのうちグリッド外周へ連結するもの(外部)を塗り分ける。
    // 外部は島の輪郭外などメッシュが存在しない領域なので、
    // 絶対に高さを補完してはいけない。補完すると見た目に
    // 地面がない場所へコライダーがはみ出す。
    let mut exterior = vec![false; nx * nz];
    let mut stack: Vec<usize> = Vec::new();
    for i in 0..nx {
        for &index in &[i, (nz - 1) * nx + i] {
            if heights[index].is_nan() && !exterior[index] {
                exterior[index] = true;
                stack.push(index);
            }
        }
    }
    for j in 0..nz {
        for &index in &[j * nx, j * nx + nx - 1] {
            if heights[index].is_nan() && !exterior[index] {
                exterior[index] = true;
                stack.push(index);
            }
        }
    }
    while let Some(index) = stack.pop() {
        let i = index % nx;
        let j = index / nx;
        for (di, dj) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
            let ni = i as isize + di;
            let nj = j as isize + dj;
            if ni < 0 || nj < 0 || ni >= nx as isize || nj >= nz as isize {
                continue;
            }
            let neighbor = nj as usize * nx + ni as usize;
            if heights[neighbor].is_nan() && !exterior[neighbor] {
                exterior[neighbor] = true;
                stack.push(neighbor);
            }
        }
    }

    // 内部に閉じたNaN(小さな隙間・ピンホール)だけを近傍の
    // 有効値で補完する。三角形の隙間でプレイヤーがすり抜けるのを
    // 防ぐため最大値を採用する。
    // 各パスでスナップショットを取るのが重要: インプレース更新だと
    // 1パスの走査中に埋めたセルがさらに隣を埋める連鎖が起き、
    // グリッド全域が埋まってしまう。パス数を距離制限とし、
    // カバー済み領域から FLOOR_HEIGHTFIELD_MAX_FILL_RADIUS セル
    // より遠い場所は穴のまま残す。
    // 外部(exterior)のセルは対象外なので輪郭の外側には広がらない。
    let mut frontier = heights.clone();
    for _ in 0..FLOOR_HEIGHTFIELD_MAX_FILL_RADIUS {
        let mut next = frontier.clone();
        let mut filled_any = false;
        for j in 0..nz {
            for i in 0..nx {
                let index = j * nx + i;
                if !frontier[index].is_nan() || exterior[index] {
                    continue;
                }
                let mut best = f32::NAN;
                for (di, dj) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
                    let ni = i as isize + di;
                    let nj = j as isize + dj;
                    if ni < 0 || nj < 0 || ni >= nx as isize || nj >= nz as isize {
                        continue;
                    }
                    let neighbor = nj as usize * nx + ni as usize;
                    let h = frontier[neighbor];
                    if !h.is_nan() && !exterior[neighbor] && (best.is_nan() || h > best) {
                        best = h;
                    }
                }
                if !best.is_nan() {
                    next[index] = best;
                    filled_any = true;
                }
            }
        }
        frontier = next;
        if !filled_any {
            break;
        }
    }
    heights = frontier;

    // 高さ場の微細な凹凸を平滑化する。各セルは平面なので、頂点高さの
    // 凹凸がそのままファセットの傾斜角になり、傾いた接触法線が
    // カプセルの水平速度を毎ステップ削る(ダッシュ減速・めり込み回復の
    // 原因)。セル1枚分の波長を持つ凹凸だけを減衰させ、地形の
    // マクロな起伏は保つ。NaNセル(穴・外部)は対象外で、
    // 平滑化によって新たに有効化されることもない。
    for _ in 0..2 {
        let mut smoothed = heights.clone();
        for j in 0..nz {
            for i in 0..nx {
                let index = j * nx + i;
                if heights[index].is_nan() || exterior[index] {
                    continue;
                }
                // バイノミアル重み: 中心4・辺2・角1。
                // 有効な隣接(非NaN・非外部)の重み合計で正規化する。
                let mut weighted = 0.0f32;
                let mut weight_sum = 0.0f32;
                for dj in -1isize..=1 {
                    for di in -1isize..=1 {
                        let ni = i as isize + di;
                        let nj = j as isize + dj;
                        if ni < 0 || nj < 0 || ni >= nx as isize || nj >= nz as isize {
                            continue;
                        }
                        let neighbor = nj as usize * nx + ni as usize;
                        if heights[neighbor].is_nan() || exterior[neighbor] {
                            continue;
                        }
                        let w = match (di == 0, dj == 0) {
                            (true, true) => 4.0,
                            (true, false) | (false, true) => 2.0,
                            _ => 1.0,
                        };
                        weighted += heights[neighbor] * w;
                        weight_sum += w;
                    }
                }
                if weight_sum > 0.0 {
                    smoothed[index] = weighted / weight_sum;
                }
            }
        }
        heights = smoothed;
    }

    // それでも大半が未カバーなら高さ場として成立していないので
    // 簡略化を諦めて元メッシュを使う。
    let covered = heights.iter().filter(|h| !h.is_nan()).count();
    if covered * 2 < nx * nz {
        info!("[Map collider] Heightfield coverage too sparse ({covered}/{}), keeping original mesh", nx * nz);
        return None;
    }

    // グリッド頂点 -> 新メッシュの頂点インデックス(使用分のみ生成)。
    let mut vertex_map = vec![u32::MAX; nx * nz];
    let mut out_vertices = Vec::new();
    let mut out_indices = Vec::new();

    // セル( i,j )-(i+1,j+1) ごとに有効な角を調べて三角形を張る。
    // 角の並び: 0=(i,j) 1=(i+1,j) 2=(i,j+1) 3=(i+1,j+1)。
    // 各三角形は生成後に法線を確認し、下向きなら巻き順を入れ替える。
    let corner_grid_index = |corner: usize, i: usize, j: usize| -> usize {
        let (ci, cj) = match corner {
            0 => (i, j),
            1 => (i + 1, j),
            2 => (i, j + 1),
            _ => (i + 1, j + 1),
        };
        cj * nx + ci
    };

    for j in 0..nz - 1 {
        for i in 0..nx - 1 {
            let mut valid_corners = [usize::MAX; 4];
            let mut valid_count = 0usize;
            for corner in 0..4 {
                if !heights[corner_grid_index(corner, i, j)].is_nan() {
                    valid_corners[valid_count] = corner;
                    valid_count += 1;
                }
            }
            if valid_count < 3 {
                continue;
            }

            let emit = |tri: [usize; 3],
                            heights: &[f32],
                            vertex_map: &mut [u32],
                            out_vertices: &mut Vec<Vec3>,
                            out_indices: &mut Vec<[u32; 3]>| {
                let mut indices3 = [0u32; 3];
                for (slot, &corner) in tri.iter().enumerate() {
                    let grid_index = corner_grid_index(corner, i, j);
                    if vertex_map[grid_index] == u32::MAX {
                        vertex_map[grid_index] = out_vertices.len() as u32;
                        out_vertices.push(Vec3::new(
                            min.x + (grid_index % nx) as f32 * cell,
                            heights[grid_index],
                            min.y + (grid_index / nx) as f32 * cell,
                        ));
                    }
                    indices3[slot] = vertex_map[grid_index];
                }
                let (a, b, c) = (
                    out_vertices[indices3[0] as usize],
                    out_vertices[indices3[1] as usize],
                    out_vertices[indices3[2] as usize],
                );
                if (b - a).cross(c - a).y < 0.0 {
                    indices3.swap(1, 2);
                }
                out_indices.push(indices3);
            };

            if valid_count == 4 {
                // 対角の選び方でセル内の折れ目(クリース)が変わる。
                // 固定対角だと稜線とグリッドが交差する場所に規則的な
                // 折れ目ができ、カプセル底面がその溝に楔状に食い込んで
                // めり込み回復と減速を繰り返す。2つの対角分割のうち
                // 2枚の三角形の法線が最も揃う方をセルごとに採用する。
                let corner_pos = |corner: usize| -> Vec3 {
                    let grid_index = corner_grid_index(corner, i, j);
                    Vec3::new(
                        min.x + (grid_index % nx) as f32 * cell,
                        heights[grid_index],
                        min.y + (grid_index / nx) as f32 * cell,
                    )
                };
                let p = [
                    corner_pos(0),
                    corner_pos(1),
                    corner_pos(2),
                    corner_pos(3),
                ];
                // 上向きに揃えた単位法線を返す(emitの巻き順補正と同じ向き)。
                let up_normal = |a: Vec3, b: Vec3, c: Vec3| {
                    let mut n = (b - a).cross(c - a);
                    if n.y < 0.0 {
                        n = -n;
                    }
                    n.normalize_or_zero()
                };
                // 対角1-3: (0,1,3)+(0,3,2) / 対角0-2: (0,1,2)+(1,3,2)
                let score_a = up_normal(p[0], p[1], p[3]).dot(up_normal(p[0], p[3], p[2]));
                let score_b = up_normal(p[0], p[1], p[2]).dot(up_normal(p[1], p[3], p[2]));
                if score_a >= score_b {
                    emit([0, 1, 3], &heights, &mut vertex_map, &mut out_vertices, &mut out_indices);
                    emit([0, 3, 2], &heights, &mut vertex_map, &mut out_vertices, &mut out_indices);
                } else {
                    emit([0, 1, 2], &heights, &mut vertex_map, &mut out_vertices, &mut out_indices);
                    emit([1, 3, 2], &heights, &mut vertex_map, &mut out_vertices, &mut out_indices);
                }
            } else {
                emit(
                    [valid_corners[0], valid_corners[1], valid_corners[2]],
                    &heights,
                    &mut vertex_map,
                    &mut out_vertices,
                    &mut out_indices,
                );
            }
        }
    }

    if out_indices.len() * 2 >= indices.len() {
        info!(
            "[Map collider] Heightfield simplification not beneficial ({indices_len} -> {out_len} triangles), keeping original mesh",
            indices_len = indices.len(),
            out_len = out_indices.len()
        );
        // 半分も減らない=グリッドが元メッシュより粗くない。
        // 簡略化になっていないので採用しない。
        return None;
    }

    Some((out_vertices, out_indices))
}

fn terrain_recovery_target(player_position: Vec3, floor_y: f32, half_height: f32) -> Option<f32> {
    let player_feet_y = player_position.y - half_height;
    let penetration = floor_y - player_feet_y;

    if penetration <= TERRAIN_RECOVERY_CLEARANCE || penetration > TERRAIN_RECOVERY_MAX_DISTANCE {
        return None;
    }

    Some(floor_y + half_height + TERRAIN_RECOVERY_CLEARANCE)
}

fn build_mesh_collider(
    name: &Name,
    vertices: Vec<Vec3>,
    mut indices: Vec<[u32; 3]>,
) -> Option<(Collider, bool, usize)> {
    let (flipped_winding, removed_triangles) = if is_floor(name) {
        orient_floor_trimesh_up(&vertices, &mut indices)
    } else {
        (false, 0)
    };

    // 高密度な床メッシュはコライダー専用に高さ場へ簡略化する。
    // 簡略化できない場合は元のメッシュをそのまま使う。
    // 現在は高さ場の急斜面が MoveAndSlide で壁・射出坂として
    // 機能してしまうため無効化中(定数のコメント参照)。
    let (vertices, indices) = if is_floor(name) && FLOOR_HEIGHTFIELD_SIMPLIFY_ENABLED {
        match simplify_floor_heightfield(&vertices, &indices) {
            Some((simplified_vertices, simplified_indices)) => {
                info!(
                    "[Map collider] Simplified floor heightfield {name}: {} -> {} triangles",
                    indices.len(),
                    simplified_indices.len()
                );
                (simplified_vertices, simplified_indices)
            }
            None => (vertices, indices),
        }
    } else {
        (vertices, indices)
    };

    // FIX_INTERNAL_EDGES は内部エッジの偽の接触法線を補正し、
    // 平らな面での微小な段差・バンプを消す。床だけでなく岩・壁・
    // 装飾メッシュにも適用しないと、それらの上で走った時に
    // カプセルの水平速度が削られて移動が遅くなる。
    // 失敗時のフォールバック用に頂点・インデックスを複製しておく
    // (ロード時1回きりのコスト)。
    let fallback_vertices = vertices.clone();
    let fallback_indices = indices.clone();
    let collider_result = Collider::try_trimesh_with_config(
        vertices,
        indices,
        TrimeshFlags::FIX_INTERNAL_EDGES,
    );
    let collider_result = match collider_result {
        Ok(collider) => Ok(collider),
        Err(with_config_error) => {
            // FIX_INTERNAL_EDGES は有向メッシュを前提とするため、
            // 非多様体・開いたメッシュで失敗することがある。
            // その場合は従来の trimesh にフォールバックする。
            warn!(
                "[Map collider] FIX_INTERNAL_EDGES failed for {name}: {with_config_error:?}, falling back to plain trimesh"
            );
            Collider::try_trimesh(fallback_vertices, fallback_indices)
        }
    };

    match collider_result {
        Ok(collider) => Some((collider, flipped_winding, removed_triangles)),
        Err(error) => {
            error!("[Map collider] Failed to create mesh collider {name}: {error:?}");
            None
        }
    }
}

/// 埋め込まれたプレイヤーの地形回復レイが実行される間隔（固定tick数）。
/// `1` は毎tickチェック（従来の動作）。大きい値ほど低速マシンでの
/// レイキャストを減らせるが、回復検出がわずかに遅れる。
const TERRAIN_RECOVERY_INTERVAL_TICKS: u32 = 4;

pub(super) fn recover_players_inside_terrain(
    mut players: ParamSet<(
        Query<
            (
                Entity,
                &mut Position,
                &mut Transform,
                &mut LinearVelocity,
                Option<&super::scene::PlayerColliderInitialized>,
            ),
            With<Player>,
        >,
        SpatialQuery,
    )>,
    names: Query<&Name>,
    mut recovery_tick: Local<u32>,
) {
    *recovery_tick = recovery_tick.wrapping_add(1);
    if *recovery_tick % TERRAIN_RECOVERY_INTERVAL_TICKS != 0 {
        return;
    }

    let player_positions = players
        .p0()
        .iter()
        .map(|(entity, position, _, velocity, collider_info)| {
            (
                entity,
                position.0,
                velocity.y,
                collider_info.map(|info| info.half_height),
            )
        })
        .collect::<Vec<_>>();
    let mut recoveries = Vec::new();

    for (entity, player_position, vertical_velocity, collider_half_height) in player_positions {
        let half_height = collider_half_height.unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let feet = player_position - Vec3::Y * half_height;
        let ray_origin = feet + Vec3::Y * TERRAIN_RECOVERY_CLEARANCE;
        let filter = SpatialQueryFilter::from_excluded_entities([entity]);
        let hit = ray_debug::cast_ray_predicate(
            &players.p1(),
            ray_origin,
            Dir3::Y,
            TERRAIN_RECOVERY_MAX_DISTANCE,
            true,
            &filter,
            &|collider| names.get(collider).is_ok_and(is_floor),
        );

        if let Some(hit) = hit {
            let floor_y = ray_origin.y + hit.distance;
            if let Some(recovery_y) = terrain_recovery_target(player_position, floor_y, half_height)
            {
                warn!(
                    "[Map collider] Recovered embedded player={entity:?} from y={:.3} to y={recovery_y:.3} half_height={half_height:.3}",
                    player_position.y
                );
                recoveries.push((entity, recovery_y, vertical_velocity.max(0.0)));
            }
        }
    }

    for (entity, recovery_y, vertical_velocity) in recoveries {
        if let Ok((_, mut position, mut transform, mut velocity, _)) = players.p0().get_mut(entity)
        {
            position.0.y = recovery_y;
            transform.translation.y = recovery_y;
            velocity.y = vertical_velocity;
        }
    }
}
fn transform_to_ancestor(
    entity: Entity,
    ancestor: Entity,
    entity_transform: &Transform,
    parents: &Query<(&Transform, &ChildOf)>,
) -> Option<Mat4> {
    let mut transform = Mat4::from_scale_rotation_translation(
        entity_transform.scale,
        entity_transform.rotation,
        entity_transform.translation,
    );
    let mut current = entity;

    loop {
        let (_, child_of) = parents.get(current).ok()?;
        current = child_of.parent();
        if current == ancestor {
            return Some(transform);
        }

        let (parent_transform, _) = parents.get(current).ok()?;
        let parent = Mat4::from_scale_rotation_translation(
            parent_transform.scale,
            parent_transform.rotation,
            parent_transform.translation,
        );
        transform = parent * transform;
    }
}

fn is_under_map_root(entity: Entity, root: Entity, parents: &Query<&ChildOf>) -> bool {
    let mut current = entity;
    loop {
        if current == root {
            return current != entity;
        }

        let Ok(parent) = parents.get(current) else {
            return false;
        };
        current = parent.parent();
    }
}

fn pastel_color(hue: f32) -> Color {
    Color::hsl(hue, 0.38, 0.82)
}

fn random_pastel_color() -> Color {
    pastel_color(random::<f32>() * 360.0)
}

pub(super) fn update_terrain_debug_colors(
    settings: Res<GameSettings>,
    map_roots: Query<Entity, With<MapSceneRoot>>,
    parents: Query<&ChildOf>,
    mut meshes: Query<(
        Entity,
        &MeshMaterial3d<StandardMaterial>,
        Option<&OriginalTerrainMaterial>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
    mut colors_applied: Local<bool>,
) {
    let Ok(map_root) = map_roots.single() else {
        // マーカーはエンティティと共に消えるため、マップルートが無ければ
        // 色付けされたままのものは残っていない。
        *colors_applied = false;
        return;
    };

    // 機能がオフで色付けも残っていない場合、マップルート配下の
    // 全メッシュマテリアルを毎フレーム走査するのをスキップする。
    if !settings.show_terrain_colors && !*colors_applied {
        return;
    }

    let mut any_applied = false;
    for (entity, material_handle, original_material) in &mut meshes {
        if !is_under_map_root(entity, map_root, &parents) {
            continue;
        }

        if settings.show_terrain_colors {
            if original_material.is_some() {
                any_applied = true;
                continue;
            }

            let Some(mut material) = materials.get(&material_handle.0).cloned() else {
                continue;
            };
            material.base_color = random_pastel_color();
            let original_handle = material_handle.0.clone();
            commands.entity(entity).insert((
                OriginalTerrainMaterial(original_handle),
                MeshMaterial3d(materials.add(material)),
            ));
            any_applied = true;
        } else if let Some(original_material) = original_material {
            commands
                .entity(entity)
                .insert(MeshMaterial3d(original_material.0.clone()));
            commands.entity(entity).remove::<OriginalTerrainMaterial>();
        }
    }

    *colors_applied = any_applied;
}

pub(super) fn manage_map_proximity_colliders(
    mut commands: Commands,
    _time: Res<Time>,
    _culling_timer: ResMut<CullingTimer>,
    meshes: Res<Assets<Mesh>>,
    collider_scene: Res<MapColliderScene>,
    mut untracked_mesh_query: Query<
        (Entity, &Mesh3d, &Transform, Option<&Name>),
        (
            Without<MapChunkCulling>,
            Without<Collider>,
            Without<MapColliderSourceProcessed>,
        ),
    >,
    parent_query: Query<(&Transform, &ChildOf)>,
    ancestor_names: Query<&Name>,
) {
    for (entity, mesh3d, transform, name) in untracked_mesh_query.iter_mut() {
        let mut current = entity;
        let mut belongs_to_collision_map = false;
        // 名前に grass_card / _noColider / _noCollider を含むノードは
        // 子孫メッシュも含めて当たり判定を生成しない。
        // Mesh3d エンティティの Name は「メッシュ名.マテリアル名」なので、
        // Blender のオブジェクト名を持つ祖先ノードまで遡って判定する。
        let mut collider_disabled_by_name = false;

        loop {
            if current == collider_scene.0 {
                belongs_to_collision_map = true;
                break;
            }

            if let Ok(ancestor_name) = ancestor_names.get(current) {
                let lower_name = ancestor_name.as_str().to_ascii_lowercase();
                if lower_name.contains("grass_card")
                    || lower_name.contains("nocolider")
                    || lower_name.contains("nocollider")
                {
                    collider_disabled_by_name = true;
                    break;
                }
            }

            let Ok((_, child_of)) = parent_query.get(current) else {
                break;
            };

            current = child_of.parent();
        }

        if collider_disabled_by_name {
            commands.entity(entity).insert(MapColliderSourceProcessed);
            continue;
        }

        if !belongs_to_collision_map {
            continue;
        }

        let Some(entity_to_root) =
            transform_to_ancestor(entity, collider_scene.0, transform, &parent_query)
        else {
            warn!("[Map collider] Could not resolve transform hierarchy for {entity:?}");
            continue;
        };

        let Some(name) = name else {
            continue;
        };

        let Some(mesh) = meshes.get(&mesh3d.0) else {
            continue;
        };

        let Some((mut vertices, indices, _, _)) = mesh_to_trimesh(mesh) else {
            continue;
        };

        if is_moving_platform_collider(name) {
            let Some(collider) = Collider::convex_hull(vertices) else {
                error!("[Map collider] Failed to create solid elevator collider for {name}");
                commands.entity(entity).insert(MapColliderSourceProcessed);
                continue;
            };
            commands.entity(entity).insert(collider);
            info!(
                "[Map collider] Bound solid elevator collider to moving source node={entity:?} triangles={}",
                indices.len()
            );
            continue;
        }

        // メッシュと衝突シーンルートの間の全トランスフォームを頂点に
        // ベイクする。GLTFノードはメッシュのトランスフォームを祖先に置くことがある。
        transform_vertices_to_root(&mut vertices, entity_to_root);
        let triangle_count = indices.len();
        let bounds = vertices.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(minimum, maximum), vertex| (minimum.min(*vertex), maximum.max(*vertex)),
        );
        let Some((collider, flipped_floor_winding, removed_floor_triangles)) =
            build_mesh_collider(name, vertices, indices)
        else {
            commands.entity(entity).insert(MapColliderSourceProcessed);
            continue;
        };

        commands.entity(entity).insert(MapColliderSourceProcessed);
        let collider_name = Name::new(name.as_str().to_owned());
        let gizmo_triangles = collider_triangle_count(&collider);
        commands.spawn((
            collider,
            RigidBody::Static,
            Transform::IDENTITY,
            GlobalTransform::default(),
            ChildOf(collider_scene.0),
            collider_name,
            MapColliderGizmo {
                triangles: gizmo_triangles,
            },
            // LODシステムが距離に応じて collider_color/aabb_color を
            // 更新する。初期状態は全て非表示。
            DebugRender::none(),
        ));
        if is_floor(name) {
            debug!(
                "[Map collider] Ready floor={name} source_triangles={triangle_count} retained={} removed_internal_or_downward={removed_floor_triangles} local_y=[{:.3},{:.3}] winding_flipped={flipped_floor_winding}",
                triangle_count - removed_floor_triangles,
                bounds.0.y,
                bounds.1.y
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::{AssetApp, AssetPlugin};

    #[test]
    fn random_pastel_colors_are_soft_and_hue_distinct() {
        let color_a = pastel_color(0.0);
        let color_b = pastel_color(180.0);

        assert_ne!(color_a, color_b);
        assert_eq!(color_a, Color::hsl(0.0, 0.38, 0.82));
    }

    #[test]
    fn terrain_meshes_use_triangle_colliders_instead_of_convex_hulls() {
        assert!(is_floor(&Name::new("Landscape.004")));
        assert!(is_floor(&Name::new("Landscape.010")));
        assert!(is_floor(&Name::new("geometry_520")));
        assert!(is_floor(&Name::new("geometry_521")));
        assert!(is_floor(&Name::new("stone_arena31_mesh")));
        assert!(!is_floor(&Name::new("stone_arena01_mesh")));
        assert!(!is_floor(&Name::new("stone_arena32_mesh")));
        assert!(!is_floor(&Name::new("stone_shared_mesh.002")));
        assert!(!is_floor(&Name::new("building_wall")));
    }

    #[test]
    fn floor_heightfield_simplification_reduces_dense_mesh() {
        // 101x101グリッド = 20000三角形のうねり地形を生成する。
        // TARGET_CELLS=3600 では出力が入力の半分を切る必要があるため、
        // 実際のマップメッシュ(1.3万〜1.9万枚)と同程度の密度にする。
        let n = 101usize;
        let mut vertices = Vec::with_capacity(n * n);
        let mut indices = Vec::with_capacity((n - 1) * (n - 1) * 2);
        for j in 0..n {
            for i in 0..n {
                let x = i as f32 * 0.5;
                let z = j as f32 * 0.5;
                let y = (x * 0.7).sin() * 0.05 + (z * 0.9).cos() * 0.05 - 9.0;
                vertices.push(Vec3::new(x, y, z));
            }
        }
        for j in 0..n - 1 {
            for i in 0..n - 1 {
                let a = (j * n + i) as u32;
                let b = (j * n + i + 1) as u32;
                let c = ((j + 1) * n + i) as u32;
                let d = ((j + 1) * n + i + 1) as u32;
                // +Y向きの巻き順
                indices.push([a, d, b]);
                indices.push([a, c, d]);
            }
        }
        assert!(indices.len() > FLOOR_HEIGHTFIELD_MIN_SOURCE_TRIS);

        let (out_vertices, out_indices) =
            simplify_floor_heightfield(&vertices, &indices).expect("dense floor should simplify");

        assert!(out_indices.len() < indices.len() / 2);
        // 出力頂点の高さは元の範囲から大きく外れない。
        for v in &out_vertices {
            assert!(v.y > -9.2 && v.y < -8.8, "unexpected height {}", v.y);
        }
        // 平坦な高密度メッシュも三角形数は減り、
        // 高さは0のまま保たれる。
        let mut flat_vertices = Vec::new();
        let mut flat_indices = Vec::new();
        for j in 0..101usize {
            for i in 0..101usize {
                flat_vertices.push(Vec3::new(i as f32 * 0.5, 0.0, j as f32 * 0.5));
            }
        }
        for j in 0..100usize {
            for i in 0..100usize {
                let a = (j * 101 + i) as u32;
                let b = (j * 101 + i + 1) as u32;
                let c = ((j + 1) * 101 + i) as u32;
                let d = ((j + 1) * 101 + i + 1) as u32;
                flat_indices.push([a, d, b]);
                flat_indices.push([a, c, d]);
            }
        }
        assert!(flat_indices.len() > FLOOR_HEIGHTFIELD_MIN_SOURCE_TRIS);
        let (flat_out_vertices, flat_out_indices) =
            simplify_floor_heightfield(&flat_vertices, &flat_indices)
                .expect("flat dense mesh should also simplify");
        assert!(flat_out_indices.len() < flat_indices.len());
        assert!(flat_out_vertices.iter().all(|v| v.y == 0.0));
    }

    #[test]
    fn floor_heightfield_preserves_large_holes() {
        // 中央に大きな穴のある101x101グリッド(穴の三角形は生成しない)。
        // 高さ場簡略化後も穴は残り、見た目に地面がない場所へ
        // コライダーが生成されないことを確認する。
        let n = 101usize;
        let mut vertices = Vec::with_capacity(n * n);
        let mut indices = Vec::new();
        for j in 0..n {
            for i in 0..n {
                vertices.push(Vec3::new(i as f32 * 0.5, 0.0, j as f32 * 0.5));
            }
        }
        for j in 0..n - 1 {
            for i in 0..n - 1 {
                // セル(20..80)を穴にする(x,z = 10..40 の30m四方)。
                if (20..80).contains(&i) && (20..80).contains(&j) {
                    continue;
                }
                let a = (j * n + i) as u32;
                let b = (j * n + i + 1) as u32;
                let c = ((j + 1) * n + i) as u32;
                let d = ((j + 1) * n + i + 1) as u32;
                indices.push([a, d, b]);
                indices.push([a, c, d]);
            }
        }
        assert!(indices.len() > FLOOR_HEIGHTFIELD_MIN_SOURCE_TRIS);

        let (out_vertices, out_indices) =
            simplify_floor_heightfield(&vertices, &indices).expect("holed floor should simplify");

        // 穴の中心部(セル換算で十分内側)に頂点が残っていないこと。
        // NaN補完は境界の数セルに限定されるため、穴の奥は未カバーのまま。
        let hole_min = 20.0 * 0.5 + 3.0;
        let hole_max = 80.0 * 0.5 - 3.0;
        let offenders: Vec<_> = out_vertices
            .iter()
            .filter(|v| {
                v.x > hole_min && v.x < hole_max && v.z > hole_min && v.z < hole_max
            })
            .collect();
        assert!(
            offenders.is_empty(),
            "heightfield filled a hole that should stay open: {offenders:?} ({} total vertices)",
            out_vertices.len()
        );
        assert!(!out_indices.is_empty());
    }

    #[test]
    fn floor_heightfield_does_not_extend_beyond_mesh_edges() {
        // 左半分だけに三角形がある101x101グリッド。
        // 簡略化後の高さ場がメッシュの外側(右半分)へ
        // はみ出したコライダーを生成しないことを確認する。
        let n = 101usize;
        let mut vertices = Vec::with_capacity(n * n);
        let mut indices = Vec::new();
        for j in 0..n {
            for i in 0..n {
                vertices.push(Vec3::new(i as f32 * 0.5, 0.0, j as f32 * 0.5));
            }
        }
        for j in 0..n - 1 {
            for i in 0..n - 1 {
                // x < 25.0 の領域だけ残す(セルindex 50 = x=25.0まで)。
                if i >= 50 {
                    continue;
                }
                let a = (j * n + i) as u32;
                let b = (j * n + i + 1) as u32;
                let c = ((j + 1) * n + i) as u32;
                let d = ((j + 1) * n + i + 1) as u32;
                indices.push([a, d, b]);
                indices.push([a, c, d]);
            }
        }
        assert!(indices.len() > FLOOR_HEIGHTFIELD_MIN_SOURCE_TRIS);

        let (out_vertices, out_indices) =
            simplify_floor_heightfield(&vertices, &indices).expect("half floor should simplify");

        // メッシュ端(x=25.0)から大きく外れた頂点がないこと。
        // セルサイズは 50/60≈0.833 なので、境界のセル1枚分の
        // 誤差は許容し、それ以上のはみ出しを検出する。
        assert!(
            out_vertices.iter().all(|v| v.x <= 25.0 + 0.833 * 1.5),
            "heightfield extended beyond the mesh edge: max_x={}",
            out_vertices.iter().map(|v| v.x).fold(f32::MIN, f32::max)
        );
        assert!(!out_indices.is_empty());
    }

    #[test]
    fn elevator_collider_stays_on_the_source_node_for_platform_reparenting() {
        assert!(is_moving_platform_collider(&Name::new("elevator")));
        assert!(!is_moving_platform_collider(&Name::new(
            "MapCollider/elevator"
        )));
        assert!(!is_moving_platform_collider(&Name::new("goal")));
    }

    #[test]
    fn elevator_convex_collider_stops_a_rider_approaching_from_below() {
        let vertices = vec![
            Vec3::new(-1.0, -1.0, -1.0),
            Vec3::new(1.0, -1.0, -1.0),
            Vec3::new(1.0, 1.0, -1.0),
            Vec3::new(-1.0, 1.0, -1.0),
            Vec3::new(-1.0, -1.0, 1.0),
            Vec3::new(1.0, -1.0, 1.0),
            Vec3::new(1.0, 1.0, 1.0),
            Vec3::new(-1.0, 1.0, 1.0),
        ];
        let collider = Collider::convex_hull(vertices).expect("elevator platform should be solid");

        let hit = collider
            .cast_ray(
                Vec3::ZERO,
                Quat::IDENTITY,
                Vec3::new(0.0, -2.0, 0.0),
                Vec3::Y,
                3.0,
                true,
            )
            .expect("solid elevator collider should stop an upward approach");

        assert!((hit.0 - 1.0).abs() < 0.001);
    }

    #[test]
    fn mirrored_floor_collider_matches_surface_and_casts_upward_ray() {
        let source_vertices = [
            Vec3::new(-1.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
        ];
        let mut indices = vec![[0, 1, 2]];
        let parent_transform =
            Transform::from_xyz(0.0, -8.5, 0.0).with_scale(Vec3::new(-2.0, -3.0, -4.0));
        let mesh_transform = Transform::IDENTITY;
        let transform = Mat4::from_scale_rotation_translation(
            parent_transform.scale,
            parent_transform.rotation,
            parent_transform.translation,
        ) * Mat4::from_scale_rotation_translation(
            mesh_transform.scale,
            mesh_transform.rotation,
            mesh_transform.translation,
        );
        let mut vertices = source_vertices;

        transform_vertices_to_root(&mut vertices, transform);
        let (flipped, removed) = orient_floor_trimesh_up(&vertices, &mut indices);
        assert!(flipped);
        assert_eq!(removed, 0);
        let [a, b, c] = indices[0].map(|index| vertices[index as usize]);
        assert!((b - a).cross(c - a).y > 0.0);
        for (source, baked) in source_vertices.into_iter().zip(vertices) {
            assert_eq!(baked, transform.transform_point3(source));
        }

        let collider = Collider::try_trimesh(vertices.to_vec(), indices.to_vec())
            .expect("mirrored floor mesh should create a collider");

        let hit = collider
            .cast_ray(
                Vec3::ZERO,
                Quat::IDENTITY,
                Vec3::new(0.0, -7.5, 0.0),
                Vec3::NEG_Y,
                2.0,
                true,
            )
            .expect("downward ray should hit the mirrored floor");

        assert!(hit.1.y > 0.5);
        assert!((hit.0 - 1.0).abs() < 0.001);
    }

    #[test]
    fn gate_arch_mesh_collider_keeps_the_opening_passable() {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut add_box = |min: Vec3, max: Vec3| {
            let first = vertices.len() as u32;
            vertices.extend([
                Vec3::new(min.x, min.y, min.z),
                Vec3::new(max.x, min.y, min.z),
                Vec3::new(max.x, max.y, min.z),
                Vec3::new(min.x, max.y, min.z),
                Vec3::new(min.x, min.y, max.z),
                Vec3::new(max.x, min.y, max.z),
                Vec3::new(max.x, max.y, max.z),
                Vec3::new(min.x, max.y, max.z),
            ]);
            indices.extend(
                [
                    [0, 2, 1],
                    [0, 3, 2],
                    [4, 5, 6],
                    [4, 6, 7],
                    [0, 4, 7],
                    [0, 7, 3],
                    [1, 2, 6],
                    [1, 6, 5],
                    [0, 1, 5],
                    [0, 5, 4],
                    [3, 7, 6],
                    [3, 6, 2],
                ]
                .map(|triangle| triangle.map(|index| index + first)),
            );
        };

        add_box(Vec3::new(-1.0, 0.0, -0.1), Vec3::new(-0.56, 2.0, 0.1));
        add_box(Vec3::new(0.56, 0.0, -0.1), Vec3::new(1.0, 2.0, 0.1));
        add_box(Vec3::new(-0.55, 1.61, -0.1), Vec3::new(0.55, 2.0, 0.1));
        drop(add_box);

        let ray_origin = Vec3::new(0.0, 1.0, -1.0);
        let mesh_collider = build_mesh_collider(&Name::new("GateArch"), vertices.clone(), indices)
            .expect("gate arch triangle mesh should build")
            .0;
        assert!(
            mesh_collider
                .cast_ray(Vec3::ZERO, Quat::IDENTITY, ray_origin, Vec3::Z, 2.0, true,)
                .is_none(),
            "triangle mesh should leave the gate opening clear"
        );

        let convex_hull =
            Collider::convex_hull(vertices).expect("gate geometry should form a convex hull");
        assert!(
            convex_hull
                .cast_ray(Vec3::ZERO, Quat::IDENTITY, ray_origin, Vec3::Z, 2.0, true,)
                .is_some(),
            "convex hull would incorrectly block the gate opening"
        );
    }

    #[test]
    fn floor_collider_can_find_surface_from_beneath() {
        let vertices = vec![
            Vec3::new(-1.0, -8.5, -1.0),
            Vec3::new(1.0, -8.5, -1.0),
            Vec3::new(1.0, -8.5, 1.0),
            Vec3::new(-1.0, -8.5, 1.0),
        ];
        let mut indices = vec![[0, 1, 2], [0, 2, 3]];
        let (flipped, removed) = orient_floor_trimesh_up(&vertices, &mut indices);
        assert!(flipped);
        assert_eq!(removed, 0);

        let collider =
            Collider::try_trimesh(vertices, indices).expect("top surface should be collidable");
        let hit = collider
            .cast_ray(
                Vec3::ZERO,
                Quat::IDENTITY,
                Vec3::new(0.0, -12.5, 0.0),
                Vec3::Y,
                10.0,
                true,
            )
            .expect("an embedded player should be able to find the surface overhead");

        assert!((hit.0 - 4.0).abs() < 0.001);
    }

    #[test]
    fn floor_collider_discards_the_underside_of_a_closed_terrain_mesh() {
        let vertices = vec![
            Vec3::new(-1.0, 0.0, -1.0),
            Vec3::new(1.0, 0.0, -1.0),
            Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(-1.0, 0.0, 1.0),
            Vec3::new(-1.0, -1.0, -1.0),
            Vec3::new(1.0, -1.0, -1.0),
            Vec3::new(1.0, -1.0, 1.0),
            Vec3::new(-1.0, -1.0, 1.0),
        ];
        let mut indices = vec![[0, 1, 2], [0, 2, 3], [4, 6, 5], [4, 7, 6]];

        let (flipped, removed) = orient_floor_trimesh_up(&vertices, &mut indices);

        assert!(flipped);
        assert_eq!(removed, 2);
        assert_eq!(indices.len(), 2);
        for triangle in &indices {
            let [a, b, c] = triangle.map(|index| vertices[index as usize]);
            assert!((b - a).cross(c - a).y > 0.0);
            assert_eq!(a.y, 0.0);
            assert_eq!(b.y, 0.0);
            assert_eq!(c.y, 0.0);
        }

        let collider =
            Collider::try_trimesh(vertices, indices).expect("top surface should be collidable");
        let hit = collider
            .cast_ray(
                Vec3::ZERO,
                Quat::IDENTITY,
                Vec3::new(0.0, 1.0, 0.0),
                Vec3::NEG_Y,
                2.0,
                true,
            )
            .expect("top surface should be ray castable");
        assert!((hit.0 - 1.0).abs() < 0.001);
    }

    #[test]
    fn embedded_player_recovery_moves_player_above_surface() {
        let half_height = PLAYER_COLLIDER_HALF_HEIGHT;

        let player_position = Vec3::new(0.0, -12.43, 0.0);
        let recovery_y = terrain_recovery_target(player_position, -8.54, half_height).unwrap();

        // floor_y + half_height + TERRAIN_RECOVERY_CLEARANCE
        // = -8.54 + 0.546 + 0.02 = -7.974
        assert!((recovery_y - (-7.974)).abs() < 0.001);

        // 足元が床より上(埋まっていない)なら回復しない。
        // feet = -7.9 - 0.546 = -8.446 > floor_y -8.54
        assert_eq!(
            terrain_recovery_target(Vec3::new(0.0, -7.9, 0.0), -8.54, half_height),
            None
        );

        assert_eq!(
            terrain_recovery_target(Vec3::new(0.0, -30.0, 0.0), -8.54, half_height),
            None
        );
    }

    #[test]
    fn terrain_debug_colors_are_per_mesh_and_restore_original_materials() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .init_asset::<StandardMaterial>();

        let original_material = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::srgb(0.2, 0.3, 0.4),
                ..default()
            });
        let root = app.world_mut().spawn(MapSceneRoot).id();
        let first = app
            .world_mut()
            .spawn((ChildOf(root), MeshMaterial3d(original_material.clone())))
            .id();
        let second = app
            .world_mut()
            .spawn((ChildOf(root), MeshMaterial3d(original_material.clone())))
            .id();
        let outside_map = app
            .world_mut()
            .spawn(MeshMaterial3d(original_material.clone()))
            .id();
        app.insert_resource(GameSettings {
            show_terrain_colors: true,
            ..default()
        })
        .add_systems(Update, update_terrain_debug_colors);

        app.update();

        let first_debug_material = app
            .world()
            .get::<MeshMaterial3d<StandardMaterial>>(first)
            .unwrap()
            .0
            .clone();
        let second_debug_material = app
            .world()
            .get::<MeshMaterial3d<StandardMaterial>>(second)
            .unwrap()
            .0
            .clone();
        assert_ne!(first_debug_material, original_material);
        assert_ne!(second_debug_material, original_material);
        assert_ne!(first_debug_material, second_debug_material);
        assert!(app.world().get::<OriginalTerrainMaterial>(first).is_some());
        assert_eq!(
            app.world()
                .get::<MeshMaterial3d<StandardMaterial>>(outside_map)
                .unwrap()
                .0,
            original_material
        );
        assert_eq!(
            app.world()
                .resource::<Assets<StandardMaterial>>()
                .get(&original_material)
                .unwrap()
                .base_color,
            Color::srgb(0.2, 0.3, 0.4)
        );

        app.world_mut()
            .resource_mut::<GameSettings>()
            .show_terrain_colors = false;
        app.update();

        for entity in [first, second] {
            assert_eq!(
                app.world()
                    .get::<MeshMaterial3d<StandardMaterial>>(entity)
                    .unwrap()
                    .0,
                original_material
            );
            assert!(app.world().get::<OriginalTerrainMaterial>(entity).is_none());
        }
    }
}
