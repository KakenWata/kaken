//! マップGLBのロード・コライダー生成・チャンクカリング・
//! 地形デバッグ表示・埋め込みプレイヤー回復。
//!
//! 旧 `map.rs`（約1500行）を責務ごとに分割したモジュール群。
//! - `colliders`: メッシュ→trimesh/高さ場コライダー生成の純粋ロジック
//! - `proximity`: 近接コリジョンマップへのコライダー自動バインド
//! - `recovery`: 地形に埋まったプレイヤーの押し出し回復
//! - `debug`: Collider Debug / 地形色デバッグのLOD・色付け
//! - `tests`: 上記のユニットテスト

use super::*;

mod colliders;
mod debug;
mod proximity;
mod recovery;
#[cfg(test)]
mod tests;

pub(super) use colliders::is_floor;
pub(super) use debug::{update_map_collider_gizmo_lod, update_terrain_debug_colors};
pub(super) use proximity::manage_map_proximity_colliders;
pub(super) use recovery::recover_players_inside_terrain;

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
