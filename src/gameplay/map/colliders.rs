//! マップメッシュから物理コライダーを生成する純粋ロジック。
//!
//! - `is_floor` / `is_moving_platform_collider`: コライダー種別の判定
//! - `orient_floor_trimesh_up`: 床メッシュの巻き順矯正と下面三角形の除去
//! - `simplify_floor_heightfield`: 高密度床メッシュの高さ場簡略化（現在無効）
//! - `build_mesh_collider`: trimesh/convex のフォールバック付き生成

use super::*;

/// カメラからこの距離より遠いマップコライダーは gizmo を描かない。
/// （`update_map_collider_gizmo_lod` 側の定数は debug.rs にある）

pub(in crate::gameplay) fn is_floor(name: &Name) -> bool {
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

pub(super) fn is_moving_platform_collider(name: &Name) -> bool {
    name.as_str() == "elevator"
}

pub(super) fn transform_vertices_to_root(vertices: &mut [Vec3], transform: Mat4) {
    for vertex in vertices {
        *vertex = transform.transform_point3(*vertex);
    }
}

pub(super) fn orient_floor_trimesh_up(
    vertices: &[Vec3],
    indices: &mut Vec<[u32; 3]>,
) -> (bool, usize) {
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
pub(super) const FLOOR_HEIGHTFIELD_MIN_SOURCE_TRIS: usize = 4000;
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
pub(super) fn simplify_floor_heightfield(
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

        let tri_min = Vec2::new(a.x.min(b.x).min(c.x), a.z.min(b.z).min(c.z));
        let tri_max = Vec2::new(a.x.max(b.x).max(c.x), a.z.max(b.z).max(c.z));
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
        info!(
            "[Map collider] Heightfield coverage too sparse ({covered}/{}), keeping original mesh",
            nx * nz
        );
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
                let p = [corner_pos(0), corner_pos(1), corner_pos(2), corner_pos(3)];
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
                    emit(
                        [0, 1, 3],
                        &heights,
                        &mut vertex_map,
                        &mut out_vertices,
                        &mut out_indices,
                    );
                    emit(
                        [0, 3, 2],
                        &heights,
                        &mut vertex_map,
                        &mut out_vertices,
                        &mut out_indices,
                    );
                } else {
                    emit(
                        [0, 1, 2],
                        &heights,
                        &mut vertex_map,
                        &mut out_vertices,
                        &mut out_indices,
                    );
                    emit(
                        [1, 3, 2],
                        &heights,
                        &mut vertex_map,
                        &mut out_vertices,
                        &mut out_indices,
                    );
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

pub(super) fn build_mesh_collider(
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
    let collider_result =
        Collider::try_trimesh_with_config(vertices, indices, TrimeshFlags::FIX_INTERNAL_EDGES);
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

pub(super) fn collider_triangle_count(collider: &Collider) -> u32 {
    match collider.shape().as_typed_shape() {
        avian3d::parry::shape::TypedShape::TriMesh(tri) => tri.indices().len() as u32,
        _ => 0,
    }
}
