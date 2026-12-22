//! Combat "juice" layer: hit-stop bridging, camera shake and FOV punch.
//!
//! `HitJuiceEvent` is the single entry point gameplay code should use for
//! impact feedback. Consuming it:
//! 1. triggers the shared gameplay `HitStop` resource (1-2 frame freeze),
//! 2. feeds `JuiceShake` (exponential-decay rotational shake),
//! 3. feeds `JuiceFovPunch` (fast FOV kick that recovers exponentially).
//!
//! The camera systems run in `PostUpdate` before transform propagation so
//! the offsets apply on top of the orbit camera's per-frame writes without
//! accumulation. All effects respect the gameplay pause flag.

use bevy::prelude::*;

use crate::gameplay::camera::{ScreenShake, trigger_screen_shake};
use crate::gameplay::fx::hit_stop::{
    HitStop, HIT_STOP_ON_HIT_SECS, HIT_STOP_ON_PARRY_SECS,
    trigger_hit_stop,
};

// ---------------------------------------------------------------------------
// Events / resources
// ---------------------------------------------------------------------------

/// Kind of juice feedback; selects hit-stop duration and shake profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JuiceKind {
    /// Normal hit: short freeze + small shake.
    Hit,
    /// Parry / perfect dodge: longer freeze + stronger shake + FOV punch.
    Parry,
    /// Heavy hit (boss slam, explosion): longest freeze + big shake.
    HeavyHit,
}

impl JuiceKind {
    fn hit_stop_secs(self) -> f32 {
        match self {
            JuiceKind::Hit => HIT_STOP_ON_HIT_SECS,
            JuiceKind::Parry => HIT_STOP_ON_PARRY_SECS,
            JuiceKind::HeavyHit => HIT_STOP_ON_PARRY_SECS * 1.6,
        }
    }

    fn shake_strength(self) -> f32 {
        match self {
            JuiceKind::Hit => 0.05,
            JuiceKind::Parry => 0.16,
            JuiceKind::HeavyHit => 0.28,
        }
    }

    fn fov_punch(self) -> f32 {
        match self {
            JuiceKind::Hit => 0.0,
            JuiceKind::Parry => 0.035,
            JuiceKind::HeavyHit => 0.06,
        }
    }
}

/// Impact feedback event. `strength` scales shake/FOV (0.5..2.0 typical).
#[derive(Message, Clone, Copy, Debug)]
pub struct HitJuiceEvent {
    pub position: Vec3,
    pub kind: JuiceKind,
    pub strength: f32,
}

/// Exponential-decay camera shake state (rotational, applied post-orbit).
#[derive(Resource, Default)]
pub struct JuiceShake {
    pub remaining: f32,
    pub strength: f32,
    pub time: f32,
}

/// FOV punch state (radians of extra FOV, decays fast).
#[derive(Resource, Default)]
pub struct JuiceFovPunch {
    pub amount: f32,
    /// Captured base FOV on first application (radians).
    pub base_fov: Option<f32>,
}

// ---------------------------------------------------------------------------
// Systems
// ---------------------------------------------------------------------------

/// Consumes `HitJuiceEvent`s and applies hit-stop + shake + FOV punch.
/// Runs in `Update`; the 1-2 frame input buffer is inherent — messages
/// are drained once per frame and hit-stop takes the max duration.
pub fn consume_hit_juice(
    mut events: MessageReader<HitJuiceEvent>,
    mut hit_stop: ResMut<HitStop>,
    mut shake: ResMut<ScreenShake>,
    mut juice_shake: ResMut<JuiceShake>,
    mut fov: ResMut<JuiceFovPunch>,
) {
    for event in events.read() {
        let s = event.strength.clamp(0.25, 2.5);
        trigger_hit_stop(&mut hit_stop, event.kind.hit_stop_secs() * s.min(1.5));
        trigger_screen_shake(&mut shake, event.kind.shake_strength() * s);
        juice_shake.remaining = juice_shake.remaining.max(0.22);
        juice_shake.strength = juice_shake.strength.max(event.kind.shake_strength() * s);
        juice_shake.time = 0.0;
        fov.amount = fov.amount.max(event.kind.fov_punch() * s);
    }
}

/// Applies decaying rotational shake + FOV punch to `Camera3d`.
/// Runs in `PostUpdate` before `TransformSystems::Propagate` so it lands
/// on top of the orbit camera's absolute transform writes each frame.
pub fn apply_juice_camera(
    time: Res<Time>,
    pause: Option<Res<crate::gameplay::PauseMenuState>>,
    mut juice_shake: ResMut<JuiceShake>,
    mut fov: ResMut<JuiceFovPunch>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<Camera3d>>,
) {
    if pause.is_some_and(|p| p.open) {
        return;
    }
    let dt = time.delta_secs();

    juice_shake.remaining = (juice_shake.remaining - dt).max(0.0);
    // Fast attack is set by events; decay is exponential (~0.25s tail).
    fov.amount *= (-dt * 9.0).exp();
    if fov.amount < 0.0005 {
        fov.amount = 0.0;
    }

    let shake_active = juice_shake.remaining > 0.0;
    let fov_active = fov.amount > 0.0005;
    if !shake_active && !fov_active {
        return;
    }

    juice_shake.time += dt;
    let fade = (juice_shake.remaining / 0.22).clamp(0.0, 1.0);
    // Exponential decay envelope on strength.
    let env = (-juice_shake.time * 9.0).exp();
    let amp = juice_shake.strength * fade * env;
    let osc = juice_shake.time * 90.0;

    for (mut transform, mut projection) in &mut cameras {
        if shake_active {
            // Small rotational jitter (roll + pitch), radians.
            let roll = osc.sin() * amp * 0.035;
            let pitch = (osc * 1.31).cos() * amp * 0.028;
            transform.rotation *= Quat::from_rotation_z(roll)
                * Quat::from_rotation_x(pitch);
        }
        if fov_active
            && let Projection::Perspective(persp) = &mut *projection
        {
            if fov.base_fov.is_none() {
                fov.base_fov = Some(persp.fov);
            }
            let base = fov.base_fov.unwrap_or(persp.fov);
            persp.fov = base + fov.amount;
        }
    }
}
