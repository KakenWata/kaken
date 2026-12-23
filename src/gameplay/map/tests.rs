//! `map` モジュールのユニットテスト（旧 `map.rs` 末尾の `mod tests` を移動）。

use super::colliders::{
    FLOOR_HEIGHTFIELD_MIN_SOURCE_TRIS, build_mesh_collider, is_moving_platform_collider,
    orient_floor_trimesh_up, simplify_floor_heightfield, transform_vertices_to_root,
};
use super::debug::pastel_color;
use super::recovery::terrain_recovery_target;
use super::*;
use crate::gameplay::constants::PLAYER_COLLIDER_HALF_HEIGHT;
use crate::menu::settings::GameSettings;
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
        .filter(|v| v.x > hole_min && v.x < hole_max && v.z > hole_min && v.z < hole_max)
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
