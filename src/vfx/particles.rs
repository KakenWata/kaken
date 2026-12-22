//! Decorative `bevy_hanabi` particle presets for the VFX layer.
//!
//! IMPORTANT: Hanabi is strictly the secondary/tertiary decorative layer.
//! Hero silhouettes (slash ribbons, shockwave domes, flares, VAT fire)
//! are always custom meshes + WGSL. These presets only add sparks,
//! speed lines, residual crystals and mist that support — never replace —
//! the hero elements.
//!
//! `build_vfx_decor_assets` runs once at Startup and fills the
//! `decor_*`/`tex_*` fields of [`VfxAssets`].

use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::prelude::*;
use bevy::render::render_resource::{TextureDimension, TextureFormat};
use bevy_hanabi::prelude::*;
use bevy_hanabi::{AlphaMode, Gradient as HanabiGradient};

use crate::vfx::materials::VfxAssets;

// ---------------------------------------------------------------------------
// Procedural sprite textures (no external assets required)
// ---------------------------------------------------------------------------

/// Soft radial dot sprite (64x64).
pub fn soft_dot_image() -> Image {
    const SIZE: u32 = 64;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let c = (SIZE as f32 - 1.0) * 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = (x as f32 - c) / c;
            let dy = (y as f32 - c) / c;
            let d = (dx * dx + dy * dy).sqrt();
            let a = (1.0 - d).clamp(0.0, 1.0).powf(1.8);
            let v = (a * 255.0) as u8;
            data.extend_from_slice(&[v, v, v, (a * 255.0) as u8]);
        }
    }
    Image::new(
        bevy::render::render_resource::Extent3d {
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

/// Horizontal streak sprite (64x64): bright core line + soft falloff.
pub fn streak_image() -> Image {
    const SIZE: u32 = 64;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let c = (SIZE as f32 - 1.0) * 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let nx = (x as f32 - c) / c; // -1..1 along streak
            let ny = (y as f32 - c) / c; // -1..1 across
            let along = (1.0 - nx.abs()).clamp(0.0, 1.0).powf(0.6);
            let across = (1.0 - ny.abs()).clamp(0.0, 1.0).powf(3.0);
            let a = (along * across).clamp(0.0, 1.0);
            let v = (a * 255.0) as u8;
            data.extend_from_slice(&[v, v, v, (a * 255.0) as u8]);
        }
    }
    Image::new(
        bevy::render::render_resource::Extent3d {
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

// ---------------------------------------------------------------------------
// Effect builder
// ---------------------------------------------------------------------------

fn color_gradient(stops: &[(f32, Vec4)]) -> HanabiGradient<Vec4> {
    let mut g = HanabiGradient::new();
    for &(t, c) in stops {
        g.add_key(t, c);
    }
    g
}

fn size_gradient(stops: &[(f32, Vec3)]) -> HanabiGradient<Vec3> {
    let mut g = HanabiGradient::new();
    for &(t, s) in stops {
        g.add_key(t, s);
    }
    g
}

/// Velocity specification for decorative effects.
enum DecorVelocity {
    /// Radial burst: normalize(position - center) * speed.
    Sphere { speed: (f32, f32) },
    /// Directional jet along local +Z with random spread
    /// (rotate the entity to aim).
    Directional { speed: (f32, f32), spread: f32 },
}

/// Build one decorative EffectAsset.
#[allow(clippy::too_many_arguments)]
fn decor_effect(
    name: &str,
    capacity: u32,
    spawner: SpawnerSettings,
    spawn_radius: f32,
    velocity: DecorVelocity,
    lifetime: (f32, f32),
    drag: f32,
    gravity: Vec3,
    color_stops: &[(f32, Vec4)],
    size_stops: &[(f32, Vec3)],
    alpha_mode: AlphaMode,
    along_velocity: bool,
) -> EffectAsset {
    let writer = ExprWriter::new();

    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0f32).expr());
    let init_lifetime = SetAttributeModifier::new(
        Attribute::LIFETIME,
        writer.lit(lifetime.0).uniform(writer.lit(lifetime.1)).expr(),
    );
    let init_pos = SetPositionSphereModifier {
        center: writer.lit(Vec3::ZERO).expr(),
        radius: writer.lit(spawn_radius).expr(),
        dimension: ShapeDimension::Volume,
    };

    // Velocity is always set via SetAttributeModifier so both modes share
    // one concrete modifier type.
    let vel_expr = match &velocity {
        DecorVelocity::Sphere { speed } => writer
            .attr(Attribute::POSITION)
            .sub(writer.lit(Vec3::ZERO))
            .normalized()
            .mul(writer.lit(speed.0).uniform(writer.lit(speed.1))),
        DecorVelocity::Directional { speed, spread } => {
            let speed_expr = writer.lit(speed.0).uniform(writer.lit(speed.1));
            let spread_expr = writer
                .rand(VectorType::VEC3F)
                .mul(writer.lit(Vec3::splat(*spread)));
            writer.lit(Vec3::Z).mul(speed_expr).add(spread_expr)
        }
    };
    let init_vel = SetAttributeModifier::new(Attribute::VELOCITY, vel_expr.expr());

    let drag_expr = writer.lit(drag).expr();
    let gravity_expr = writer.lit(gravity).expr();
    let texture_slot = writer.lit(0u32).expr();
    let roundness_expr = writer.lit(0.0f32).expr();

    let mut module = writer.finish();
    module.add_texture_slot("decor");

    let mut effect = EffectAsset::new(capacity, spawner, module)
        .with_name(name)
        .init(init_age)
        .init(init_lifetime)
        .init(init_pos)
        .init(init_vel)
        .update(LinearDragModifier::new(drag_expr))
        .update(AccelModifier::new(gravity_expr))
        .render(ColorOverLifetimeModifier::new(color_gradient(color_stops)))
        .render(SizeOverLifetimeModifier {
            gradient: size_gradient(size_stops),
            screen_space_size: false,
        })
        .render(RoundModifier {
            roundness: roundness_expr,
        })
        .render(ParticleTextureModifier {
            texture_slot,
            sample_mapping: ImageSampleMapping::ModulateOpacityFromR,
        })
        .with_alpha_mode(alpha_mode);

    if along_velocity {
        effect = effect.render(OrientModifier {
            mode: OrientMode::AlongVelocity,
            rotation: None,
        });
    }
    effect
}

// ---------------------------------------------------------------------------
// Asset construction (Startup)
// ---------------------------------------------------------------------------

/// Builds all decorative effect assets + sprite textures once.
pub fn build_vfx_decor_assets(
    mut images: ResMut<Assets<Image>>,
    mut effects: ResMut<Assets<EffectAsset>>,
    mut vfx: ResMut<VfxAssets>,
) {
    if vfx.decor_speed_lines.is_some() {
        return;
    }

    let soft = images.add(soft_dot_image());
    let streak = images.add(streak_image());

    // Ice palette (HDR-ish bright values; Add alpha mode blooms nicely).
    let ice_core = Vec4::new(2.2, 2.6, 3.2, 1.0);
    let ice_mid = Vec4::new(0.5, 1.6, 2.6, 0.9);
    let ice_fade = Vec4::new(0.05, 0.4, 1.0, 0.0);

    // 1) Speed lines: directional jet, short life, heavy drag.
    vfx.decor_speed_lines = Some(effects.add(decor_effect(
        "vfx_speed_lines",
        256,
        SpawnerSettings::once(CpuValue::Single(28.0)),
        0.12,
        DecorVelocity::Directional {
            speed: (7.0, 15.0),
            spread: 2.2,
        },
        (0.10, 0.28),
        3.2,
        Vec3::ZERO,
        &[
            (0.0, ice_core),
            (0.4, ice_mid),
            (1.0, ice_fade),
        ],
        &[
            (0.0, Vec3::splat(0.10)),
            (1.0, Vec3::splat(0.02)),
        ],
        AlphaMode::Add,
        true,
    )));

    // 2) Residual crystals: slower radial shards with gravity.
    vfx.decor_crystals = Some(effects.add(decor_effect(
        "vfx_residual_crystals",
        128,
        SpawnerSettings::once(CpuValue::Single(16.0)),
        0.25,
        DecorVelocity::Sphere { speed: (0.8, 2.6) },
        (0.45, 0.9),
        1.4,
        Vec3::new(0.0, -3.5, 0.0),
        &[
            (0.0, ice_mid),
            (0.5, ice_core),
            (1.0, ice_fade),
        ],
        &[
            (0.0, Vec3::splat(0.07)),
            (0.6, Vec3::splat(0.05)),
            (1.0, Vec3::splat(0.01)),
        ],
        AlphaMode::Blend,
        false,
    )));

    // 4) Ice mist: continuous slow emitter while the effect lives.
    vfx.decor_ice_mist = Some(effects.add(decor_effect(
        "vfx_ice_mist",
        64,
        SpawnerSettings::rate(CpuValue::Single(18.0)),
        0.5,
        DecorVelocity::Sphere { speed: (0.15, 0.5) },
        (0.9, 1.5),
        0.9,
        Vec3::new(0.0, 0.5, 0.0),
        &[
            (0.0, Vec4::new(0.4, 0.8, 1.2, 0.0)),
            (0.3, Vec4::new(0.6, 1.0, 1.6, 0.28)),
            (1.0, Vec4::new(0.3, 0.6, 1.0, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.25)),
            (1.0, Vec3::splat(0.8)),
        ],
        AlphaMode::Blend,
        false,
    )));

    // 5) Hit sparks reuse speed_lines asset? Dedicated small burst.
    //    (kept in decor_speed_lines? no — separate handle below)
    vfx.decor_hit_sparks = Some(effects.add(decor_effect(
        "vfx_hit_sparks",
        128,
        SpawnerSettings::once(CpuValue::Single(14.0)),
        0.08,
        DecorVelocity::Sphere { speed: (3.0, 8.0) },
        (0.12, 0.32),
        2.6,
        Vec3::new(0.0, -5.0, 0.0),
        &[
            (0.0, ice_core),
            (0.6, ice_mid),
            (1.0, ice_fade),
        ],
        &[
            (0.0, Vec3::splat(0.08)),
            (1.0, Vec3::splat(0.015)),
        ],
        AlphaMode::Add,
        true,
    )));

    vfx.tex_soft = Some(soft);
    vfx.tex_streak = Some(streak);
    info!("[Vfx] decorative particle assets ready");
}

// ---------------------------------------------------------------------------
// Spawn helpers (children of a preset root entity)
// ---------------------------------------------------------------------------

fn spawn_particle_child(
    commands: &mut Commands,
    handle: &Handle<EffectAsset>,
    texture: &Handle<Image>,
    parent: Entity,
    offset: Vec3,
    rotation: Quat,
) {
    commands.spawn((
        ParticleEffect::new(handle.clone()),
        EffectMaterial {
            images: vec![texture.clone()],
        },
        Transform::from_translation(offset).with_rotation(rotation),
        ChildOf(parent),
    ));
}

/// Directional speed lines along `dir` (world direction at spawn time).
pub fn spawn_speed_lines(
    commands: &mut Commands,
    handle: &Handle<EffectAsset>,
    texture: &Handle<Image>,
    parent: Entity,
    offset: Vec3,
) {
    spawn_particle_child(commands, handle, texture, parent, offset, Quat::IDENTITY);
}

/// Alias kept for preset readability: aims speed lines along `dir`.
pub fn spawn_speed_lines_dir(
    commands: &mut Commands,
    handle: &Handle<EffectAsset>,
    texture: &Handle<Image>,
    parent: Entity,
    offset: Vec3,
    dir: Vec3,
) {
    let rot = Quat::from_rotation_arc(Vec3::Z, dir.normalize_or(Vec3::Z));
    spawn_particle_child(commands, handle, texture, parent, offset, rot);
}

/// Small radial spark burst for hit impacts.
pub fn spawn_hit_sparks(
    commands: &mut Commands,
    handle: &Handle<EffectAsset>,
    texture: &Handle<Image>,
    parent: Entity,
    offset: Vec3,
) {
    spawn_particle_child(commands, handle, texture, parent, offset, Quat::IDENTITY);
}

/// Slow-tumbling residual crystals.
pub fn spawn_residual_crystals(
    commands: &mut Commands,
    handle: &Handle<EffectAsset>,
    texture: &Handle<Image>,
    parent: Entity,
    offset: Vec3,
) {
    spawn_particle_child(commands, handle, texture, parent, offset, Quat::IDENTITY);
}

/// Rising ice mist (continuous emitter; dies with the parent).
pub fn spawn_ice_mist(
    commands: &mut Commands,
    handle: &Handle<EffectAsset>,
    texture: &Handle<Image>,
    parent: Entity,
    offset: Vec3,
) {
    spawn_particle_child(commands, handle, texture, parent, offset, Quat::IDENTITY);
}
