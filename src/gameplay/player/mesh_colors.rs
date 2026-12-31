//! プレイヤーのメッシュごとに固有色を割り当てるデバッグ表示。
//!
//! `GameSettings::player_colorful_meshes` が有効な間、プレイヤー配下の
//! すべての `MeshMaterial3d<StandardMaterial>` を、エンティティごとに
//! 安定した色相（黄金比ハッシュ）を持つ複製マテリアルへ差し替える。
//! 無効化すると元のマテリアルへ戻す。パリィ発光中のエンティティは
//! `ParryGlowOriginalMaterial` を持つため触らず、パリィ終了後に再適用される。

use bevy::prelude::*;

use crate::gameplay::{PauseMenuState, Player};
use crate::menu::settings::GameSettings;

use super::parry_glow::ParryGlowOriginalMaterial;

/// カラフル化前の元マテリアル。
#[derive(Component)]
pub struct ColorfulOriginalMaterial(pub Handle<StandardMaterial>);

/// カラフル化で割り当てたマテリアル。再適用・復元に使う。
#[derive(Component)]
pub struct ColorfulMaterial(pub Handle<StandardMaterial>);

fn collect_descendants(
    entity: Entity,
    children_query: &Query<&Children>,
    out: &mut Vec<Entity>,
) {
    let Ok(children) = children_query.get(entity) else {
        return;
    };
    for child in children.iter() {
        out.push(child);
        collect_descendants(child, children_query, out);
    }
}

/// エンティティ index から安定した色相 [0,1) を得る。
/// 黄金比を掛けることで隣接インデックスでも色が散る。
fn colorful_hue(entity: Entity) -> f32 {
    let id = entity.index_u32() as f32;
    (id * 0.6180339887).fract()
}

pub fn update_player_mesh_colors(
    pause: Res<PauseMenuState>,
    settings: Option<Res<GameSettings>>,
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    players: Query<Entity, With<Player>>,
    children_query: Query<&Children>,
    parry_owned: Query<(), With<ParryGlowOriginalMaterial>>,
    mut meshes: Query<(
        Entity,
        &mut MeshMaterial3d<StandardMaterial>,
        Option<&ColorfulOriginalMaterial>,
        Option<&ColorfulMaterial>,
    )>,
) {
    if pause.open {
        return;
    }
    let enabled = settings
        .as_deref()
        .is_none_or(|s| s.player_colorful_meshes);
    let Some(player) = players.iter().next() else {
        return;
    };

    let mut descendants = Vec::new();
    descendants.push(player);
    collect_descendants(player, &children_query, &mut descendants);

    for entity in descendants {
        let Ok((entity, mut mat, original, colorful)) = meshes.get_mut(entity) else {
            continue;
        };
        // パリィ発光がマテリアルを専有している間は触らない。
        if parry_owned.get(entity).is_ok() {
            continue;
        }

        if enabled {
            if let Some(colorful) = colorful {
                // すでにカラフル化済み。パリィ復帰などで
                // 差し替わっていた場合に備えてハンドルを戻す。
                if mat.0 != colorful.0 {
                    mat.0 = colorful.0.clone();
                }
            } else {
                let original_handle = mat.0.clone();
                let mut cloned = materials
                    .get(&original_handle)
                    .cloned()
                    .unwrap_or_default();
                cloned.base_color = Color::hsl(colorful_hue(entity), 0.8, 0.55);
                cloned.emissive = LinearRgba::BLACK;
                let colorful_handle = materials.add(cloned);
                mat.0 = colorful_handle.clone();
                commands.entity(entity).insert((
                    ColorfulOriginalMaterial(original_handle),
                    ColorfulMaterial(colorful_handle),
                ));
            }
        } else if let Some(original) = original {
            mat.0 = original.0.clone();
            commands.entity(entity).remove::<(
                ColorfulOriginalMaterial,
                ColorfulMaterial,
            )>();
        }
    }
}
