//! Effect lifetime, animation driver, and preset spawn helpers for the
//! Hero Core VFX layer.
//!
//! `VfxLifetime` despawns an entity (and its `ChildOf` descendants) when
//! the timer finishes. `VfxAnimator` writes eased progress/time values
//! into the entity's custom material uniforms each frame and optionally
//! scales the entity (e.g. impact flare shrink).
//!
//! Preset spawn functions (`spawn_heavy_ice_slash`, `spawn_ice_explosion`,
//! `spawn_hit_impact`, `spawn_blender_fire`) assemble the full 3-layer
//! stack: Hero Core meshes+shaders, optional mesh accents, and Hanabi
//! decorative particles (never the hero silhouette).

use bevy::prelude::*;

use crate::vfx::materials::{
    BlenderFireMaterial, FireMode, ImpactFlareMaterial, ShockwaveMaterial, SlashMaterial,
    VfxAssets, VfxMaterialWriter,
};
use crate::vfx::particles as vfx_particles;

// ---------------------------------------------------------------------------
// Components
// ---------------------------------------------------------------------------

/// Despawns the entity (and children) when the timer completes.
#[derive(Component)]
pub struct VfxLifetime {
    pub timer: Timer,
}

impl VfxLifetime {
    pub fn secs(seconds: f32) -> Self {
        Self {
            timer: Timer::from_seconds(seconds, TimerMode::Once),
        }
    }
}

/// Easing curve applied to normalized time before it reaches shaders.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VfxEasing {
    Linear,
    EaseOutCubic,
    EaseInCubic,
    EaseOutExpo,
    EaseInExpo,
}

impl VfxEasing {
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            VfxEasing::Linear => t,
            VfxEasing::EaseOutCubic => 1.0 - (1.0 - t).powi(3),
            VfxEasing::EaseInCubic => t * t * t,
            VfxEasing::EaseOutExpo => {
                if t >= 1.0 {
                    1.0
                } else {
                    1.0 - 2f32.powf(-10.0 * t)
                }
            }
            VfxEasing::EaseInExpo => {
                if t <= 0.0 {
                    0.0
                } else {
                    2f32.powf(10.0 * (t - 1.0))
                }
            }
        }
    }
}

/// Which material uniform the animator drives.
#[derive(Clone)]
pub enum VfxAnimTarget {
    /// `SlashMaterial.params.x` = eased progress, `.y` = elapsed time.
    Slash(Handle<SlashMaterial>),
    /// `ShockwaveMaterial.params.x` = eased progress, `.y` = elapsed.
    Shockwave(Handle<ShockwaveMaterial>),
    /// `ImpactFlareMaterial.params.x` = elapsed seconds (shader envelope).
    Flare(Handle<ImpactFlareMaterial>),
    /// `BlenderFireMaterial.params.x` = elapsed seconds (looping fire).
    Fire(Handle<BlenderFireMaterial>),
}

/// Drives material uniforms and optional uniform scale over `duration`.
/// For fire (looping), set `duration` to the effect lifetime; the shader
/// time keeps advancing while alive.
#[derive(Component)]
pub struct VfxAnimator {
    pub elapsed: f32,
    pub duration: f32,
    pub easing: VfxEasing,
    pub target: VfxAnimTarget,
    /// Optional end scale (lerped linearly over duration). `None` = no scale anim.
    pub scale_end: Option<f32>,
    pub finished: bool,
}

impl VfxAnimator {
    pub fn new(duration: f32, easing: VfxEasing, target: VfxAnimTarget) -> Self {
        Self {
            elapsed: 0.0,
            duration: duration.max(0.0001),
            easing,
            target,
            scale_end: None,
            finished: false,
        }
    }

    /// Convenience: animate scale from current (1.0) to `end` linearly.
    pub fn with_scale_end(mut self, end: f32) -> Self {
        self.scale_end = Some(end);
        self
    }
}

// ---------------------------------------------------------------------------
// Systems
// ---------------------------------------------------------------------------

/// Advances `VfxAnimator` and `VfxLifetime`. Runs in `Update`; respects
/// the gameplay pause flag like every other game-logic system.
#[allow(clippy::too_many_arguments)]
pub fn update_vfx(
    mut commands: Commands,
    time: Res<Time>,
    pause: Option<Res<crate::gameplay::PauseMenuState>>,
    mut animators: Query<(Entity, &mut VfxAnimator, &mut Transform)>,
    mut lifetimes: Query<(Entity, &mut VfxLifetime)>,
    mut slash_mats: ResMut<Assets<SlashMaterial>>,
    mut shock_mats: ResMut<Assets<ShockwaveMaterial>>,
    mut flare_mats: ResMut<Assets<ImpactFlareMaterial>>,
    mut fire_mats: ResMut<Assets<BlenderFireMaterial>>,
) {
    if pause.is_some_and(|p| p.open) {
        return;
    }
    let dt = time.delta_secs();

    for (entity, mut animator, mut transform) in &mut animators {
        animator.elapsed += dt;
        let raw_t = (animator.elapsed / animator.duration).clamp(0.0, 1.0);
        let eased = animator.easing.apply(raw_t);

        match &animator.target {
            VfxAnimTarget::Slash(handle) => {
                if let Some(mut mat) = slash_mats.get_mut(handle) {
                    mat.params.x = eased;
                    mat.params.y = animator.elapsed;
                }
            }
            VfxAnimTarget::Shockwave(handle) => {
                if let Some(mut mat) = shock_mats.get_mut(handle) {
                    mat.params.x = eased;
                    mat.params.y = animator.elapsed;
                }
            }
            VfxAnimTarget::Flare(handle) => {
                if let Some(mut mat) = flare_mats.get_mut(handle) {
                    mat.params.x = animator.elapsed;
                }
            }
            VfxAnimTarget::Fire(handle) => {
                if let Some(mut mat) = fire_mats.get_mut(handle) {
                    mat.params.x = animator.elapsed;
                }
            }
        }

        if let Some(end) = animator.scale_end {
            let s = 1.0f32.lerp(end, raw_t);
            transform.scale = Vec3::splat(s.max(0.001));
        }

        if raw_t >= 1.0 {
            animator.finished = true;
            // Lifetime component (if any) handles despawn; mark done anyway.
            let _ = entity;
        }
    }

    for (entity, mut lifetime) in &mut lifetimes {
        lifetime.timer.tick(time.delta());
        if lifetime.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

// ---------------------------------------------------------------------------
// Preset parameter structs
// ---------------------------------------------------------------------------

/// Tunables for `spawn_heavy_ice_slash`.
#[derive(Clone)]
pub struct IceSlashPreset {
    /// Arc sweep angle in degrees.
    pub arc_deg: f32,
    /// Inner/outer band radii (meters).
    pub inner_radius: f32,
    pub outer_radius: f32,
    /// Ribbon mesh density.
    pub arc_segments: usize,
    pub width_segments: usize,
    /// Ribbon twist/camber for 3D curl.
    pub twist: f32,
    pub camber: f32,
    /// Slash animation duration (seconds).
    pub duration: f32,
    /// Shockwave radius multiplier.
    pub shockwave_scale: f32,
    /// Impact flare size.
    pub flare_scale: f32,
    /// Include decorative speed-line particles.
    pub with_speed_lines: bool,
}

impl Default for IceSlashPreset {
    fn default() -> Self {
        Self {
            arc_deg: 130.0,
            inner_radius: 0.9,
            outer_radius: 1.9,
            arc_segments: 48,
            width_segments: 6,
            twist: 0.35,
            camber: 0.15,
            duration: 0.22,
            shockwave_scale: 0.8,
            flare_scale: 0.7,
            with_speed_lines: true,
        }
    }
}

/// Tunables for `spawn_ice_explosion`.
#[derive(Clone)]
pub struct IceExplosionPreset {
    pub radius: f32,
    pub dome_height: f32,
    pub rings: usize,
    pub segments: usize,
    pub duration: f32,
    pub spike_count: usize,
    pub with_crystals: bool,
    pub with_mist: bool,
}

impl Default for IceExplosionPreset {
    fn default() -> Self {
        Self {
            radius: 2.4,
            dome_height: 0.9,
            rings: 10,
            segments: 48,
            duration: 0.55,
            spike_count: 10,
            with_crystals: true,
            with_mist: true,
        }
    }
}

/// Tunables for `spawn_hit_impact`.
#[derive(Clone)]
pub struct HitImpactPreset {
    pub radius: f32,
    pub points: f32,
    pub duration: f32,
    pub scale: f32,
    pub with_sparks: bool,
}

impl Default for HitImpactPreset {
    fn default() -> Self {
        Self {
            radius: 0.8,
            points: 4.0,
            duration: 0.35,
            scale: 1.0,
            with_sparks: true,
        }
    }
}

/// Tunables for `spawn_blender_fire`.
#[derive(Clone)]
pub struct BlenderFirePreset {
    pub mode: FireMode,
    pub card_size: f32,
    pub card_count: usize,
    pub intensity: f32,
    pub playback_speed: f32,
    /// VAT layout overrides (mode 1 only). `0.0` keeps the material
    /// template's baked values (filled by `load_vat_fire_textures`).
    pub vat_vertex_count: f32,
    pub vat_frame_count: f32,
    /// World-space max vertex offset (`max_offset` in the bake JSON).
    pub vat_pos_amplitude: f32,
    pub vat_normal_weight: f32,
}

impl Default for BlenderFirePreset {
    fn default() -> Self {
        Self {
            mode: FireMode::Procedural,
            card_size: 1.6,
            card_count: 3,
            intensity: 1.0,
            playback_speed: 1.0,
            vat_vertex_count: 0.0,
            vat_frame_count: 0.0,
            vat_pos_amplitude: 0.0,
            vat_normal_weight: 1.0,
        }
    }
}

// ---------------------------------------------------------------------------
// Preset spawn helpers (Hero Core + decorative layers)
// ---------------------------------------------------------------------------

/// Heavy ice slash: crescent ribbon hero + mini shockwave + impact flare
/// + optional Hanabi speed lines. Returns the root entity.
#[allow(clippy::too_many_arguments)]
pub fn spawn_heavy_ice_slash(
    commands: &mut Commands,
    vfx: &VfxAssets,
    mats: &mut VfxMaterialWriter,
    transform: Transform,
    preset: &IceSlashPreset,
) -> Entity {
    let root = commands
        .spawn((
            transform,
            GlobalTransform::default(),
            Visibility::Inherited,
            VfxLifetime::secs(preset.duration + 0.25),
        ))
        .id();

    // --- Hero: crescent slash ribbon ---
    if let (Some(mesh), Some(mat)) = (vfx.slash_mesh.clone(), vfx.slash_material.clone()) {
        let handle = mats.slash(&mat);
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d::<SlashMaterial>(handle.clone()),
            VfxAnimator::new(
                preset.duration,
                VfxEasing::EaseOutCubic,
                VfxAnimTarget::Slash(handle),
            ),
            ChildOf(root),
        ));
    }

    // --- Accent: small shockwave at slash center ---
    if let (Some(mesh), Some(mat)) = (vfx.shockwave_mesh.clone(), vfx.shockwave_material.clone()) {
        let mut m = mat;
        m.params.z = 1.2; // intensity
        let handle = mats.shockwave(&m);
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d::<ShockwaveMaterial>(handle.clone()),
            VfxAnimator::new(
                preset.duration * 0.9,
                VfxEasing::EaseOutExpo,
                VfxAnimTarget::Shockwave(handle),
            )
            .with_scale_end(preset.shockwave_scale * 2.2),
            Transform::from_scale(Vec3::splat(0.6)),
            ChildOf(root),
        ));
    }

    // --- Accent: impact flare at the leading edge ---
    if let (Some(mesh), Some(mat)) = (vfx.flare_mesh.clone(), vfx.flare_material.clone()) {
        let handle = mats.flare(&mat);
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d::<ImpactFlareMaterial>(handle.clone()),
            VfxAnimator::new(0.35, VfxEasing::Linear, VfxAnimTarget::Flare(handle))
                .with_scale_end(preset.flare_scale),
            Transform::from_xyz(0.0, 0.0, 0.05).with_scale(Vec3::splat(preset.flare_scale)),
            ChildOf(root),
        ));
    }

    // --- Decorative: speed lines (never the silhouette) ---
    if preset.with_speed_lines
        && let (Some(fx), Some(tex)) = (vfx.decor_speed_lines.clone(), vfx.tex_streak.clone())
    {
        vfx_particles::spawn_speed_lines(commands, &fx, &tex, root, Vec3::ZERO);
    }

    root
}

/// Ice explosion / nova: shockwave dome hero + burst spikes + crystals
/// + mist. Returns the root entity.
#[allow(clippy::too_many_arguments)]
pub fn spawn_ice_explosion(
    commands: &mut Commands,
    vfx: &VfxAssets,
    mats: &mut VfxMaterialWriter,
    transform: Transform,
    preset: &IceExplosionPreset,
) -> Entity {
    let root = commands
        .spawn((
            transform,
            GlobalTransform::default(),
            Visibility::Inherited,
            VfxLifetime::secs(preset.duration + 0.4),
        ))
        .id();

    // --- Hero: shockwave dome ---
    if let (Some(mesh), Some(mat)) = (vfx.shockwave_mesh.clone(), vfx.shockwave_material.clone()) {
        let mut m = mat;
        m.params.z = 1.8;
        let handle = mats.shockwave(&m);
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d::<ShockwaveMaterial>(handle.clone()),
            VfxAnimator::new(
                preset.duration,
                VfxEasing::EaseOutExpo,
                VfxAnimTarget::Shockwave(handle),
            )
            .with_scale_end(preset.radius * 1.4),
            Transform::from_scale(Vec3::splat(0.2)),
            ChildOf(root),
        ));
    }

    // --- Accent: radial burst spikes ---
    if let Some(mesh) = vfx.spike_mesh.clone() {
        let mut m = ImpactFlareMaterial::ice(8.0);
        m.params.y = 1.6;
        let handle = mats.flare(&m);
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d::<ImpactFlareMaterial>(handle.clone()),
            VfxAnimator::new(
                preset.duration * 0.8,
                VfxEasing::EaseOutCubic,
                VfxAnimTarget::Flare(handle),
            )
            .with_scale_end(preset.radius * 0.9),
            Transform::from_scale(Vec3::splat(0.3)),
            ChildOf(root),
        ));
    }

    // --- Decorative layers ---
    if preset.with_crystals
        && let (Some(fx), Some(tex)) = (vfx.decor_crystals.clone(), vfx.tex_soft.clone())
    {
        vfx_particles::spawn_residual_crystals(commands, &fx, &tex, root, Vec3::ZERO);
    }
    if preset.with_mist
        && let (Some(fx), Some(tex)) = (vfx.decor_ice_mist.clone(), vfx.tex_soft.clone())
    {
        vfx_particles::spawn_ice_mist(commands, &fx, &tex, root, Vec3::new(0.0, 0.3, 0.0));
    }

    root
}

/// Parry/guard ring: a flattened shockwave dome that reads as an
/// expanding ground ring ("time stops" parry flash). Returns root.
pub fn spawn_parry_ring(
    commands: &mut Commands,
    vfx: &VfxAssets,
    mats: &mut VfxMaterialWriter,
    transform: Transform,
    radius: f32,
) -> Entity {
    let root = commands
        .spawn((
            transform,
            GlobalTransform::default(),
            Visibility::Inherited,
            VfxLifetime::secs(0.45),
        ))
        .id();

    // Flattened ring layer: an intermediate node squashes Y so the
    // expanding dome reads as a ground ring. The animator splats the
    // child scale uniformly, so the squash must live on the parent.
    let ring_node = commands
        .spawn((
            Transform::from_scale(Vec3::new(1.0, 0.22, 1.0)),
            Visibility::Inherited,
            ChildOf(root),
        ))
        .id();
    if let (Some(mesh), Some(mat)) = (vfx.shockwave_mesh.clone(), vfx.shockwave_material.clone()) {
        let mut m = mat;
        m.params.z = 2.2; // brighter rim for the parry read
        let handle = mats.shockwave(&m);
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d::<ShockwaveMaterial>(handle.clone()),
            VfxAnimator::new(
                0.4,
                VfxEasing::EaseOutExpo,
                VfxAnimTarget::Shockwave(handle),
            )
            .with_scale_end(radius * 1.6),
            ChildOf(ring_node),
        ));
    }

    if let (Some(mesh), Some(mat)) = (vfx.flare_mesh.clone(), vfx.flare_material.clone()) {
        let handle = mats.flare(&mat);
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d::<ImpactFlareMaterial>(handle.clone()),
            VfxAnimator::new(0.18, VfxEasing::EaseOutCubic, VfxAnimTarget::Flare(handle))
                .with_scale_end(radius * 0.5),
            Transform::from_scale(Vec3::splat(radius * 0.55)),
            ChildOf(root),
        ));
    }

    root
}

/// Parry success body-burst: a restrained orange energy dome that
/// expands from the player's center (`StylizedVfxEvent::ParryBurst`).
/// Unlike `spawn_parry_ring` (flat ground ring at the contact point)
/// this is a full spherical pulse reading as "the aura detonates".
pub fn spawn_parry_burst(
    commands: &mut Commands,
    vfx: &VfxAssets,
    mats: &mut VfxMaterialWriter,
    transform: Transform,
    radius: f32,
) -> Entity {
    let root = commands
        .spawn((
            transform,
            GlobalTransform::default(),
            Visibility::Inherited,
            VfxLifetime::secs(0.45),
        ))
        .id();

    if let (Some(mesh), Some(mat)) = (vfx.shockwave_mesh.clone(), vfx.shockwave_material.clone())
    {
        let mut m = mat;
        // オレンジ/金のパリィ・バースト色（HDR, linear space）。
        m.hdr_core_color = LinearRgba::new(3.0, 1.5, 0.35, 1.0);
        m.hdr_edge_color = LinearRgba::new(1.6, 0.5, 0.05, 1.0);
        m.dissolve_edge_color = LinearRgba::new(1.2, 0.3, 0.02, 1.0);
        m.params.z = 2.4; // intensity
        let handle = mats.shockwave(&m);
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d::<ShockwaveMaterial>(handle.clone()),
            VfxAnimator::new(
                0.4,
                VfxEasing::EaseOutExpo,
                VfxAnimTarget::Shockwave(handle),
            )
            .with_scale_end(radius * 1.8),
            Transform::from_scale(Vec3::splat(radius * 0.5)),
            ChildOf(root),
        ));
    }

    root
}

/// Hit impact: crisp 4/8-point flare + spark decorative layer.
/// Snaps on in ~0.05s and decays; returns the root entity.
pub fn spawn_hit_impact(
    commands: &mut Commands,
    vfx: &VfxAssets,
    mats: &mut VfxMaterialWriter,
    transform: Transform,
    preset: &HitImpactPreset,
) -> Entity {
    let root = commands
        .spawn((
            transform,
            GlobalTransform::default(),
            Visibility::Inherited,
            VfxLifetime::secs(preset.duration + 0.1),
        ))
        .id();

    if let (Some(mesh), Some(mat)) = (vfx.flare_mesh.clone(), vfx.flare_material.clone()) {
        let mut m = mat;
        m.params.z = preset.points;
        let handle = mats.flare(&m);
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d::<ImpactFlareMaterial>(handle.clone()),
            VfxAnimator::new(
                preset.duration,
                VfxEasing::Linear,
                VfxAnimTarget::Flare(handle),
            )
            .with_scale_end(preset.scale * 0.4),
            Transform::from_scale(Vec3::splat(preset.scale * preset.radius)),
            ChildOf(root),
        ));
    }

    if preset.with_sparks
        && let (Some(fx), Some(tex)) = (vfx.decor_hit_sparks.clone(), vfx.tex_streak.clone())
    {
        vfx_particles::spawn_hit_sparks(commands, &fx, &tex, root, Vec3::ZERO);
    }

    root
}

/// Blender fire: N crossed fire cards with `BlenderFireMaterial`.
/// Mode 0 = procedural FBM (zero texture deps); mode 1 = VAT textures
/// (requires `vat_pos`/`vat_nrm` images bound into the material template
/// beforehand — see `blender_pipeline`).
#[allow(clippy::too_many_arguments)]
pub fn spawn_blender_fire(
    commands: &mut Commands,
    vfx: &VfxAssets,
    mats: &mut VfxMaterialWriter,
    transform: Transform,
    preset: &BlenderFirePreset,
    lifetime_secs: f32,
) -> Entity {
    let root = commands
        .spawn((
            transform,
            GlobalTransform::default(),
            Visibility::Inherited,
            VfxLifetime::secs(lifetime_secs),
        ))
        .id();

    let template = match preset.mode {
        FireMode::Procedural => vfx.fire_material_procedural.clone(),
        FireMode::Vat => vfx.fire_material_vat.clone(),
    };
    let Some(base) = template else {
        return root;
    };
    // VAT mode needs the index-UV grid matching the baked mesh;
    // fall back to the polar card if the VAT mesh is unavailable.
    let mesh = match preset.mode {
        FireMode::Vat => vfx.vat_fire_mesh.clone().or_else(|| vfx.fire_mesh.clone()),
        FireMode::Procedural => vfx.fire_mesh.clone(),
    };
    let Some(mesh) = mesh else {
        return root;
    };

    for i in 0..preset.card_count.max(1) {
        let mut m = base.clone();
        m.params.z = preset.intensity;
        m.params.w = preset.playback_speed;
        if preset.mode == FireMode::Vat && preset.vat_vertex_count > 0.0 {
            m.vat = Vec4::new(
                preset.vat_vertex_count,
                preset.vat_frame_count,
                preset.vat_pos_amplitude,
                preset.vat_normal_weight,
            );
        }
        let handle = mats.fire(&m);
        // Crossed cards: rotate each card around Z for volume coverage.
        let spin = (i as f32 / preset.card_count as f32) * std::f32::consts::PI;
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d::<BlenderFireMaterial>(handle.clone()),
            VfxAnimator::new(
                lifetime_secs,
                VfxEasing::Linear,
                VfxAnimTarget::Fire(handle),
            ),
            Transform::from_rotation(
                Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2) * Quat::from_rotation_z(spin),
            )
            .with_scale(Vec3::splat(preset.card_size)),
            ChildOf(root),
        ));
    }

    root
}
