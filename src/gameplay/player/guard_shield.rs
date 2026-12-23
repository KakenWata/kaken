//! Parry stance shield shown in front of the player.
//!
//! While the parry judgement window (`Character::parry_window`) is open,
//! a translucent heater-shield mesh floats in front of the player,
//! oriented toward the camera. It pulses in warm gold to signal "the
//! parry window is live". There is no hold-guard: the shield only
//! appears for the brief edge-triggered window.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::gameplay::character::Character;
use crate::gameplay::{GameplayEntity, PauseMenuState, Player};

/// Marker component for the shield entity. Despawned when the parry
/// window closes or when leaving InGame.
#[derive(Component)]
pub struct GuardShield {
    material: Handle<StandardMaterial>,
    /// Whether the parry window was open last frame (color refresh gate).
    last_parry_active: bool,
}

/// Height of the shield center above the player's feet [m].
const SHIELD_HEIGHT: f32 = 1.0;
/// Distance from the player to the shield along the facing direction [m].
const SHIELD_DISTANCE: f32 = 0.9;
/// Shield opacity (1.0 = opaque).
const SHIELD_ALPHA: f32 = 0.38;
/// Rim (outline) scale relative to the shield body.
const SHIELD_RIM_SCALE: f32 = 1.08;

/// Shield color while the parry window is open — warm gold, matching
/// the yellow (parryable) telegraph language.
fn parry_shield_color() -> Color {
    Color::srgba(1.0, 0.95, 0.6, SHIELD_ALPHA + 0.25)
}

fn make_shield_material(materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    let color = parry_shield_color();
    materials.add(StandardMaterial {
        base_color: color,
        alpha_mode: AlphaMode::Blend,
        // Soft self-glow sells the "deflect ready" state.
        emissive: color.to_linear(),
        unlit: false,
        // The shield is a thin plate mesh: draw both faces.
        cull_mode: None,
        ..default()
    })
}

/// Dark steel color for the rim (outline). Constant regardless of state.
fn make_rim_material(materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    let color = Color::srgba(0.12, 0.2, 0.34, 0.6);
    materials.add(StandardMaterial {
        base_color: color,
        alpha_mode: AlphaMode::Blend,
        emissive: color.to_linear(),
        unlit: false,
        cull_mode: None,
        ..default()
    })
}

/// Heater-shield (curved, sturdy) outline mesh.
/// The top edge bows gently, the sides taper down to a point.
/// The outline is fan-triangulated around its centroid.
fn shield_mesh() -> Mesh {
    // Outline points (XY plane, +Z faces the camera). Top edge → right
    // side → bottom point → left side.
    const OUTLINE: &[[f32; 2]] = &[
        [-0.40, 0.50],
        [-0.20, 0.56],
        [0.00, 0.58],
        [0.20, 0.56],
        [0.40, 0.50],
        [0.46, 0.28],
        [0.42, 0.05],
        [0.34, -0.18],
        [0.26, -0.38],
        [0.14, -0.55],
        [0.00, -0.70],
        [-0.14, -0.55],
        [-0.26, -0.38],
        [-0.34, -0.18],
        [-0.42, 0.05],
        [-0.46, 0.28],
    ];
    let n = OUTLINE.len();
    // Centroid (near the shield center).
    let center = Vec3::new(0.0, -0.02, 0.0);

    let mut positions = Vec::with_capacity(n + 1);
    let mut normals = Vec::with_capacity(n + 1);
    for p in OUTLINE {
        positions.push(Vec3::new(p[0], p[1], 0.0));
        normals.push(Vec3::Z);
    }
    positions.push(center);
    normals.push(Vec3::Z);

    let mut indices = Vec::with_capacity(n * 3);
    for i in 0..n {
        let next = (i + 1) % n;
        indices.extend([n as u32, i as u32, next as u32]);
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(indices))
}

/// Shows/updates/hides the parry shield based on the judgement window.
/// While the pause menu is open world time is frozen, so the visual
/// freezes too ([B3]).
pub fn update_guard_shield(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    players: Query<(&Transform, &Character), (With<Player>, Without<GuardShield>)>,
    cameras: Query<&GlobalTransform, (With<Camera3d>, Without<Player>)>,
    mut shields: Query<
        (Entity, &mut Transform, &mut GuardShield),
        (Without<Player>, Without<Character>),
    >,
) {
    if pause_menu.open {
        return;
    }

    let Ok((player_transform, character)) = players.single() else {
        // No player (leftover outside InGame): remove shields.
        for (entity, _, _) in &shields {
            commands.entity(entity).despawn();
        }
        return;
    };

    // The shield only exists while the parry window is open.
    let parry_active = character.parry_window > 0.0;

    if !parry_active {
        for (entity, _, _) in &shields {
            commands.entity(entity).despawn();
        }
        return;
    }

    // Use the camera's horizontal forward; fall back to the player's.
    let forward = cameras
        .single()
        .ok()
        .map(|camera| {
            let forward = camera.forward();
            Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero()
        })
        .filter(|forward| forward.length_squared() > 1e-4)
        .unwrap_or_else(|| {
            let forward = player_transform.forward();
            Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero()
        });

    let target_position =
        player_transform.translation + forward * SHIELD_DISTANCE + Vec3::Y * SHIELD_HEIGHT;
    // Yaw that faces the shield disc (+Z normal) toward the camera:
    // rotation_y(θ) sends +Z to (sinθ, 0, cosθ).
    let target_rotation = Quat::from_rotation_y(forward.x.atan2(forward.z));

    let mut shield_iter = shields.iter_mut();
    match shield_iter.next() {
        Some((_, mut transform, mut shield)) => {
            transform.translation = target_position;
            transform.rotation = target_rotation;
            if shield.last_parry_active != parry_active
                && let Some(material) = materials.get_mut_untracked(&shield.material)
            {
                shield.last_parry_active = parry_active;
                let color = parry_shield_color();
                material.base_color = color;
                material.emissive = color.to_linear();
            }
            // Fast pulse while the window is open — "this is the moment".
            if let Some(material) = materials.get_mut_untracked(&shield.material) {
                let pulse = 0.6 + 0.4 * (time.elapsed_secs() * 18.0).sin();
                material.emissive = parry_shield_color().to_linear() * pulse;
            }
            // Remove any duplicate shields that may have accumulated.
            for (entity, _, _) in shield_iter {
                commands.entity(entity).despawn();
            }
        }
        None => {
            let material = make_shield_material(&mut materials);
            let mesh_material = material.clone();
            let mesh = meshes.add(shield_mesh());
            let shield_entity = commands
                .spawn((
                    GameplayEntity,
                    GuardShield {
                        material,
                        last_parry_active: parry_active,
                    },
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(mesh_material),
                    Transform {
                        translation: target_position,
                        rotation: target_rotation,
                        ..default()
                    },
                    GlobalTransform::default(),
                ))
                .id();
            // Outer rim (outline): same shape scaled up slightly, placed as
            // a child. +Z points away from the camera, so a tiny +Z offset
            // puts the body in front and leaves only the rim visible
            // (co-planar placement would z-fight).
            let rim_material = make_rim_material(&mut materials);
            commands.spawn((
                GameplayEntity,
                ChildOf(shield_entity),
                Mesh3d(mesh),
                MeshMaterial3d(rim_material),
                Transform {
                    translation: Vec3::Z * 0.01,
                    scale: Vec3::splat(SHIELD_RIM_SCALE),
                    ..default()
                },
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parry_shield_color_is_warm_gold() {
        let color = parry_shield_color();
        let (r, g, b) = (
            color.to_srgba().red,
            color.to_srgba().green,
            color.to_srgba().blue,
        );
        // Warm gold: red and green dominate, blue is weakest.
        assert!(r > b && g > b);
        assert!(r > 0.9 && g > 0.8);
    }
}
