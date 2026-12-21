//! Parry screen pulse: a brief desaturation + vignette punch that sells
//! the "deflected" moment without hiding subsequent dragon telegraphs.
//!
//! `damage_detection` spawns a `ParryPulseRequest` marker entity on
//! parry success; this system consumes the marker and drives the pulse
//! on the TPS camera for ~0.45 s, restoring the exact base values
//! afterwards so it composes cleanly with user-facing post-process
//! settings (vignette on/off, color strength).

use bevy::post_process::effect_stack::Vignette;
use bevy::prelude::*;
use bevy::render::view::ColorGrading;

use crate::gameplay::camera::TpsCamera;
use crate::gameplay::character::damage::ParryPulseRequest;
use crate::gameplay::PauseMenuState;

/// Total pulse duration [seconds]. Kept short so telegraph colors stay
/// legible almost immediately after the parry flash.
pub const PARRY_PULSE_DURATION_SECS: f32 = 0.45;
/// Extra vignette intensity at the pulse peak.
pub const PARRY_PULSE_VIGNETTE_PEAK: f32 = 0.35;
/// Fraction of saturation removed at the pulse peak (0.3 = 30% desat).
pub const PARRY_PULSE_DESAT_PEAK: f32 = 0.30;
/// Fraction of the duration spent ramping in (fast attack).
const PARRY_PULSE_ATTACK_FRACTION: f32 = 0.08;

/// Drives the parry screen pulse on the TPS camera.
#[derive(Resource, Default)]
pub struct ParryScreenPulse {
    /// Seconds since the pulse was triggered.
    pub elapsed: f32,
    /// Whether a pulse is currently running.
    pub active: bool,
    /// True once the camera base values have been captured for this pulse.
    captured: bool,
    base_saturation: Option<f32>,
    base_vignette_intensity: Option<f32>,
}

/// Envelope value in [0,1]: fast attack, smooth decay.
fn pulse_envelope(elapsed: f32) -> f32 {
    let attack_end = PARRY_PULSE_DURATION_SECS * PARRY_PULSE_ATTACK_FRACTION;
    if elapsed < attack_end {
        elapsed / attack_end
    } else {
        (1.0 - (elapsed - attack_end) / (PARRY_PULSE_DURATION_SECS - attack_end)).max(0.0)
    }
}

/// Consumes `ParryPulseRequest` markers and applies the pulse envelope
/// to the camera's vignette and grading saturation each frame,
/// restoring base values when it ends.
/// Pauses while the pause menu is open (world time semantics).
pub fn update_parry_screen_pulse(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut pulse: ResMut<ParryScreenPulse>,
    requests: Query<Entity, With<ParryPulseRequest>>,
    mut cameras: Query<
        (Option<&mut Vignette>, Option<&mut ColorGrading>),
        With<TpsCamera>,
    >,
) {
    // Consume request markers; retriggering mid-pulse is ignored so
    // chained hits cannot stack the effect.
    for entity in &requests {
        commands.entity(entity).despawn();
        if !pulse.active {
            pulse.active = true;
            pulse.elapsed = 0.0;
            pulse.captured = false;
        }
    }

    if pause_menu.open || !pulse.active {
        return;
    }

    let dt = time.delta_secs();
    if !pulse.captured {
        // Capture the current (settings-driven) values once so the pulse
        // always returns to exactly what the user configured.
        for (vignette, grading) in cameras.iter_mut() {
            pulse.base_vignette_intensity = vignette.map(|v| v.into_inner().intensity);
            pulse.base_saturation = grading.map(|g| g.into_inner().global.post_saturation);
        }
        pulse.captured = true;
    }

    pulse.elapsed += dt;
    let env = pulse_envelope(pulse.elapsed);

    for (vignette, grading) in cameras.iter_mut() {
        if let Some(mut vignette) = vignette {
            vignette.intensity = pulse
                .base_vignette_intensity
                .unwrap_or(0.35)
                + PARRY_PULSE_VIGNETTE_PEAK * env;
        }
        if let Some(mut grading) = grading {
            grading.global.post_saturation = pulse
                .base_saturation
                .unwrap_or(1.0)
                * (1.0 - PARRY_PULSE_DESAT_PEAK * env);
        }
    }

    if pulse.elapsed >= PARRY_PULSE_DURATION_SECS {
        // Restore exact base values and deactivate.
        for (vignette, grading) in cameras.iter_mut() {
            if let Some(mut vignette) = vignette
                && let Some(base) = pulse.base_vignette_intensity
            {
                vignette.intensity = base;
            }
            if let Some(mut grading) = grading
                && let Some(base) = pulse.base_saturation
            {
                grading.global.post_saturation = base;
            }
        }
        *pulse = ParryScreenPulse::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulse_envelope_attacks_fast_and_decays() {
        assert_eq!(pulse_envelope(0.0), 0.0);
        let attack_end = PARRY_PULSE_DURATION_SECS * PARRY_PULSE_ATTACK_FRACTION;
        assert!((pulse_envelope(attack_end) - 1.0).abs() < 1e-4);
        assert!(pulse_envelope(PARRY_PULSE_DURATION_SECS * 0.5) < 1.0);
        assert_eq!(pulse_envelope(PARRY_PULSE_DURATION_SECS), 0.0);
        assert_eq!(pulse_envelope(PARRY_PULSE_DURATION_SECS + 1.0), 0.0);
    }
}
