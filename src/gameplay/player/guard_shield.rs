//! ガード中にプレイヤーの正面へ表示する半透明シールド。
//!
//! `CombatState::Guarding` の間だけ、カメラ方向へ向いたヒーターシールド
//! 形状のメッシュをプレイヤーの前に浮かべる。外周のリム（縁取り）を
//! 持つ二重構造で「頑丈な盾」らしく見せ、ガードチャージレベルに応じて
//! 色が変わり、チャージが溜まっていることを視覚的に伝える。
//! ガード中は移動速度が落ちる（`movement.rs` の `GUARD_MOVE_SPEED_MULTIPLIER`）。

use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::asset::RenderAssetUsages;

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
/// シールドの透明度（1.0=不透明）。
const SHIELD_ALPHA: f32 = 0.38;
/// リム（縁取り）の親シールドに対する拡大率。
const SHIELD_RIM_SCALE: f32 = 1.08;

/// ガードレベルに対応するシールド色。
/// None: 淡いシアン → Level1: 青 → Level2: 水色に発光 → Level3: 金色。
/// Level3（パリィ可能）は一段明るく太くして「今ならパリィできる」を強調する。
fn shield_color(level: GuardLevel) -> Color {
    match level {
        GuardLevel::None => Color::srgba(0.55, 0.85, 1.0, SHIELD_ALPHA),
        GuardLevel::Level1 => Color::srgba(0.25, 0.55, 1.0, SHIELD_ALPHA),
        GuardLevel::Level2 => Color::srgba(0.35, 0.9, 1.0, SHIELD_ALPHA),
        GuardLevel::Level3 => Color::srgba(1.0, 0.85, 0.35, SHIELD_ALPHA + 0.17),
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
        // シールドは薄い板状メッシュなので両面を描く。
        cull_mode: None,
        ..default()
    })
}

/// リム（縁取り）用の暗い鋼色マテリアル。ガードレベルに関わらず一定。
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

/// ヒーターシールド（凹型の頑丈な盾）形状のメッシュを生成する。
/// 上辺は緩やかに湾曲し、左右が下へ絞られて下部が尖るシルエット。
/// 外形を扇状に重心から三角形分割する（形状は原点対称で
/// 重心が内部にあるため扇分割で隙間なく覆える）。
fn shield_mesh() -> Mesh {
    // 外形ポイント（XY平面、+Zが表面）。上辺→右側→下点→左側の順。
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
    // 重心（シールドの中心付近）。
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

/// ガード状態に応じてシールドの表示・色・位置を更新する。
/// ポーズ中はゲームワールド時間が止まるので見た目も凍結する（[B3]）。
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
            // パリィ可能（Level3）の間は発光を脈動させ、
            // 「今ならパリィできる」瞬間を視覚的に強調する。
            if character.guard_level == GuardLevel::Level3
                && let Some(material) = materials.get_mut_untracked(&shield.material)
            {
                let pulse = 0.7 + 0.3 * (time.elapsed_secs() * 6.0).sin();
                material.emissive = shield_color(GuardLevel::Level3).to_linear() * pulse;
            }
            // 万一複数残っていたら2個目以降は消す。
            for (entity, _, _) in shield_iter {
                commands.entity(entity).despawn();
            }
        }
        None => {
            let material = make_shield_material(&mut materials, character.guard_level);
            let mesh_material = material.clone();
            let mesh = meshes.add(shield_mesh());
            let shield_entity = commands
                .spawn((
                    GameplayEntity,
                    GuardShield {
                        material,
                        last_level: character.guard_level,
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
            // 外周のリム（縁取り）。一回り大きい同形状メッシュを子にする。
            // +Z はカメラから遠ざかる向きなので、わずかに奥（+Z側）へ
            // 置くと本体が手前になり、はみ出た外周だけがリムとして見える
            // （同一面に置くとz-fightingする）。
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
    fn shield_color_changes_with_guard_level() {
        assert_ne!(shield_color(GuardLevel::None), shield_color(GuardLevel::Level3));
        assert_ne!(shield_color(GuardLevel::Level1), shield_color(GuardLevel::Level2));
    }
}
