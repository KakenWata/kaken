//! Custom `Material` implementations for the Hero Core VFX layer.
//!
//! All materials are fully procedural WGSL (zero mandatory texture
//! dependencies) with HDR color uniforms that may exceed 1.0 for
//! Bloom pickup. Uniform layouts must match the `stylized_*.wgsl`
//! shaders in `assets/shaders/` exactly (binding order = field order).
//!
//! Blender parity notes (see `blender_pipeline::parity`):
//! - Colors are `LinearRgba`: values are linear-space, HDR-capable.
//!   Convert Blender sRGB picker values with `parity::srgb_to_linear`.
//! - `alpha_mode` mirrors Blender's blend intent: `Add` for additive
//!   flares, `Blend` for alpha-blended fire/slash, `Mask`-style hard
//!   cutouts are emitted by the shader as near-binary alpha.

use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::mesh::Mesh3d;
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError, TextureDimension,
    TextureFormat,
};
use bevy::shader::ShaderRef;

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

/// Double-sided, no depth-write pipeline tweak shared by all hero VFX
/// materials (open ribbons/flames must not self-clip).
fn specialize_transparent_fx(
    descriptor: &mut RenderPipelineDescriptor,
) -> Result<(), SpecializedMeshPipelineError> {
    descriptor.primitive.cull_mode = None;
    if let Some(depth) = &mut descriptor.depth_stencil {
        depth.depth_write_enabled = Some(false);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// SlashMaterial -> assets/shaders/stylized_slash.wgsl
// ---------------------------------------------------------------------------

/// Ice-slash hero material. `params.x` is driven by `VfxAnimator`
/// (0..1 sweep progress); `params.y` is elapsed seconds (shader time).
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct SlashMaterial {
    #[uniform(0)]
    pub params: Vec4,
    #[uniform(1)]
    pub hdr_core_color: LinearRgba,
    #[uniform(2)]
    pub hdr_edge_color: LinearRgba,
    #[uniform(3)]
    pub dissolve_edge_color: LinearRgba,
    #[uniform(4)]
    pub shape: Vec4,
}

impl SlashMaterial {
    /// Default Genshin-tier ice slash palette (HDR, linear space).
    /// White-hot core -> vivid ice cyan body -> deep sapphire/violet rim.
    pub fn ice() -> Self {
        Self {
            params: Vec4::new(0.0, 0.0, 1.0, 1.4),
            hdr_core_color: LinearRgba::new(2.4, 2.6, 3.0, 1.0),
            hdr_edge_color: LinearRgba::new(0.15, 1.6, 2.4, 1.0),
            dissolve_edge_color: LinearRgba::new(0.55, 0.12, 1.6, 1.0),
            shape: Vec4::new(0.10, 9.0, 0.45, 1.0),
        }
    }
}

impl Material for SlashMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/stylized_slash.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/stylized_slash.wgsl".into()
    }
    fn alpha_mode(&self) -> bevy::material::AlphaMode {
        bevy::material::AlphaMode::Blend
    }
    fn specialize(
        pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let _ = (pipeline, layout, key);
        specialize_transparent_fx(descriptor)
    }
}

// ---------------------------------------------------------------------------
// ShockwaveMaterial -> assets/shaders/stylized_shockwave.wgsl
// ---------------------------------------------------------------------------

/// Expanding polar shockwave / ice-nova material.
/// `params.x` = expansion progress 0..1 (driven by `VfxAnimator`).
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct ShockwaveMaterial {
    #[uniform(0)]
    pub params: Vec4,
    #[uniform(1)]
    pub hdr_core_color: LinearRgba,
    #[uniform(2)]
    pub hdr_edge_color: LinearRgba,
    #[uniform(3)]
    pub dissolve_edge_color: LinearRgba,
    #[uniform(4)]
    pub shape: Vec4,
}

impl ShockwaveMaterial {
    /// Default ice-nova palette.
    pub fn ice() -> Self {
        Self {
            params: Vec4::new(0.0, 0.0, 1.6, 0.06),
            hdr_core_color: LinearRgba::new(2.8, 3.0, 3.2, 1.0),
            hdr_edge_color: LinearRgba::new(0.2, 1.4, 2.2, 1.0),
            dissolve_edge_color: LinearRgba::new(0.5, 0.15, 1.4, 1.0),
            // fracture_scale, fresnel_power, dissolve_amount, fill_glow
            shape: Vec4::new(14.0, 2.6, 0.5, 0.8),
        }
    }
}

impl Material for ShockwaveMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/stylized_shockwave.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/stylized_shockwave.wgsl".into()
    }
    fn alpha_mode(&self) -> bevy::material::AlphaMode {
        bevy::material::AlphaMode::Blend
    }
    fn specialize(
        pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let _ = (pipeline, layout, key);
        specialize_transparent_fx(descriptor)
    }
}

// ---------------------------------------------------------------------------
// ImpactFlareMaterial -> assets/shaders/stylized_impact_flare.wgsl
// ---------------------------------------------------------------------------

/// Anime star-burst / cross-flare material (hit impacts, parry snaps).
/// `params.x` = elapsed seconds (shader computes its own envelope).
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct ImpactFlareMaterial {
    #[uniform(0)]
    pub params: Vec4,
    #[uniform(1)]
    pub hdr_core_color: LinearRgba,
    #[uniform(2)]
    pub hdr_edge_color: LinearRgba,
    #[uniform(3)]
    pub dissolve_edge_color: LinearRgba,
    #[uniform(4)]
    pub shape: Vec4,
}

impl ImpactFlareMaterial {
    /// Default 4-point ice flare.
    pub fn ice(points: f32) -> Self {
        Self {
            // elapsed, intensity, spike_count, spare
            params: Vec4::new(0.0, 2.2, points, 0.0),
            hdr_core_color: LinearRgba::new(3.2, 3.4, 3.6, 1.0),
            hdr_edge_color: LinearRgba::new(0.3, 1.7, 2.5, 1.0),
            dissolve_edge_color: LinearRgba::new(0.6, 0.15, 1.5, 1.0),
            // spike_power, cross_sharpness, cross_length, core_size
            shape: Vec4::new(3.0, 14.0, 0.35, 0.18),
        }
    }
}

impl Material for ImpactFlareMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/stylized_impact_flare.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/stylized_impact_flare.wgsl".into()
    }
    fn alpha_mode(&self) -> bevy::material::AlphaMode {
        bevy::material::AlphaMode::Add
    }
    fn specialize(
        pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let _ = (pipeline, layout, key);
        specialize_transparent_fx(descriptor)
    }
}

// ---------------------------------------------------------------------------
// ParryAuraMaterial -> assets/shaders/parry_aura.wgsl
// ---------------------------------------------------------------------------

/// Parry energy-shell material. Applied to duplicated *skinned* player
/// meshes so the aura follows the skeleton without touching the
/// character's original materials.
///
/// `params` = (intensity, time, inflate_distance, noise_scale)
/// `aura_shape` = (fresnel_power, flow_speed, noise_amount, vertical_fade)
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct ParryAuraMaterial {
    #[uniform(0)]
    pub params: Vec4,
    #[uniform(1)]
    pub hdr_core_color: LinearRgba,
    #[uniform(2)]
    pub hdr_edge_color: LinearRgba,
    #[uniform(3)]
    pub aura_shape: Vec4,
}

impl ParryAuraMaterial {
    /// Default premium orange/gold parry aura (HDR, linear space).
    pub fn parry() -> Self {
        Self {
            // intensity, time, inflate, noise_scale
            params: Vec4::new(0.0, 0.0, 0.07, 2.6),
            // 白熱コア → 橙エッジ
            // KAKEN_AURA_DEBUG=1 のとき検証用にマゼンタへ染める
            // （ドラゴンの火炎・オレンジ系エフェクトと区別するため）。
            hdr_core_color: if std::env::var_os("KAKEN_AURA_DEBUG").is_some() {
                LinearRgba::new(2.6, 0.2, 2.8, 1.0)
            } else {
                LinearRgba::new(2.6, 1.7, 0.7, 1.0)
            },
            hdr_edge_color: if std::env::var_os("KAKEN_AURA_DEBUG").is_some() {
                LinearRgba::new(1.8, 0.1, 2.2, 1.0)
            } else {
                LinearRgba::new(1.5, 0.42, 0.05, 1.0)
            },
            // fresnel_power, flow_speed, noise_amount, vertical_fade
            aura_shape: Vec4::new(1.5, 0.55, 0.5, 0.55),
        }
    }
}

impl Material for ParryAuraMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/parry_aura.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/parry_aura.wgsl".into()
    }
    fn alpha_mode(&self) -> bevy::material::AlphaMode {
        // KAKEN_AURA_DEBUG=1: 加算だと明背景で白飛びして判別不能なため
        // αブレンド＋不透明寄りにして発色を確認しやすくする。
        if std::env::var_os("KAKEN_AURA_DEBUG").is_some() {
            bevy::material::AlphaMode::Blend
        } else {
            bevy::material::AlphaMode::Add
        }
    }
    fn specialize(
        pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let _ = (pipeline, layout, key);
        specialize_transparent_fx(descriptor)
    }
}

// ---------------------------------------------------------------------------
// BlenderFireMaterial -> assets/shaders/stylized_fire_vat.wgsl
// ---------------------------------------------------------------------------

/// Animated Blender fire material.
///
/// `params`  = (time, mode, intensity, playback_speed)
///   mode 0 = procedural domain-warped FBM (no textures needed)
///   mode 1 = VAT texture reconstruction (see shader header / blender_pipeline)
/// `shape`   = (noise_scale, warp_amount, ramp_softness, emission_gain)
/// `extra`   = (procedural_amp, fresnel_power, alpha_cutoff, spare)
/// `vat`     = (vertex_count, frame_count, pos_amplitude, normal_weight)
/// `ramp_pos`= ColorRamp stop positions (must be ascending, 0..1)
/// `stop0..3`= HDR ramp colors (linear space)
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct BlenderFireMaterial {
    #[uniform(0)]
    pub params: Vec4,
    #[uniform(1)]
    pub shape: Vec4,
    #[uniform(2)]
    pub extra: Vec4,
    #[uniform(3)]
    pub vat: Vec4,
    #[uniform(4)]
    pub ramp_pos: Vec4,
    #[uniform(5)]
    pub stop0: LinearRgba,
    #[uniform(6)]
    pub stop1: LinearRgba,
    #[uniform(7)]
    pub stop2: LinearRgba,
    #[uniform(8)]
    pub stop3: LinearRgba,
    #[texture(9)]
    #[sampler(10)]
    pub vat_pos: Handle<Image>,
    #[texture(11)]
    #[sampler(12)]
    pub vat_nrm: Handle<Image>,
}

/// Fire displacement mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FireMode {
    /// Procedural domain-warped FBM (default, zero texture dependency).
    Procedural = 0,
    /// Baked VAT texture reconstruction.
    Vat = 1,
}

impl BlenderFireMaterial {
    /// Default stylized fire: deep red -> orange -> white-hot core.
    /// Ramp mirrors a typical Blender ColorRamp with 4 stops.
    pub fn default_fire(mode: FireMode, dummy_tex: Handle<Image>) -> Self {
        Self {
            params: Vec4::new(0.0, mode as u32 as f32, 1.0, 1.0),
            shape: Vec4::new(2.0, 1.0, 0.15, 1.6),
            extra: Vec4::new(0.35, 2.2, 0.38, 0.0),
            vat: Vec4::new(1.0, 1.0, 0.3, 0.0),
            ramp_pos: Vec4::new(0.0, 0.35, 0.62, 1.0),
            stop0: LinearRgba::new(0.35, 0.01, 0.005, 1.0),
            stop1: LinearRgba::new(1.4, 0.18, 0.01, 1.0),
            stop2: LinearRgba::new(2.6, 1.1, 0.25, 1.0),
            stop3: LinearRgba::new(3.2, 2.4, 1.4, 1.0),
            vat_pos: dummy_tex.clone(),
            vat_nrm: dummy_tex,
        }
    }
}

impl Material for BlenderFireMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/stylized_fire_vat.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/stylized_fire_vat.wgsl".into()
    }
    fn alpha_mode(&self) -> bevy::material::AlphaMode {
        bevy::material::AlphaMode::Blend
    }
    fn specialize(
        pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let _ = (pipeline, layout, key);
        specialize_transparent_fx(descriptor)
    }
}

// ---------------------------------------------------------------------------
// Shared dummy texture + template bundle
// ---------------------------------------------------------------------------

/// 1x1 mid-gray RGBA image used as a safe fallback for optional VAT
/// texture bindings (procedural mode never samples it).
pub fn dummy_vat_image() -> Image {
    Image::new(
        bevy::render::render_resource::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![128, 128, 128, 255],
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    )
}

/// Template materials + shared meshes + decorative particle handles.
/// Initialized once at Startup by `VfxPlugin`; spawners clone the
/// material templates per effect instance.
#[derive(Resource, Default)]
pub struct VfxAssets {
    pub slash_mesh: Option<Handle<Mesh>>,
    pub shockwave_mesh: Option<Handle<Mesh>>,
    pub flare_mesh: Option<Handle<Mesh>>,
    pub spike_mesh: Option<Handle<Mesh>>,
    pub fire_mesh: Option<Handle<Mesh>>,
    /// Index-UV grid matching the baked FlameCard VAT textures.
    pub vat_fire_mesh: Option<Handle<Mesh>>,
    /// True once the VAT PNGs are loaded and bound into
    /// `fire_material_vat` (see `load_vat_fire_textures`).
    pub vat_fire_ready: bool,
    /// In-flight VAT texture loads (None until first system run).
    pub vat_pos_handle: Option<Handle<Image>>,
    pub vat_nrm_handle: Option<Handle<Image>>,

    pub slash_material: Option<SlashMaterial>,
    pub shockwave_material: Option<ShockwaveMaterial>,
    pub flare_material: Option<ImpactFlareMaterial>,
    pub fire_material_procedural: Option<BlenderFireMaterial>,
    pub fire_material_vat: Option<BlenderFireMaterial>,

    /// Decorative Hanabi effect handles (secondary layer only).
    pub decor_speed_lines: Option<Handle<bevy_hanabi::EffectAsset>>,
    pub decor_crystals: Option<Handle<bevy_hanabi::EffectAsset>>,
    pub decor_ice_mist: Option<Handle<bevy_hanabi::EffectAsset>>,
    pub decor_hit_sparks: Option<Handle<bevy_hanabi::EffectAsset>>,
    /// Particle sprite textures.
    pub tex_soft: Option<Handle<Image>>,
    pub tex_streak: Option<Handle<Image>>,
}

/// Per-instance material clone helpers. Each call allocates a fresh
/// material asset so per-effect uniforms (progress/time) stay independent.
pub struct VfxMaterialWriter<'w> {
    pub slash: ResMut<'w, Assets<SlashMaterial>>,
    pub shockwave: ResMut<'w, Assets<ShockwaveMaterial>>,
    pub flare: ResMut<'w, Assets<ImpactFlareMaterial>>,
    pub fire: ResMut<'w, Assets<BlenderFireMaterial>>,
}

impl VfxMaterialWriter<'_> {
    pub fn slash(&mut self, base: &SlashMaterial) -> Handle<SlashMaterial> {
        self.slash.add(base.clone())
    }
    pub fn shockwave(&mut self, base: &ShockwaveMaterial) -> Handle<ShockwaveMaterial> {
        self.shockwave.add(base.clone())
    }
    pub fn flare(&mut self, base: &ImpactFlareMaterial) -> Handle<ImpactFlareMaterial> {
        self.flare.add(base.clone())
    }
    pub fn fire(&mut self, base: &BlenderFireMaterial) -> Handle<BlenderFireMaterial> {
        self.fire.add(base.clone())
    }
}

/// Spawn a decorative Hanabi particle layer as a child of `parent`.
/// `dir` orients streak-style effects; `ZERO` = omnidirectional.
pub fn spawn_decor_layer(
    commands: &mut Commands,
    _vfx: &VfxAssets,
    handle: &Handle<bevy_hanabi::EffectAsset>,
    texture: &Handle<Image>,
    parent: Entity,
    offset: Vec3,
) {
    commands.spawn((
        bevy_hanabi::ParticleEffect::new(handle.clone()),
        bevy_hanabi::EffectMaterial {
            images: vec![texture.clone()],
        },
        Transform::from_translation(offset),
        ChildOf(parent),
    ));
}

/// Mesh bundle helper for hero-layer entities.
pub fn hero_mesh_bundle(mesh: Handle<Mesh>) -> Mesh3d {
    Mesh3d(mesh)
}
