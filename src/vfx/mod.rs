//! Hero Core VFX layer for COLD COLOSSEUM.
//!
//! 3-layer architecture:
//! - **Hero Core** (`meshes` + `materials` + `spawner`): custom meshes
//!   driven by custom WGSL shaders (`assets/shaders/stylized_*.wgsl`).
//! - **Decorative** (`particles`): `bevy_hanabi` presets — sparks, speed
//!   lines, crystals, mist. Never the hero silhouette.
//! - **Juice** (`juice`): hit-stop bridging, camera shake, FOV punch.
//!
//! The Blender→Bevy migration foundation lives in `crate::blender_pipeline`
//! (color parity, VAT export tooling, socket conventions).

pub mod bridge;
pub mod juice;
pub mod materials;
pub mod meshes;
pub mod particles;
pub mod spawner;

use bevy::prelude::*;

use materials::{
    BlenderFireMaterial, FireMode, ImpactFlareMaterial, ParryAuraMaterial, ShockwaveMaterial,
    SlashMaterial, VfxAssets, dummy_vat_image,
};
use meshes as vfx_meshes;

/// Registers the Hero Core VFX layer: shared meshes/materials, the
/// lifetime/animator systems, decorative particles and juice feedback.
pub struct VfxPlugin;

impl Plugin for VfxPlugin {
    fn build(&self, app: &mut App) {
        use crate::gameplay::{VFX_HANABI_DECOR, VFX_HERO_CORE, VFX_JUICE};

        app.init_resource::<VfxAssets>()
            .init_asset::<ParryAuraMaterial>()
            .add_message::<juice::HitJuiceEvent>()
            .add_message::<bridge::StylizedVfxEvent>();

        if VFX_HERO_CORE {
            app.init_asset::<SlashMaterial>()
                .init_asset::<ShockwaveMaterial>()
                .init_asset::<ImpactFlareMaterial>()
                .init_asset::<BlenderFireMaterial>()
                .add_systems(Startup, setup_vfx_assets)
                .add_systems(
                    Update,
                    load_vat_fire_textures.run_if(in_state(crate::AppState::InGame)),
                )
                .add_systems(
                    Update,
                    spawner::update_vfx.run_if(in_state(crate::AppState::InGame)),
                )
                .add_systems(
                    Update,
                    consume_stylized_vfx
                        .after(spawner::update_vfx)
                        .run_if(in_state(crate::AppState::InGame)),
                );
        }
        if VFX_HANABI_DECOR {
            app.add_systems(Startup, particles::build_vfx_decor_assets);
        }
        if VFX_JUICE {
            app.init_resource::<juice::JuiceShake>()
                .init_resource::<juice::JuiceFovPunch>()
                .add_systems(
                    Update,
                    juice::consume_hit_juice.run_if(in_state(crate::AppState::InGame)),
                )
                .add_systems(
                    PostUpdate,
                    juice::apply_juice_camera
                        .before(bevy::transform::TransformSystems::Propagate)
                        .run_if(in_state(crate::AppState::InGame)),
                );
        }
    }
}

/// Turns [`bridge::StylizedVfxEvent`] messages into Hero Core entities.
/// Runs only while `VFX_HERO_CORE` is enabled (registered inside that
/// gate in [`VfxPlugin::build`]).
#[allow(clippy::too_many_arguments)]
fn consume_stylized_vfx(
    mut commands: Commands,
    mut events: MessageReader<bridge::StylizedVfxEvent>,
    vfx: Res<VfxAssets>,
    slash_mats: ResMut<Assets<SlashMaterial>>,
    shock_mats: ResMut<Assets<ShockwaveMaterial>>,
    flare_mats: ResMut<Assets<ImpactFlareMaterial>>,
    fire_mats: ResMut<Assets<BlenderFireMaterial>>,
) {
    if events.is_empty() {
        return;
    }
    let mut mats = materials::VfxMaterialWriter {
        slash: slash_mats,
        shockwave: shock_mats,
        flare: flare_mats,
        fire: fire_mats,
    };
    for event in events.read() {
        match *event {
            bridge::StylizedVfxEvent::Slash {
                position,
                rotation,
                scale,
            } => {
                let mut preset = spawner::IceSlashPreset::default();
                preset.outer_radius *= scale;
                preset.inner_radius *= scale;
                preset.flare_scale *= scale;
                spawner::spawn_heavy_ice_slash(
                    &mut commands,
                    &vfx,
                    &mut mats,
                    Transform::from_translation(position).with_rotation(rotation),
                    &preset,
                );
            }
            bridge::StylizedVfxEvent::Impact {
                position,
                scale,
                points,
            } => {
                let mut preset = spawner::HitImpactPreset::default();
                preset.scale = scale;
                preset.points = points;
                preset.radius *= scale;
                spawner::spawn_hit_impact(
                    &mut commands,
                    &vfx,
                    &mut mats,
                    Transform::from_translation(position),
                    &preset,
                );
            }
            bridge::StylizedVfxEvent::Explosion { position, radius } => {
                let mut preset = spawner::IceExplosionPreset::default();
                preset.radius = radius;
                spawner::spawn_ice_explosion(
                    &mut commands,
                    &vfx,
                    &mut mats,
                    Transform::from_translation(position),
                    &preset,
                );
            }
            bridge::StylizedVfxEvent::Ring { position, radius } => {
                spawner::spawn_parry_ring(
                    &mut commands,
                    &vfx,
                    &mut mats,
                    Transform::from_translation(position),
                    radius,
                );
            }
            bridge::StylizedVfxEvent::ParryBurst { position, radius } => {
                spawner::spawn_parry_burst(
                    &mut commands,
                    &vfx,
                    &mut mats,
                    Transform::from_translation(position),
                    radius,
                );
            }
            bridge::StylizedVfxEvent::Fire {
                position,
                rotation,
                scale,
                mode,
                duration,
                attach_to,
            } => {
                let mut preset = spawner::BlenderFirePreset::default();
                preset.mode = mode;
                preset.card_size *= scale;
                // When attached, `position`/`rotation` act as the LOCAL
                // transform relative to the parent entity.
                let root = spawner::spawn_blender_fire(
                    &mut commands,
                    &vfx,
                    &mut mats,
                    Transform::from_translation(position).with_rotation(rotation),
                    &preset,
                    duration,
                );
                if let Some(parent) = attach_to {
                    commands.entity(root).insert(ChildOf(parent));
                }
            }
        }
    }
}

/// Builds shared meshes and material templates once at Startup.
/// Materials are templates — spawners clone them per effect instance.
fn setup_vfx_assets(
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut vfx: ResMut<VfxAssets>,
) {
    if vfx.slash_mesh.is_some() {
        return;
    }

    // Hero meshes (procedural, high density).
    vfx.slash_mesh = Some(meshes.add(vfx_meshes::slash_ribbon_mesh(
        140.0, 0.85, 1.95, 56, 8, 0.4, 0.18,
    )));
    vfx.shockwave_mesh = Some(meshes.add(vfx_meshes::shockwave_dome_mesh(1.0, 12, 64, 0.55)));
    vfx.flare_mesh = Some(meshes.add(vfx_meshes::flare_disc_mesh(64, 10, 1.0)));
    vfx.spike_mesh = Some(meshes.add(vfx_meshes::burst_spikes_mesh(10, 1.6, 0.35, 0.09, 0.03)));
    // Fire cards: polar disc gives the shader room for domain-warped FBM.
    vfx.fire_mesh = Some(meshes.add(vfx_meshes::fire_card_mesh(1.0, 16, 48)));
    // VAT card: 21x21 grid (441 verts) matching FlameCard_vat_* bake.
    vfx.vat_fire_mesh = Some(meshes.add(vfx_meshes::vat_fire_card_mesh(1.0, 20, 20)));

    // Material templates (spawned clones are added to Assets<> on demand).
    vfx.slash_material = Some(SlashMaterial::ice());
    vfx.shockwave_material = Some(ShockwaveMaterial::ice());
    vfx.flare_material = Some(ImpactFlareMaterial::ice(4.0));

    let dummy = images.add(dummy_vat_image());
    vfx.fire_material_procedural = Some(BlenderFireMaterial::default_fire(
        FireMode::Procedural,
        dummy.clone(),
    ));
    vfx.fire_material_vat = Some(BlenderFireMaterial::default_fire(FireMode::Vat, dummy));

    info!("[Vfx] hero core assets ready");
}

// ---------------------------------------------------------------------------
// VAT fire texture loading
// ---------------------------------------------------------------------------

const VAT_POS_PATH: &str = "3d/vfx/FlameCard_vat_pos.png";
const VAT_NRM_PATH: &str = "3d/vfx/FlameCard_vat_nrm.png";
const VAT_META_JSON: &str = include_str!("../../assets/3d/vfx/FlameCard_vat.json");

/// Minimal JSON number lookup for the bake metadata (flat object with
/// scalar fields only — avoids pulling in a JSON dependency).
fn vat_meta_f32(json: &str, key: &str) -> Option<f32> {
    let needle = format!("\"{key}\"");
    let start = json.find(&needle)? + needle.len();
    let rest = json[start..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let end = rest
        .find(|c: char| {
            !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e' || c == 'E' || c == '+')
        })
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

/// Loads the baked FlameCard VAT textures and binds them into the
/// `fire_material_vat` template. Sets `vat_fire_ready` so gameplay can
/// select `FireMode::Vat` (dragon breath "スタイライズドVAT炎").
fn load_vat_fire_textures(
    asset_server: Res<AssetServer>,
    images: Res<Assets<Image>>,
    mut vfx: ResMut<VfxAssets>,
) {
    if vfx.vat_fire_ready {
        return;
    }
    if vfx.vat_pos_handle.is_none() {
        vfx.vat_pos_handle = Some(asset_server.load(VAT_POS_PATH));
        vfx.vat_nrm_handle = Some(asset_server.load(VAT_NRM_PATH));
        return;
    }
    let (Some(pos), Some(nrm)) = (vfx.vat_pos_handle.as_ref(), vfx.vat_nrm_handle.as_ref()) else {
        return;
    };
    if images.get(pos).is_none() || images.get(nrm).is_none() {
        return;
    }

    let vertex_count = vat_meta_f32(VAT_META_JSON, "vertex_count").unwrap_or(441.0);
    let frame_count = vat_meta_f32(VAT_META_JSON, "frame_count").unwrap_or(48.0);
    // Texture stores normalized offsets; the shader multiplies by
    // vat_params.z, so pass the baked max_offset for exact reconstruction.
    let max_offset = vat_meta_f32(VAT_META_JSON, "max_offset").unwrap_or(0.09);

    if let Some(mut mat) = vfx.fire_material_vat.clone() {
        mat.vat_pos = pos.clone();
        mat.vat_nrm = nrm.clone();
        mat.vat = Vec4::new(vertex_count, frame_count, max_offset, 1.0);
        vfx.fire_material_vat = Some(mat);
    }
    vfx.vat_fire_ready = true;
    info!(
        "[Vfx] VAT fire ready: {} verts x {} frames, max_offset={:.4}",
        vertex_count, frame_count, max_offset
    );
}

#[cfg(test)]
mod tests {
    //! Structural checks for the hero WGSL shaders. Full WGSL
    //! validation happens inside Bevy's shader processor at material
    //! pipeline creation (runtime); these tests guard the uniform
    //! contract that `materials.rs` must match.

    use std::path::PathBuf;

    fn shader_source(name: &str) -> String {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("assets/shaders")
            .join(name);
        std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()))
    }

    #[test]
    fn slash_shader_contract() {
        let src = shader_source("stylized_slash.wgsl");
        for needle in [
            "fn vertex(",
            "fn fragment(",
            "slash_params",
            "hdr_core_color",
            "hdr_edge_color",
            "dissolve_edge_color",
            "slash_shape",
        ] {
            assert!(src.contains(needle), "stylized_slash.wgsl missing {needle}");
        }
    }

    #[test]
    fn shockwave_shader_contract() {
        let src = shader_source("stylized_shockwave.wgsl");
        for needle in [
            "fn vertex(",
            "fn fragment(",
            "shock_params",
            "hdr_core_color",
            "hdr_edge_color",
            "dissolve_edge_color",
            "shock_shape",
        ] {
            assert!(
                src.contains(needle),
                "stylized_shockwave.wgsl missing {needle}"
            );
        }
    }

    #[test]
    fn impact_flare_shader_contract() {
        let src = shader_source("stylized_impact_flare.wgsl");
        for needle in [
            "fn vertex(",
            "fn fragment(",
            "flare_params",
            "hdr_core_color",
            "hdr_edge_color",
            "dissolve_edge_color",
            "flare_shape",
        ] {
            assert!(
                src.contains(needle),
                "stylized_impact_flare.wgsl missing {needle}"
            );
        }
    }

    #[test]
    fn fire_vat_shader_contract() {
        let src = shader_source("stylized_fire_vat.wgsl");
        for needle in [
            "fn vertex(",
            "fn fragment(",
            "fire_params",
            "fire_shape",
            "vat_params",
            "ramp_pos",
            "stop0_color",
            "vat_pos_tex",
            "vat_nrm_tex",
        ] {
            assert!(
                src.contains(needle),
                "stylized_fire_vat.wgsl missing {needle}"
            );
        }
    }
}
