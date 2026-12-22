//! Sword / weapon attachment socket conventions for Blender → glTF → Bevy.
//!
//! # Naming contract (must match in Blender, glTF, and Bevy)
//!
//! Author EMPTY objects in Blender with these exact names and export
//! glTF 2.0 with `export_extras`/`export_hierarchy` intact. Bevy's glTF
//! loader preserves node names, so gameplay code can find sockets by
//! `Name` component:
//!
//! | Socket        | Purpose                                          |
//! |---------------|--------------------------------------------------|
//! | `hand_r`      | Right-hand grip attach point on the sword hilt.  |
//! | `blade_base`  | Blade root — ribbon trail / slash VFX origin.    |
//! | `blade_tip`   | Blade tip — ribbon trail end / reach queries.    |
//! | `guard_l`/`guard_r` | Optional guard edges for parry VFX.        |
//!
//! # Export checklist (Blender 5.0)
//!
//! - Apply all transforms (`Ctrl+A`) before export; Bevy expects
//!   identity-basis meshes with node transforms carrying placement.
//! - `+Z up` in Blender maps to `+Y up` in Bevy automatically via the
//!   glTF exporter (`export_yup=True`, the default).
//! - Materials: use Principled BSDF. For emissive blade masks author a
//!   separate material slot named e.g. `blade_emissive` — Bevy imports
//!   `emissive` strength > 1 as HDR emissive (feeds Bloom).
//! - Alpha: `AlphaMode::MASK` (clip) for cutout parts, `BLEND` for
//!   transparent parts, additive glow via emissive (not alpha blend).
//! - Double-sided: enable `use_backface_culling = False` on open
//!   ribbon/blade meshes so Bevy renders `cull_mode: None`.
//! - Bones/rigs: standard glTF skinning is preserved; keep socket
//!   empties UNPARENTED to bones or parent them to a dedicated
//!   `weapon_root` bone so trail sockets stay stable during animation.

use bevy::prelude::*;

/// Right-hand grip socket name.
pub const SOCKET_HAND_R: &str = "hand_r";
/// Blade root socket (trail/slash VFX origin).
pub const SOCKET_BLADE_BASE: &str = "blade_base";
/// Blade tip socket (trail end / reach).
pub const SOCKET_BLADE_TIP: &str = "blade_tip";
/// Optional guard-edge sockets for parry VFX.
pub const SOCKET_GUARD_L: &str = "guard_l";
pub const SOCKET_GUARD_R: &str = "guard_r";

/// All recognized socket names (for validation tooling).
pub const ALL_SOCKETS: [&str; 5] = [
    SOCKET_HAND_R,
    SOCKET_BLADE_BASE,
    SOCKET_BLADE_TIP,
    SOCKET_GUARD_L,
    SOCKET_GUARD_R,
];

/// Finds a direct child entity whose `Name` matches `socket_name`.
/// Returns `None` while the glTF scene is still streaming in — callers
/// must retry on subsequent frames (async asset loading).
pub fn find_socket(
    _parent: Entity,
    socket_name: &str,
    children: &Children,
    names: &Query<&Name>,
) -> Option<Entity> {
    children.iter().find(|child| {
        names
            .get(*child)
            .is_ok_and(|n| n.as_str() == socket_name)
    })
}

/// Recursively searches descendants for a socket node (sockets may be
/// nested under `weapon_root`).
pub fn find_socket_recursive(
    root: Entity,
    socket_name: &str,
    children: &Query<&Children>,
    names: &Query<&Name>,
) -> Option<Entity> {
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        let Ok(child_list) = children.get(entity) else {
            continue;
        };
        for child in child_list.iter() {
            if names
                .get(child)
                .is_ok_and(|n| n.as_str() == socket_name)
            {
                return Some(child);
            }
            stack.push(child);
        }
    }
    None
}
