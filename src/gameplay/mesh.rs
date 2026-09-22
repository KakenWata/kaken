use bevy::prelude::*;

/// Convert a Bevy mesh to trimesh data for physics colliders
pub fn mesh_to_trimesh(mesh: &Mesh) -> Option<(Vec<Vec3>, Vec<[u32; 3]>, Vec3, Vec3)> {
    let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?;
    let positions = match positions {
        bevy::render::mesh::VertexAttributeValues::Float32x3(positions) => positions
            .iter()
            .map(|[x, y, z]| Vec3::new(*x, *y, *z))
            .collect::<Vec<_>>(),
        _ => return None,
    };

    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    for pos in &positions {
        min = min.min(*pos);
        max = max.max(*pos);
    }
    let center = (min + max) * 0.5;
    let half_extents = (max - min) * 0.5;

    let indices = match mesh.indices() {
        Some(bevy::render::mesh::Indices::U16(indices)) => indices
            .chunks(3)
            .filter_map(|chunk| {
                if chunk.len() == 3 {
                    Some([chunk[0] as u32, chunk[1] as u32, chunk[2] as u32])
                } else {
                    None
                }
            })
            .collect::<Vec<_>>(),

        Some(bevy::render::mesh::Indices::U32(indices)) => indices
            .chunks(3)
            .filter_map(|chunk| {
                if chunk.len() == 3 {
                    Some([chunk[0], chunk[1], chunk[2]])
                } else {
                    None
                }
            })
            .collect::<Vec<_>>(),

        None => (0..positions.len())
            .step_by(3)
            .filter_map(|i| {
                if i + 2 < positions.len() {
                    Some([i as u32, (i + 1) as u32, (i + 2) as u32])
                } else {
                    None
                }
            })
            .collect::<Vec<_>>(),
    };
    if positions.is_empty() || indices.is_empty() {
        return None;
    }

    Some((positions, indices, center, half_extents))
}
