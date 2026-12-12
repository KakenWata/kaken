//! ライトマップ/ライトプローブの代替となる簡易接地影（ブロブシャドウ）。
//!
//! Bevy にはまだベイク済みGIがないため、キャラクターの真下に
//! 放射グラデーションの暗い円盤を置き、地面へのめり込みと
//! 距離に応じたフェードで「接地感」を安く演出する。
//! SSAO が効かない弱PC向けのフォールバックとしても機能する。

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::gameplay::{Character, Dragon, PauseMenuState, Player};

/// 地面からこれ以上離れていたら影を薄くする上限距離。
const MAX_SHADOW_DISTANCE: f32 = 14.0;
/// 影の基本スケール。
const SHADOW_BASE_SCALE: f32 = 1.4;
/// 高さ1mあたりの影の拡大率。
const SHADOW_GROWTH_PER_METER: f32 = 0.08;

#[derive(Component)]
pub(crate) struct BlobShadow {
    target: Entity,
    material: Handle<StandardMaterial>,
    /// 前回書き込んだアルファ。変化時のみマテリアルを更新する。
    last_alpha: f32,
}

fn shadow_texture() -> Image {
    const SIZE: u32 = 64;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let center = (SIZE as f32 - 1.0) * 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt() / (SIZE as f32 * 0.5);
            let t = (1.0 - dist).clamp(0.0, 1.0);
            let a = t * t * (3.0 - 2.0 * t);
            data.extend_from_slice(&[0, 0, 0, (a * 200.0) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// プレイヤー・ドラゴンに影エンティティを1つずつ割り当てる。
pub fn ensure_blob_shadows(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    targets: Query<
        Entity,
        (With<Character>, Or<(With<Player>, With<Dragon>)>),
    >,
    shadows: Query<&BlobShadow>,
) {
    let needs_shadow: Vec<Entity> = targets
        .iter()
        .filter(|target| !shadows.iter().any(|s| s.target == *target))
        .collect();
    if needs_shadow.is_empty() {
        return;
    }

    // 影は全員でテクスチャを共有し、アルファだけ個別マテリアルで変える。
    let texture = images.add(shadow_texture());
    let mesh = meshes.add(Circle::new(0.6).mesh());

    for target in needs_shadow {
        let material = materials.add(StandardMaterial {
            base_color_texture: Some(texture.clone()),
            base_color: Color::srgba(0.0, 0.0, 0.0, 0.4),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        });

        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            // 地面に寝かせた円盤（円の法線 +Z を +Y に倒す）。
            Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
                .with_scale(Vec3::splat(SHADOW_BASE_SCALE)),
            BlobShadow {
                target,
                material,
                last_alpha: -1.0,
            },
        ));
    }
}

/// ターゲットの真下の地面を探し、影を置く。地面が遠い/無い場合は隠す。
pub fn update_blob_shadows(
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    mut materials: ResMut<Assets<StandardMaterial>>,
    targets: Query<&GlobalTransform, (With<Character>, Or<(With<Player>, With<Dragon>)>)>,
    mut shadows: Query<(&mut Transform, &mut BlobShadow, &mut Visibility)>,
) {
    if pause_menu.open {
        return;
    }

    for (mut transform, mut shadow, mut visibility) in &mut shadows {
        let Ok(target_transform) = targets.get(shadow.target) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let target_pos = target_transform.translation();

        // ターゲットの少し上から真下へレイを飛ばす。
        let origin = target_pos + Vec3::Y * 2.0;
        let hit = spatial_query.cast_ray(
            origin,
            Dir3::NEG_Y,
            MAX_SHADOW_DISTANCE + 4.0,
            true,
            &SpatialQueryFilter::from_excluded_entities([shadow.target]),
        );

        let Some(hit) = hit else {
            *visibility = Visibility::Hidden;
            continue;
        };

        let ground_y = origin.y - hit.distance;
        let height = (target_pos.y - ground_y).max(0.0);
        if height > MAX_SHADOW_DISTANCE {
            *visibility = Visibility::Hidden;
            continue;
        }

        *visibility = Visibility::Inherited;
        // 静止時に同じ値を書き込むと change detection が立つので、
        // 変化がある時だけ Transform を更新する。
        let shadow_position = Vec3::new(target_pos.x, ground_y + 0.04, target_pos.z);
        if transform.translation != shadow_position {
            transform.translation = shadow_position;
        }

        // 高いほど影は大きく薄くなる。
        let fade = 1.0 - (height / MAX_SHADOW_DISTANCE).clamp(0.0, 1.0);
        let scale = SHADOW_BASE_SCALE * (1.0 + height * SHADOW_GROWTH_PER_METER);
        let shadow_scale = Vec3::splat(scale);
        if transform.scale != shadow_scale {
            transform.scale = shadow_scale;
        }

        let alpha = (0.4 * fade).clamp(0.06, 0.4);
        if (alpha - shadow.last_alpha).abs() > 0.01 {
            if let Some(mut material) = materials.get_mut(&shadow.material) {
                material.base_color = Color::srgba(0.0, 0.0, 0.0, alpha);
            }
            shadow.last_alpha = alpha;
        }
    }
}
