//! Procedural high-density mesh generators for the Hero Core VFX layer.
//!
//! Every generator returns a `bevy::mesh::Mesh` with POSITION / NORMAL /
//! UV_0 / indices already inserted, ready for `Assets<Mesh>`.
//!
//! UV contracts (consumed by the stylized_* WGSL shaders):
//! - `slash_ribbon_mesh`: u = arc progress 0..1 (tail -> tip),
//!   v = band thickness 0..1 (0.5 = center line).
//! - `shockwave_dome_mesh` / `flare_disc_mesh`: u = polar angle 0..1,
//!   v = radius 0..1 (0 = center, 1 = rim).
//!
//! All meshes are authored in the XY plane facing +Z (Bevy convention);
//! callers orient them with `Transform`. Blender +Z-up sources must be
//! rotated -90 deg around X on import (see `blender_pipeline` docs).

use bevy::asset::RenderAssetUsages;
use bevy::mesh::Indices;
use bevy::prelude::*;
use bevy::render::render_resource::PrimitiveTopology;

fn empty_mesh() -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
}

/// Numeric smooth normals for a parametric grid.
/// `f(u, v)` maps unit square coordinates to a position.
fn parametric_normals(
    f: impl Fn(f32, f32) -> Vec3,
    nu: usize,
    nv: usize,
) -> Vec<Vec3> {
    let mut normals = Vec::with_capacity((nu + 1) * (nv + 1));
    for i in 0..=nu {
        for j in 0..=nv {
            let u = i as f32 / nu as f32;
            let v = j as f32 / nv as f32;
            let up = ((i + 1).min(nu)) as f32 / nu as f32;
            let um = (i.saturating_sub(1)) as f32 / nu as f32;
            let vp = ((j + 1).min(nv)) as f32 / nv as f32;
            let vm = (j.saturating_sub(1)) as f32 / nv as f32;
            let du = (f(up, v) - f(um, v)) / ((up - um).max(1e-6));
            let dv = (f(u, vp) - f(u, vm)) / ((vp - vm).max(1e-6));
            normals.push(du.cross(dv).normalize_or(Vec3::Z));
        }
    }
    normals
}

fn grid_indices(nu: usize, nv: usize) -> Vec<u32> {
    let mut indices = Vec::with_capacity(nu * nv * 6);
    for i in 0..nu {
        for j in 0..nv {
            let a = (i * (nv + 1) + j) as u32;
            let b = ((i + 1) * (nv + 1) + j) as u32;
            let c = ((i + 1) * (nv + 1) + j + 1) as u32;
            let d = (i * (nv + 1) + j + 1) as u32;
            indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
    indices
}

/// Curved crescent slash ribbon.
///
/// The ribbon is a circular arc band: `arc_deg` is the sweep angle,
/// `inner_radius`/`outer_radius` bound the band thickness radially.
/// `twist` adds an S-curve displacement along local Z proportional to
/// the across-band coordinate, giving the slash a dynamic 3D curl.
/// `camber` bows the whole ribbon along Z (positive = toward camera).
#[allow(clippy::too_many_arguments)]
pub fn slash_ribbon_mesh(
    arc_deg: f32,
    inner_radius: f32,
    outer_radius: f32,
    arc_segments: usize,
    width_segments: usize,
    twist: f32,
    camber: f32,
) -> Mesh {
    let arc = arc_deg.to_radians();
    let nu = arc_segments.max(2);
    let nv = width_segments.max(1);

    // Parametric position: u = angle fraction, v = radial fraction.
    let f = |u: f32, v: f32| -> Vec3 {
        let a = (u - 0.5) * arc;
        let r = inner_radius + (outer_radius - inner_radius) * v;
        let across = v - 0.5;
        let z = twist * across * (a / arc).sin() * 2.0
            + camber * (a / arc).sin() * (1.0 - across * across * 4.0);
        Vec3::new(a.cos() * r, a.sin() * r, z)
    };

    let mut positions = Vec::with_capacity((nu + 1) * (nv + 1));
    let mut uvs = Vec::with_capacity((nu + 1) * (nv + 1));
    for i in 0..=nu {
        for j in 0..=nv {
            let u = i as f32 / nu as f32;
            let v = j as f32 / nv as f32;
            positions.push(f(u, v));
            uvs.push([u, v]);
        }
    }
    let normals = parametric_normals(f, nu, nv);

    empty_mesh()
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(grid_indices(nu, nv)))
}

/// Polar dome / disc mesh shared by shockwave and impact flare.
/// `height` > 0 produces a dome (paraboloid), 0 produces a flat disc.
/// UV encodes polar coordinates: u = angle/2pi, v = radius fraction.
fn polar_mesh(radius: f32, rings: usize, segments: usize, height: f32) -> Mesh {
    let nr = rings.max(2);
    let ns = segments.max(8);

    // Grid layout: i = ring index (radius fraction 0..1),
    //               j = segment index (angle fraction 0..1).
    // Emitted UV contract: u = angle/2pi, v = radius fraction.
    let mut positions = Vec::with_capacity((nr + 1) * (ns + 1));
    let mut uvs = Vec::with_capacity((nr + 1) * (ns + 1));
    for i in 0..=nr {
        for j in 0..=ns {
            let ru = i as f32 / nr as f32; // radius fraction
            let av = j as f32 / ns as f32; // angle fraction
            let theta = av * std::f32::consts::TAU;
            let r = ru * radius;
            // Paraboloid dome: y = height * (1 - v^2), flat at rim.
            let y = height * (1.0 - ru * ru);
            positions.push(Vec3::new(theta.cos() * r, y, theta.sin() * r));
            uvs.push([av, ru]);
        }
    }
    let g = |ru: f32, av: f32| -> Vec3 {
        let theta = av * std::f32::consts::TAU;
        let r = ru * radius;
        let y = height * (1.0 - ru * ru);
        Vec3::new(theta.cos() * r, y, theta.sin() * r)
    };
    let normals = parametric_normals(g, nr, ns);

    empty_mesh()
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(grid_indices(nr, ns)))
}

/// Expanding shockwave dome. `height` controls the dome bulge;
/// `radius` is the maximum world-space radius at v = 1.
pub fn shockwave_dome_mesh(
    radius: f32,
    rings: usize,
    segments: usize,
    height: f32,
) -> Mesh {
    polar_mesh(radius, rings, segments, height)
}

/// Flat polar disc for the impact flare (same UV contract as the dome).
pub fn flare_disc_mesh(segments: usize, rings: usize, radius: f32) -> Mesh {
    polar_mesh(radius, rings, segments, 0.0)
}

/// Subdivided polar card for VAT/procedural fire shaders.
/// Dense polar grid gives the domain-warped FBM enough vertices to
/// silhouette organic flame shapes; UV encodes polar coordinates.
pub fn fire_card_mesh(radius: f32, rings: usize, segments: usize) -> Mesh {
    polar_mesh(radius, rings, segments, 0.0)
}

/// Flat grid card whose UV.x encodes the vertex index for VAT
/// reconstruction (`stylized_fire_vat.wgsl` mode 1).
///
/// Vertex order is `iy * (nu + 1) + ix` (x fastest) and positions lie
/// in the local XY plane — identical to the grid authored by
/// `tools/make_fire_vat_demo.py`, so baked VAT texels line up 1:1.
/// `size` is the full width/height of the card.
/// UV contract: `uv.x = (vertex_index + 0.5) / vertex_count`,
/// `uv.y = iy / nv` (row gradient for the fragment noise field).
pub fn vat_fire_card_mesh(size: f32, nu: usize, nv: usize) -> Mesh {
    let nu = nu.max(1);
    let nv = nv.max(1);
    let vcount = (nu + 1) * (nv + 1);
    let mut positions = Vec::with_capacity(vcount);
    let mut normals = Vec::with_capacity(vcount);
    let mut uvs = Vec::with_capacity(vcount);
    for iy in 0..=nv {
        for ix in 0..=nu {
            let x = (ix as f32 / nu as f32 - 0.5) * size;
            let y = (iy as f32 / nv as f32 - 0.5) * size;
            positions.push(Vec3::new(x, y, 0.0));
            normals.push(Vec3::Z);
            uvs.push([
                ((iy * (nu + 1) + ix) as f32 + 0.5) / vcount as f32,
                iy as f32 / nv as f32,
            ]);
        }
    }
    empty_mesh()
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        // grid_indices(a, b) emits idx = i*(b+1)+j; we need
        // idx = iy*(nu+1)+ix so pass (nv, nu).
        .with_inserted_indices(Indices::U32(grid_indices(nv, nu)))
}

/// N thin shard blades arranged radially for impact "burst spikes".
/// Each shard is a flat diamond blade (two triangles, double-sided via
/// material cull_mode). `length` is tip distance, `root` the base
/// distance from center, `half_width` the blade half-thickness in-plane,
/// `thickness` the out-of-plane depth.
#[allow(clippy::too_many_arguments)]
pub fn burst_spikes_mesh(
    count: usize,
    length: f32,
    root: f32,
    half_width: f32,
    thickness: f32,
) -> Mesh {
    let n = count.max(2);
    let t = thickness * 0.5;
    let mut positions = Vec::with_capacity(n * 12);
    let mut normals = Vec::with_capacity(n * 12);
    let mut uvs = Vec::with_capacity(n * 12);
    let mut indices = Vec::with_capacity(n * 12);

    for i in 0..n {
        let theta = (i as f32 / n as f32) * std::f32::consts::TAU;
        let dir = Vec3::new(theta.cos(), theta.sin(), 0.0);
        let side = Vec3::new(-theta.sin(), theta.cos(), 0.0);
        let base = i as u32 * 12;
        // Per shard: front quad (2 tris) + back quad (2 tris), 4 verts each.
        // v0/v1 = root corners, v2 = tip, duplicated for front/back.
        let root_l = dir * root - side * half_width;
        let root_r = dir * root + side * half_width;
        let tip = dir * length;
        let front = [
            root_l + Vec3::Z * t,
            tip + Vec3::Z * t,
            root_r + Vec3::Z * t,
        ];
        let back = [
            root_l - Vec3::Z * t,
            root_r - Vec3::Z * t,
            tip - Vec3::Z * t,
        ];
        for p in front.iter().chain(back.iter()) {
            positions.push(*p);
            normals.push(Vec3::Z);
            uvs.push([0.5, 0.5]);
        }
        // front: 0,1,2 ; back: 3,4,5 (winding irrelevant, double-sided)
        indices.extend_from_slice(&[base, base + 1, base + 2, base + 3, base + 4, base + 5]);
    }

    empty_mesh()
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// Tapered ribbon strip along a blade segment (sword trail / slash base).
/// `base`/`tip` are local-space endpoints; `width_root`/`width_tip` are
/// full widths at each end. `normal_hint` orients the ribbon plane.
/// Returns a strip with `segments + 1` rings, uv.x = 0..1 along blade,
/// uv.y = 0/1 across.
pub fn blade_ribbon_mesh(
    base: Vec3,
    tip: Vec3,
    width_root: f32,
    width_tip: f32,
    segments: usize,
    normal_hint: Vec3,
) -> Mesh {
    let n = segments.max(1);
    let blade_dir = (tip - base).normalize_or(Vec3::Z);
    let side = blade_dir
        .cross(normal_hint.normalize_or(Vec3::Y))
        .normalize_or(Vec3::X);

    let mut positions = Vec::with_capacity((n + 1) * 2);
    let mut normals = Vec::with_capacity((n + 1) * 2);
    let mut uvs = Vec::with_capacity((n + 1) * 2);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let center = base.lerp(tip, t);
        let half_w = width_root.lerp(width_tip, t) * 0.5;
        positions.push(center - side * half_w);
        positions.push(center + side * half_w);
        normals.push(normal_hint.normalize_or(Vec3::Y));
        normals.push(normal_hint.normalize_or(Vec3::Y));
        uvs.push([t, 0.0]);
        uvs.push([t, 1.0]);
    }
    let mut indices = Vec::with_capacity(n * 6);
    for i in 0..n {
        let a = (i * 2) as u32;
        let b = a + 1;
        let c = a + 2;
        let d = a + 3;
        indices.extend_from_slice(&[a, b, d, a, d, c]);
    }

    empty_mesh()
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slash_ribbon_has_expected_attributes() {
        let mesh = slash_ribbon_mesh(120.0, 1.0, 2.0, 24, 4, 0.3, 0.1);
        assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_POSITION));
        assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_NORMAL));
        assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_UV_0));
        assert!(mesh.indices().is_some());
        let pos = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        // (arc_segments+1) * (width_segments+1) vertices.
        assert_eq!(pos.len(), 25 * 5);
    }

    #[test]
    fn shockwave_dome_uv_is_polar() {
        let mesh = shockwave_dome_mesh(2.0, 8, 16, 0.5);
        let uvs = mesh.attribute(Mesh::ATTRIBUTE_UV_0).unwrap();
        assert_eq!(uvs.len(), 9 * 17);
        // Center ring (v=0) and rim ring (v=1) exist.
        if let bevy::mesh::VertexAttributeValues::Float32x2(data) = uvs {
            assert_eq!(data[0][1], 0.0);
        } else {
            panic!("unexpected uv attribute type");
        }
    }

    #[test]
    fn burst_spikes_count_matches() {
        let mesh = burst_spikes_mesh(8, 2.0, 0.4, 0.08, 0.02);
        let pos = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        // 6 verts per spike (3 front + 3 back).
        assert_eq!(pos.len(), 48);
    }

    #[test]
    fn blade_ribbon_is_tapered_strip() {
        let mesh = blade_ribbon_mesh(Vec3::ZERO, Vec3::Z, 0.2, 0.05, 8, Vec3::Y);
        let pos = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        assert_eq!(pos.len(), 18);
    }
}
