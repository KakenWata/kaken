//! Bridge between gameplay events and the Hero Core VFX layer.
//!
//! Gameplay systems emit [`StylizedVfxEvent`] messages; the consumer
//! system in [`crate::vfx`] turns them into mesh+shader entities via
//! the `spawn_*` preset helpers. This keeps gameplay signatures free of
//! the five `ResMut<Assets<…>>` parameters the material writer needs.

use bevy::prelude::*;

/// A request to spawn a Hero Core VFX preset at a world position.
#[derive(Message, Clone, Debug)]
pub enum StylizedVfxEvent {
    /// Curcent slash ribbon + shockwave + flare (`spawn_heavy_ice_slash`).
    /// `rotation` orients the ribbon plane; `scale` multiplies radii.
    Slash {
        position: Vec3,
        rotation: Quat,
        scale: f32,
    },
    /// Crisp star-flare impact (`spawn_hit_impact`).
    Impact {
        position: Vec3,
        scale: f32,
        points: f32,
    },
    /// Expanding ice-nova dome + spikes + crystals/mist
    /// (`spawn_ice_explosion`).
    Explosion { position: Vec3, radius: f32 },
    /// Flat expanding shockwave ring — the "time stops" parry/guard
    /// read (`spawn_parry_ring`). Lighter than `Explosion`.
    Ring { position: Vec3, radius: f32 },
    /// Orange energy pulse dome centered on the player — the parry
    /// success "body burst" (`spawn_parry_burst`). Restrained radial
    /// shockwave that complements the contact-point Ring/Explosion.
    ParryBurst { position: Vec3, radius: f32 },
    /// Crossed fire cards with `BlenderFireMaterial`
    /// (`spawn_blender_fire`). `mode` selects procedural vs VAT path.
    /// `duration` is the effect lifetime; `attach_to` parents the fire
    /// root to an existing entity (e.g. a moving `DragonFireBlast`)
    /// using `position`/`rotation` as the LOCAL transform.
    Fire {
        position: Vec3,
        rotation: Quat,
        scale: f32,
        mode: crate::vfx::materials::FireMode,
        duration: f32,
        attach_to: Option<Entity>,
    },
}
