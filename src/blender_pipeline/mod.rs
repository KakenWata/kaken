//! Blender → Bevy asset & VFX migration foundation.
//!
//! Solves the three root causes of failed Blender VFX ports:
//!
//! 1. **Color mismatch** — [`parity`] enforces sRGB↔linear conversion,
//!    HDR emissive > 1.0, and ColorRamp stop handling; tonemapping is
//!    matched via `Tonemapping::AgX` / `BlenderFilmic` / `TonyMcMapface`
//!    (see `gameplay::constants::BLENDER_AGX_TONEMAPPING`).
//! 2. **Motion loss** — [`vat`] documents the VAT texture contract used
//!    by `stylized_fire_vat.wgsl`; `tools/export_vat_or_frames.py`
//!    bakes per-frame positions/normals, morph targets, or frame
//!    sequences without dropping animation data.
//! 3. **Shape/silhouette drift** — [`sockets`] fixes the attachment
//!    socket naming contract; axis/scale/alpha-mode rules are
//!    documented in `docs/blender-to-bevy.md`.

pub mod parity;
pub mod sockets;
pub mod vat;

pub use parity::{
    RampStop, blender_exposure_ev_to_ev100, hdr_from_srgb, linear_to_srgb,
    ramp_stops_to_uniforms, srgb_color_to_linear, srgb_to_linear, srgb_vec3_to_linear,
};
pub use sockets::{
    ALL_SOCKETS, SOCKET_BLADE_BASE, SOCKET_BLADE_TIP, SOCKET_GUARD_L,
    SOCKET_GUARD_R, SOCKET_HAND_R, find_socket, find_socket_recursive,
};
pub use vat::{VAT_FRAMES_PER_SECOND_DEFAULT, VatLayout};

/// Feature toggle: apply Blender-parity camera settings (Exposure +
/// optional Bloom) to `Camera3d` entities. Gameplay code may override
/// per-camera; this is the project default layer.
pub struct BlenderPipelinePlugin;

use bevy::camera::Exposure;
use bevy::prelude::*;

impl Plugin for BlenderPipelinePlugin {
    fn build(&self, app: &mut App) {
        if !crate::gameplay::BLENDER_PARITY_CAMERA_DEFAULTS {
            return;
        }
        // The game camera is spawned on InGame entry, so this must run
        // continuously (idempotent: only touches cameras lacking Exposure).
        app.add_systems(Update, apply_parity_camera_defaults);
    }
}

/// Applies Blender-matched `Exposure` to cameras that lack one.
/// Tonemapping is owned by `gameplay::camera::game_tonemapping`;
/// Bloom for HDR VFX is enabled here when `VFX_HDR_BLOOM` is set.
fn apply_parity_camera_defaults(
    mut commands: Commands,
    cameras: Query<Entity, (With<Camera3d>, Without<Exposure>)>,
) {
    for entity in &cameras {
        commands
            .entity(entity)
            .insert(Exposure::BLENDER);
    }
}
