//! Vertex Animation Texture (VAT) conventions shared between
//! `tools/export_vat_or_frames.py` (bake side) and
//! `assets/shaders/stylized_fire_vat.wgsl` (reconstruct side).
//!
//! # Texture layout
//!
//! Two PNG textures are produced per bake:
//!
//! - `*_vat_pos.png` — RGBA8, width = `vertex_count`, height =
//!   `frame_count`. Texel (x = vertex_index, y = frame) stores the
//!   per-vertex position **offset** from the rest pose, normalized to
//!   [-1, 1] per channel (decoded in-shader as `tex * 2 - 1`, then
//!   scaled by `vat_params.z` = `pos_amplitude`).
//! - `*_vat_nrm.png` — RGBA8, same layout, stores normals as
//!   `n * 0.5 + 0.5` (decoded as `tex * 2 - 1`).
//!
//! # UV contract (mode 1 in the shader)
//!
//! The mesh's `uv.x` attribute MUST encode the vertex index:
//! `u = (vertex_index + 0.5) / vertex_count`, unique per vertex.
//! `uv.y` is unused by VAT sampling. Meshes without unique-per-vertex
//! UVs (UV seams) will show minor tearing — for hero assets prefer
//! glTF morph targets (see `docs/blender-to-bevy.md`).
//!
//! # Frame interpolation
//!
//! `fire_params.x` (seconds) * `vat_params.w` (playback_speed) gives a
//! floating frame index; the shader fetches floor/ceil frames and
//! lerps, so motion is smooth between baked frames. Bake at ≥ 24 fps
//! (`VAT_FRAMES_PER_SECOND_DEFAULT`) for fire; 12 fps is acceptable
//! for slow smoke.
//!
//! # Precision note
//!
//! RGBA8 quantization is sufficient for VFX displacement amplitudes
//! (~±0.3 m → ~0.002 m steps). For sub-millimeter hero deformation,
//! use morph targets or re-bake with a float EXR pipeline.

use bevy::math::Vec4;

/// Default bake frame rate for organic VFX (fire, smoke, cloth).
pub const VAT_FRAMES_PER_SECOND_DEFAULT: u32 = 24;

/// VAT texture/grid parameters uploaded to `BlenderFireMaterial.vat`.
#[derive(Clone, Copy, Debug)]
pub struct VatLayout {
    /// Number of vertices in the baked mesh (= texture width).
    pub vertex_count: u32,
    /// Number of baked frames (= texture height).
    pub frame_count: u32,
    /// World-space amplitude the normalized [-1,1] offsets map to.
    pub pos_amplitude: f32,
    /// Blend weight for VAT normal reconstruction (0..1).
    pub normal_weight: f32,
}

impl VatLayout {
    /// Converts to the `Vec4` uniform expected by the shader:
    /// `(vertex_count, frame_count, pos_amplitude, normal_weight)`.
    pub fn to_uniform(self) -> Vec4 {
        Vec4::new(
            self.vertex_count as f32,
            self.frame_count as f32,
            self.pos_amplitude,
            self.normal_weight,
        )
    }
}
