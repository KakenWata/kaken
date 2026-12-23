//! Blender → Bevy color management parity helpers.
//!
//! Root cause of past color mismatches: Blender composites in linear
//! space with an AgX/Filmic view transform, while naive ports either
//! fed sRGB picker values straight into linear-space shaders or picked
//! the wrong tonemapper. This module documents and enforces the
//! conversions.
//!
//! # Tonemapping parity matrix
//!
//! | Blender view transform | Bevy `Tonemapping`        |
//! |------------------------|---------------------------|
//! | AgX (default 4.x/5.x)  | `Tonemapping::AgX`        |
//! | Filmic                 | `Tonemapping::BlenderFilmic` |
//! | Standard               | `Tonemapping::None` (closest) |
//! | (none / raw)           | `Tonemapping::None`       |
//!
//! `Tonemapping::TonyMcMapface` is the Bevy default and the closest
//! neutral real-time transform; use it when AgX LUTs are unavailable.
//!
//! # Exposure parity
//!
//! Blender's scene "Exposure" (EV) maps directly onto Bevy's
//! `Exposure { ev100 }`. `Exposure::BLENDER` (ev100 = 9.7) was calibrated
//! by the Bevy team to match Blender's implicit default exposure.
//!
//! # sRGB ↔ Linear
//!
//! Blender shader-node colors and the sRGB color picker are sRGB-encoded.
//! Bevy `LinearRgba` uniforms and PBR lighting are linear. ALWAYS convert
//! picker values with [`srgb_to_linear`] before writing material
//! uniforms. ColorRamp stops exported from Blender are likewise sRGB.

use bevy::prelude::*;

/// sRGB transfer function → linear (Blender "sRGB" → "Linear" conversion).
#[inline]
pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear → sRGB transfer function (for diagnostics/exports).
#[inline]
pub fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Convert an sRGB-encoded RGB triple to linear space.
#[inline]
pub fn srgb_vec3_to_linear(v: Vec3) -> Vec3 {
    Vec3::new(
        srgb_to_linear(v.x),
        srgb_to_linear(v.y),
        srgb_to_linear(v.z),
    )
}

/// Convert an sRGB-encoded RGBA (0..1 picker values) to a linear-space
/// `LinearRgba`. HDR emission strength is applied AFTER conversion by
/// multiplying the linear result — never before.
#[inline]
pub fn srgb_color_to_linear(color: Color) -> LinearRgba {
    let srgb = color.to_srgba();
    LinearRgba::new(
        srgb_to_linear(srgb.red),
        srgb_to_linear(srgb.green),
        srgb_to_linear(srgb.blue),
        srgb.alpha,
    )
}

/// Build an HDR linear color from an sRGB picker color and an emission
/// multiplier (>1.0 allowed). This is the canonical way to author
/// `hdr_*_color` uniforms: `srgb_to_linear(picker) * strength`.
#[inline]
pub fn hdr_from_srgb(color: Color, strength: f32) -> LinearRgba {
    let l = srgb_color_to_linear(color);
    LinearRgba::new(
        l.red * strength,
        l.green * strength,
        l.blue * strength,
        l.alpha,
    )
}

/// A single Blender ColorRamp stop (position 0..1, sRGB picker color).
#[derive(Clone, Copy, Debug)]
pub struct RampStop {
    pub pos: f32,
    /// sRGB-encoded RGB in 0..1 (as shown in Blender's picker).
    pub srgb: [f32; 3],
}

/// Convert up to 4 ramp stops into the uniform layout used by
/// `BlenderFireMaterial` (`ramp_pos` + `stop0..3`).
///
/// - Positions are clamped to ascending order within 0..1.
/// - Colors are converted sRGB → linear; HDR strength is baked by the
///   caller multiplying the resulting `LinearRgba` if needed.
/// - Missing stops replicate the nearest defined stop.
pub fn ramp_stops_to_uniforms(stops: &[RampStop]) -> (Vec4, [LinearRgba; 4]) {
    let mut sorted: Vec<RampStop> = stops.to_vec();
    sorted.sort_by(|a, b| {
        a.pos
            .partial_cmp(&b.pos)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let pick = |i: usize| -> RampStop {
        if sorted.is_empty() {
            return RampStop {
                pos: i as f32 / 3.0,
                srgb: [1.0, 1.0, 1.0],
            };
        }
        sorted[i.min(sorted.len() - 1)]
    };

    let s = [pick(0), pick(1), pick(2), pick(3)];
    let mut positions = [0.0f32; 4];
    let mut colors = [LinearRgba::WHITE; 4];
    for (i, stop) in s.iter().enumerate() {
        positions[i] = stop.pos.clamp(0.0, 1.0);
        colors[i] = LinearRgba::new(
            srgb_to_linear(stop.srgb[0]),
            srgb_to_linear(stop.srgb[1]),
            srgb_to_linear(stop.srgb[2]),
            1.0,
        );
    }
    // Enforce non-decreasing order for the shader's piecewise mix.
    // Duplicate positions are allowed (zero-width ramp segment); an
    // epsilon bump would break monotonicity again once clamped to 1.0.
    for i in 1..4 {
        positions[i] = positions[i].max(positions[i - 1]);
    }
    for p in &mut positions {
        *p = p.clamp(0.0, 1.0);
    }
    (Vec4::from_array(positions), colors)
}

/// Blender scene "Exposure" EV → Bevy `Exposure.ev100`.
/// Blender's exposure slider is already an EV100-scale value; pass it
/// through (documented for completeness / future UI binding).
#[inline]
pub fn blender_exposure_ev_to_ev100(blender_ev: f32) -> f32 {
    blender_ev
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_roundtrip_mid_gray() {
        // sRGB 0.5 -> linear ~0.214
        let lin = srgb_to_linear(0.5);
        assert!((lin - 0.214_041_14).abs() < 0.001);
        let back = linear_to_srgb(lin);
        assert!((back - 0.5).abs() < 0.001);
    }

    #[test]
    fn srgb_to_linear_endpoints() {
        assert_eq!(srgb_to_linear(0.0), 0.0);
        assert!((srgb_to_linear(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn ramp_stops_are_sorted_and_converted() {
        let stops = [
            RampStop {
                pos: 1.0,
                srgb: [1.0, 0.0, 0.0],
            },
            RampStop {
                pos: 0.0,
                srgb: [0.0, 0.0, 1.0],
            },
        ];
        let (pos, colors) = ramp_stops_to_uniforms(&stops);
        assert!(pos.x <= pos.y && pos.y <= pos.z && pos.z <= pos.w);
        // stop0 should be blue-ish (linear of pure blue = 1.0 blue channel)
        assert!(colors[0].blue > colors[0].red);
    }
}
