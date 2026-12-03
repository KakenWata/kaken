//! GPUパーティクル(bevy_hanabi)によるヒット・スキル・着地のエフェクト。
//!
//! エフェクトアセットは起動時にコードで構築し、発生箇所では
//! [`spawn_effect`] でエンティティを1つ生やすだけにする。
//! 使い捨てエフェクトは [`FxLifetime`] で自動消去される。

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy_hanabi::prelude::*;

/// bevy_ui の Gradient と衝突するため明示的に修飾する。
use bevy_hanabi::Gradient as HanabiGradient;

/// 生成済みエフェクトアセットと共有テクスチャ。
#[derive(Resource)]
pub struct FxAssets {
    pub hit_ice: Handle<EffectAsset>,
    pub hit_player: Handle<EffectAsset>,
    pub skill: Handle<EffectAsset>,
    pub breath: Handle<EffectAsset>,
    pub dust: Handle<EffectAsset>,
    /// ソフトな円形パーティクルテクスチャ（全エフェクト共通）。
    pub soft_particle: Handle<Image>,
}

/// 使い捨てエフェクトの生存時間。切れたらエンティティを消す。
#[derive(Component)]
pub struct FxLifetime(pub Timer);

#[derive(Clone, Copy)]
pub enum FxKind {
    /// プレイヤーが敵に当てたときの氷の火花。
    HitIce,
    /// 敵の攻撃がプレイヤーに当たったときの火花。
    HitPlayer,
    /// スキル発動時の衝撃波。
    Skill,
    /// ドラゴンのブレス攻撃の火炎。
    Breath,
    /// 着地・ダッシュ時の砂埃。
    Dust,
}

/// 32x32 の放射グラデーション（中心が白く外周が透明）。
fn soft_particle_image() -> Image {
    const SIZE: u32 = 64;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let center = (SIZE as f32 - 1.0) * 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt() / (SIZE as f32 * 0.5);
            // 滑らかなフォールオフ（smoothstep風）。
            let t = (1.0 - dist).clamp(0.0, 1.0);
            let a = t * t * (3.0 - 2.0 * t);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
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

fn color_gradient(stops: &[(f32, Vec4)]) -> HanabiGradient<Vec4> {
    let mut gradient = HanabiGradient::new();
    for &(ratio, color) in stops {
        gradient.add_key(ratio, color);
    }
    gradient
}

fn size_gradient(stops: &[(f32, Vec3)]) -> HanabiGradient<Vec3> {
    let mut gradient = HanabiGradient::new();
    for &(ratio, size) in stops {
        gradient.add_key(ratio, size);
    }
    gradient
}

/// ワンショットのバースト系エフェクトを構築する。
#[allow(clippy::too_many_arguments)]
fn burst_effect(
    name: &str,
    capacity: u32,
    count: u32,
    speed: (f32, f32),
    lifetime: (f32, f32),
    drag: f32,
    gravity: Vec3,
    color_stops: &[(f32, Vec4)],
    size_stops: &[(f32, Vec3)],
) -> EffectAsset {
    let writer = ExprWriter::new();

    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0f32).expr());
    let init_lifetime = SetAttributeModifier::new(
        Attribute::LIFETIME,
        writer
            .lit(lifetime.0)
            .uniform(writer.lit(lifetime.1))
            .expr(),
    );
    let init_pos = SetPositionSphereModifier {
        center: writer.lit(Vec3::ZERO).expr(),
        radius: writer.lit(0.15f32).expr(),
        dimension: ShapeDimension::Volume,
    };
    let init_vel = SetVelocitySphereModifier {
        center: writer.lit(Vec3::ZERO).expr(),
        speed: writer.lit(speed.0).uniform(writer.lit(speed.1)).expr(),
    };
    let drag = writer.lit(drag).expr();
    let gravity_expr = writer.lit(gravity).expr();
    let texture_slot = writer.lit(0u32).expr();

    let mut module = writer.finish();
    module.add_texture_slot("soft");

    let effect = EffectAsset::new(
        capacity,
        SpawnerSettings::once(CpuValue::Single(count as f32)),
        module,
    )
    .with_name(name)
    .init(init_age)
    .init(init_lifetime)
    .init(init_pos)
    .init(init_vel)
    .update(LinearDragModifier::new(drag))
    .update(AccelModifier::new(gravity_expr))
    .render(ColorOverLifetimeModifier::new(color_gradient(color_stops)))
    .render(SizeOverLifetimeModifier {
        gradient: size_gradient(size_stops),
        screen_space_size: false,
    })
    .render(OrientModifier {
        mode: OrientMode::FaceCameraPosition,
        rotation: None,
    })
    .render(ParticleTextureModifier {
        texture_slot,
        sample_mapping: ImageSampleMapping::ModulateOpacityFromR,
    });

    effect
}

pub fn build_fx_assets(
    mut commands: Commands,
    mut effect_assets: ResMut<Assets<EffectAsset>>,
    mut images: ResMut<Assets<Image>>,
) {
    let soft_particle = images.add(soft_particle_image());

    // 敵ヒット: 細かい氷の火花。明るいシアン→透明。
    let hit_ice = effect_assets.add(burst_effect(
        "hit_ice",
        256,
        22,
        (2.5, 6.5),
        (0.2, 0.45),
        3.0,
        Vec3::new(0.0, -4.0, 0.0),
        &[
            (0.0, Vec4::new(0.9, 1.0, 1.0, 1.0)),
            (0.5, Vec4::new(0.4, 0.8, 1.0, 0.8)),
            (1.0, Vec4::new(0.2, 0.5, 0.9, 0.0)),
        ],
        &[(0.0, Vec3::splat(0.09)), (1.0, Vec3::splat(0.02))],
    ));

    // プレイヤーヒット: オレンジの火花。やや大きめ・重め。
    let hit_player = effect_assets.add(burst_effect(
        "hit_player",
        256,
        26,
        (3.0, 8.0),
        (0.25, 0.55),
        2.5,
        Vec3::new(0.0, -7.0, 0.0),
        &[
            (0.0, Vec4::new(1.0, 0.9, 0.5, 1.0)),
            (0.4, Vec4::new(1.0, 0.5, 0.15, 0.9)),
            (1.0, Vec4::new(0.8, 0.1, 0.05, 0.0)),
        ],
        &[(0.0, Vec3::splat(0.11)), (1.0, Vec3::splat(0.03))],
    ));

    // スキル: 広がるシアンの衝撃波。ゆっくり減衰。
    let skill = effect_assets.add(burst_effect(
        "skill",
        512,
        48,
        (1.5, 5.0),
        (0.5, 1.0),
        2.0,
        Vec3::new(0.0, 1.5, 0.0),
        &[
            (0.0, Vec4::new(0.7, 1.0, 1.0, 0.0)),
            (0.15, Vec4::new(0.6, 0.95, 1.0, 0.9)),
            (1.0, Vec4::new(0.3, 0.6, 1.0, 0.0)),
        ],
        &[(0.0, Vec3::splat(0.22)), (0.7, Vec3::splat(0.3)), (1.0, Vec3::splat(0.4))],
    ));

    // ブレス: 炎色の大きな火球。速く拡散してすぐ消える。
    let breath = effect_assets.add(burst_effect(
        "breath",
        512,
        40,
        (4.0, 9.0),
        (0.3, 0.6),
        1.5,
        Vec3::new(0.0, 0.5, 0.0),
        &[
            (0.0, Vec4::new(1.0, 0.85, 0.4, 0.0)),
            (0.15, Vec4::new(1.0, 0.55, 0.1, 0.95)),
            (0.6, Vec4::new(0.9, 0.2, 0.05, 0.7)),
            (1.0, Vec4::new(0.4, 0.05, 0.02, 0.0)),
        ],
        &[(0.0, Vec3::splat(0.3)), (0.5, Vec3::splat(0.5)), (1.0, Vec3::splat(0.15))],
    ));

    // 砂埃: 低速で広がる土色のもや。
    let dust = effect_assets.add(burst_effect(
        "dust",
        256,
        14,
        (0.6, 1.8),
        (0.4, 0.8),
        3.5,
        Vec3::new(0.0, 0.8, 0.0),
        &[
            (0.0, Vec4::new(0.75, 0.65, 0.5, 0.0)),
            (0.25, Vec4::new(0.72, 0.62, 0.48, 0.55)),
            (1.0, Vec4::new(0.6, 0.52, 0.4, 0.0)),
        ],
        &[(0.0, Vec3::splat(0.18)), (1.0, Vec3::splat(0.55))],
    ));

    commands.insert_resource(FxAssets {
        hit_ice,
        hit_player,
        skill,
        breath,
        dust,
        soft_particle,
    });
}

/// 指定位置にワンショットエフェクトを1つ発生させる。
pub fn spawn_effect(commands: &mut Commands, fx: &FxAssets, kind: FxKind, position: Vec3) {
    let handle = match kind {
        FxKind::HitIce => &fx.hit_ice,
        FxKind::HitPlayer => &fx.hit_player,
        FxKind::Skill => &fx.skill,
        FxKind::Breath => &fx.breath,
        FxKind::Dust => &fx.dust,
    };

    commands.spawn((
        ParticleEffect::new(handle.clone()),
        EffectMaterial {
            images: vec![fx.soft_particle.clone()],
        },
        Transform::from_translation(position),
        FxLifetime(Timer::from_seconds(1.5, TimerMode::Once)),
    ));
}

/// 期限切れの使い捨てエフェクトを消去する。
pub fn despawn_expired_effects(
    mut commands: Commands,
    time: Res<Time>,
    mut effects: Query<(Entity, &mut FxLifetime)>,
) {
    for (entity, mut lifetime) in &mut effects {
        lifetime.0.tick(time.delta());
        if lifetime.0.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}
