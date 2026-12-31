//! ??????????????????????????

use bevy::prelude::*;

use crate::gameplay::character::Character;
use crate::gameplay::{PauseMenuState, Player};

/// ???????????????????????
#[derive(Component)]
pub struct ParryGlowOriginalMaterial(pub Handle<StandardMaterial>);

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

/// ???????????????????????????????
pub fn update_player_parry_body_glow(
    time: Res<Time>,
    pause: Res<PauseMenuState>,
    settings: Option<Res<crate::menu::settings::GameSettings>>,
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    players: Query<(Entity, &Character), With<Player>>,
    children_query: Query<&Children>,
    mut meshes: Query<(
        Entity,
        &mut MeshMaterial3d<StandardMaterial>,
        Option<&ParryGlowOriginalMaterial>,
    )>,
) {
    if pause.open {
        return;
    }
    let Some((player_entity, character)) = players.iter().next() else {
        return;
    };

    let enabled = settings
        .as_deref()
        .is_none_or(|s| s.fx_parry_effect_enabled);
    // パリィ「実行中」全体をオレンジで包む（成功・空振り・被弾を問わない）:
    // - parry_cooldown: 試行のたびに必ずセットされる再入力ロック（0.72秒）。
    //   パリィ不可攻撃で窓が即閉じられた場合でもここでカバーされる。
    // - parry_window / parry_recovery: 判定窓と空振り硬直（クールダウンより短い保険）。
    // - parry_counter_timer: 成功後のカウンター窓（2.5秒）。
    let active = enabled
        && (character.parry_cooldown > 0.0
            || character.parry_window > 0.0
            || character.parry_recovery > 0.0
            || character.parry_counter_timer > 0.0);
    // 白銀の城のパリィ再現: 影・テクスチャを潰してオレンジ一色で覆う。
    // unlit にしてライティングの影響を受けないシルエットにし、
    // 明度だけを脈動させる。
    let pulse = (time.elapsed_secs() * 18.0).sin() * 0.5 + 0.5;
    let brightness = 0.82 + pulse * 0.18;
    let base_tint = Color::srgb(brightness, brightness * 0.45, brightness * 0.06);

    // ?????????????
    let mut descendants = Vec::new();
    descendants.push(player_entity);
    collect_descendants(player_entity, &children_query, &mut descendants);

    for entity in descendants {
        let Ok((entity, mut mat, original)) = meshes.get_mut(entity) else {
            continue;
        };

        if active {
            if original.is_some() {
                if let Some(mut m) = materials.get_mut(&mat.0) {
                    m.base_color = base_tint;
                    m.unlit = true;
                    m.emissive = LinearRgba::BLACK;
                }
            } else {
                let original_handle = mat.0.clone();
                let mut cloned = materials.get(&original_handle).cloned().unwrap_or_default();
                cloned.base_color = base_tint;
                cloned.emissive = LinearRgba::BLACK;
                cloned.unlit = true;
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
