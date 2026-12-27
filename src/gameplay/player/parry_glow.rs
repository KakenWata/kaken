//! ??????????????????????????

use bevy::prelude::*;

use crate::gameplay::character::Character;
use crate::gameplay::{PauseMenuState, Player};

/// ???????????????????????
#[derive(Component)]
pub struct ParryGlowOriginalMaterial(pub Handle<StandardMaterial>);

fn is_descendant_of(entity: Entity, ancestor: Entity, parents: &Query<&ChildOf>) -> bool {
    let mut cur = entity;
    for _ in 0..32 {
        let Ok(child_of) = parents.get(cur) else {
            return false;
        };
        if child_of.parent() == ancestor {
            return true;
        }
        cur = child_of.parent();
    }
    false
}

/// ???????????????????????????????
pub fn update_player_parry_body_glow(
    time: Res<Time>,
    pause: Res<PauseMenuState>,
    settings: Option<Res<crate::menu::settings::GameSettings>>,
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    players: Query<(Entity, &Character), With<Player>>,
    parents: Query<&ChildOf>,
    mut meshes: Query<(
        Entity,
        &mut MeshMaterial3d<StandardMaterial>,
        Option<&ParryGlowOriginalMaterial>,
    )>,
) {
    if pause.open {
        return;
    }
    let enabled = settings
        .as_deref()
        .is_none_or(|s| s.fx_parry_effect_enabled);

    let Some((player_entity, character)) = players.iter().next() else {
        return;
    };

    let active = enabled && character.parry_window > 0.0;
    let pulse = (time.elapsed_secs() * 18.0).sin() * 0.5 + 0.5;
    let emissive_strength = 1.8 + pulse * 2.2;
    let base_tint = Color::srgb(1.0, 0.52, 0.12);

    for (entity, mut mat, original) in &mut meshes {
        if !is_descendant_of(entity, player_entity, &parents) {
            continue;
        }

        if active {
            if original.is_some() {
                // ????????????
                if let Some(mut m) = materials.get_mut(&mat.0) {
                    m.base_color = base_tint;
                    m.emissive = LinearRgba::new(
                        1.0 * emissive_strength,
                        0.35 * emissive_strength,
                        0.05 * emissive_strength,
                        1.0,
                    );
                }
            } else {
                let original_handle = mat.0.clone();
                let mut cloned = materials.get(&original_handle).cloned().unwrap_or_default();
                cloned.base_color = base_tint;
                cloned.emissive = LinearRgba::new(
                    1.0 * emissive_strength,
                    0.35 * emissive_strength,
                    0.05 * emissive_strength,
                    1.0,
                );
                cloned.alpha_mode = AlphaMode::Opaque;
                let glow_handle = materials.add(cloned);
                mat.0 = glow_handle;
                commands
                    .entity(entity)
                    .insert(ParryGlowOriginalMaterial(original_handle));
            }
        } else if let Some(original) = original {
            mat.0 = original.0.clone();
            commands
                .entity(entity)
                .remove::<ParryGlowOriginalMaterial>();
        }
    }
}
