//! ガード中にプレイヤーの正面へ表示する半透明シールド。
//!
//! `CombatState::Guarding` の間だけ、カメラ方向へ向いた円盤メッシュを
//! プレイヤーの前に浮かべる。ガードチャージレベルに応じて色が変わり、
//! チャージが溜まっていることを視覚的に伝える。
//! ガード中は移動速度が落ちる（`movement.rs` の `GUARD_MOVE_SPEED_MULTIPLIER`）。

use bevy::prelude::*;

use crate::gameplay::character::{Character, CombatState, GuardLevel};
use crate::gameplay::{GameplayEntity, PauseMenuState, Player};

/// シールドエンティティの目印。ガード解除・InGame離脱時に消える。
#[derive(Component)]
pub struct GuardShield {
    material: Handle<StandardMaterial>,
    /// 直前フレームのガードレベル。変化時だけマテリアルを更新する。
    last_level: GuardLevel,
}

/// プレイヤーの足元からシールド中心までの高さ[m]。
const SHIELD_HEIGHT: f32 = 1.0;
/// プレイヤーの正面からシールドまでの距離[m]。
const SHIELD_DISTANCE: f32 = 0.9;
/// シールド円盤の半径[m]。
const SHIELD_RADIUS: f32 = 0.55;
/// シールドの透明度（1.0=不透明）。
const SHIELD_ALPHA: f32 = 0.38;

/// ガードレベルに対応するシールド色。
/// None: 淡いシアン → Level1: 青 → Level2: 水色に発光 → Level3: 金色。
fn shield_color(level: GuardLevel) -> Color {
    match level {
        GuardLevel::None => Color::srgba(0.55, 0.85, 1.0, SHIELD_ALPHA),
        GuardLevel::Level1 => Color::srgba(0.25, 0.55, 1.0, SHIELD_ALPHA),
        GuardLevel::Level2 => Color::srgba(0.35, 0.9, 1.0, SHIELD_ALPHA),
        GuardLevel::Level3 => Color::srgba(1.0, 0.85, 0.35, SHIELD_ALPHA),
    }
}

fn make_shield_material(
    materials: &mut Assets<StandardMaterial>,
    level: GuardLevel,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: shield_color(level),
        alpha_mode: AlphaMode::Blend,
        // 淡く発光させて「ガードが効いている」感を出す。
        emissive: shield_color(level).to_linear(),
        unlit: false,
        ..default()
    })
}

/// ガード状態に応じてシールドの表示・色・位置を更新する。
/// ポーズ中はゲームワールド時間が止まるので見た目も凍結する（[B3]）。
pub fn update_guard_shield(
    mut commands: Commands,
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
        // プレイヤー不在（InGame以外の残存など）ならシールドを消す。
        for (entity, _, _) in &shields {
            commands.entity(entity).despawn();
        }
        return;
    };

    let guarding = character.combat_state == CombatState::Guarding;

    if !guarding {
        for (entity, _, _) in &shields {
            commands.entity(entity).despawn();
        }
        return;
    }

    // カメラの水平方向を正面として使う。取れない場合はプレイヤーの向き。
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

    let target_position = player_transform.translation
        + forward * SHIELD_DISTANCE
        + Vec3::Y * SHIELD_HEIGHT;
    // シールド円盤（法線+Z）をカメラへ向けるヨー角。
    // rotation_y(θ) で +Z は (sinθ, 0, cosθ) へ向く。
    let target_rotation = Quat::from_rotation_y(forward.x.atan2(forward.z));

    let mut shield_iter = shields.iter_mut();
    match shield_iter.next() {
        Some((_, mut transform, mut shield)) => {
            transform.translation = target_position;
            transform.rotation = target_rotation;
            if shield.last_level != character.guard_level {
                shield.last_level = character.guard_level;
                if let Some(material) = materials.get_mut_untracked(&shield.material) {
                    material.base_color = shield_color(character.guard_level);
                    material.emissive = shield_color(character.guard_level).to_linear();
                }
            }
            // 万一複数残っていたら2個目以降は消す。
            for (entity, _, _) in shield_iter {
                commands.entity(entity).despawn();
            }
        }
        None => {
            let material = make_shield_material(&mut materials, character.guard_level);
            let mesh_material = material.clone();
            commands.spawn((
                GameplayEntity,
                GuardShield {
                    material,
                    last_level: character.guard_level,
                },
                Mesh3d(meshes.add(Circle::new(SHIELD_RADIUS))),
                MeshMaterial3d(mesh_material),
                Transform {
                    translation: target_position,
                    rotation: target_rotation,
                    ..default()
                },
                GlobalTransform::default(),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shield_color_changes_with_guard_level() {
        assert_ne!(shield_color(GuardLevel::None), shield_color(GuardLevel::Level3));
        assert_ne!(shield_color(GuardLevel::Level1), shield_color(GuardLevel::Level2));
    }
}
