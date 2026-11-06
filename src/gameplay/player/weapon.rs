use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;

use crate::gameplay::{GameplayEntity, Player, SWORD_GLB};
use std::collections::HashSet;

const RIGHT_HAND_BONE_NAME: &str = "Hand_R";

// The sword handle is at the positive-Z end of the GLB; the long blade extends
// toward negative Z. Align this handle center, rather than the model midpoint,
// with the center of the palm.
const SWORD_GRIP_MODEL_POSITION: Vec3 = Vec3::new(0.0, 0.0, 1.2);
const SWORD_MODEL_SCALE: f32 = 0.15;

// The player visual root turns the imported armature to face gameplay -Z.
fn sword_model_rotation() -> Quat {
    Quat::IDENTITY
}
pub(super) const SWORD_SWING_ANGLE: f32 = 1.15;

#[derive(Component)]
pub struct HeldSword {
    pub player: Entity,
}

#[derive(Component)]
pub struct SwordGripSocket;

#[derive(Resource, Default)]
pub struct WeaponAttachmentDiagnostics {
    missing_or_ambiguous_players: HashSet<Entity>,
}

fn sword_model_transform() -> Transform {
    let scale = Vec3::splat(SWORD_MODEL_SCALE);
    let rotation = sword_model_rotation();
    Transform {
        translation: -(rotation * (SWORD_GRIP_MODEL_POSITION * scale)),
        rotation,
        scale,
    }
}

fn find_named_descendants(
    roots: &[Entity],
    wanted_name: &str,
    mut children_of: impl FnMut(Entity) -> Vec<Entity>,
    mut has_name: impl FnMut(Entity, &str) -> bool,
) -> Vec<Entity> {
    let mut stack = roots.to_vec();
    let mut matches = Vec::new();

    while let Some(entity) = stack.pop() {
        if has_name(entity, wanted_name) {
            matches.push(entity);
        }

        stack.extend(children_of(entity));
    }

    matches
}

pub fn attach_sword_to_right_hand(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    players: Query<(Entity, &Children), With<Player>>,
    children_query: Query<&Children>,
    name_query: Query<&Name>,
    sockets: Query<(), With<SwordGripSocket>>,
    mut diagnostics: ResMut<WeaponAttachmentDiagnostics>,
) {
    for (player, player_children) in &players {
        let hands = find_named_descendants(
            &player_children.iter().collect::<Vec<_>>(),
            RIGHT_HAND_BONE_NAME,
            |entity| {
                children_query
                    .get(entity)
                    .map(|children| children.iter().collect())
                    .unwrap_or_default()
            },
            |entity, wanted| {
                name_query
                    .get(entity)
                    .is_ok_and(|name| name.as_str() == wanted)
            },
        );

        let [hand] = hands.as_slice() else {
            let armature_loaded = find_named_descendants(
                &player_children.iter().collect::<Vec<_>>(),
                "Armature",
                |entity| {
                    children_query
                        .get(entity)
                        .map(|children| children.iter().collect())
                        .unwrap_or_default()
                },
                |entity, wanted| {
                    name_query
                        .get(entity)
                        .is_ok_and(|name| name.as_str() == wanted)
                },
            )
            .len()
                > 0;
            if armature_loaded && diagnostics.missing_or_ambiguous_players.insert(player) {
                warn!(
                    "[Weapon] Player {player} has {} {RIGHT_HAND_BONE_NAME} bones after armature load; sword attachment skipped",
                    hands.len()
                );
            }
            continue;
        };

        diagnostics.missing_or_ambiguous_players.remove(&player);
        if sockets.get(*hand).is_ok() {
            continue;
        }

        let pivot = commands
            .spawn((
                GameplayEntity,
                HeldSword { player },
                Transform::IDENTITY,
                GlobalTransform::default(),
                ChildOf(*hand),
            ))
            .id();
        commands.entity(*hand).insert(SwordGripSocket);
        commands.entity(pivot).with_child((
            GameplayEntity,
            WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(SWORD_GLB))),
            sword_model_transform(),
            GlobalTransform::default(),
        ));
        info!("[Weapon] Attached sword to player's {RIGHT_HAND_BONE_NAME} bone");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn finds_only_the_exact_right_hand_bone_in_nested_armature() {
        let mut world = World::new();
        let visual_root = world.spawn(Name::new("Armature")).id();
        let lower_arm = world
            .spawn((Name::new("LowerArm_R"), ChildOf(visual_root)))
            .id();
        let right_hand = world
            .spawn((Name::new(RIGHT_HAND_BONE_NAME), ChildOf(lower_arm)))
            .id();
        world.spawn((Name::new("Hand_L"), ChildOf(visual_root)));
        let names = HashMap::from([
            (
                visual_root,
                world.get::<Name>(visual_root).unwrap().as_str().to_owned(),
            ),
            (
                lower_arm,
                world.get::<Name>(lower_arm).unwrap().as_str().to_owned(),
            ),
            (
                right_hand,
                world.get::<Name>(right_hand).unwrap().as_str().to_owned(),
            ),
        ]);
        let parents = HashMap::from([
            (
                visual_root,
                world.get::<Children>(visual_root).unwrap().iter().collect(),
            ),
            (
                lower_arm,
                world.get::<Children>(lower_arm).unwrap().iter().collect(),
            ),
        ]);

        let found = find_named_descendants(
            &[visual_root],
            RIGHT_HAND_BONE_NAME,
            |entity| parents.get(&entity).cloned().unwrap_or_default(),
            |entity, wanted| names.get(&entity).is_some_and(|name| name == wanted),
        );

        assert_eq!(found, vec![right_hand]);
    }

    #[test]
    fn calibrated_grip_point_lands_at_the_hand_pivot_and_blade_faces_forward() {
        let transform = sword_model_transform();
        let grip_position = transform.transform_point(SWORD_GRIP_MODEL_POSITION);
        let blade_direction = transform.rotation * Vec3::NEG_Z;

        assert!(grip_position.length() < 1e-5, "grip at {grip_position:?}");
        assert!(blade_direction.dot(Vec3::NEG_Z) > 0.999);
        assert!((transform.scale.x - SWORD_MODEL_SCALE).abs() < f32::EPSILON);
    }
}
