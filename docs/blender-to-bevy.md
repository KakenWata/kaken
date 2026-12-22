# Blender → Bevy Migration Guide (COLD COLOSSEUM)

Foundation for porting animated Blender effects (fire, stylized VFX)
and upcoming weapons (swords) into Bevy 0.19 with **exact visual
parity** in shape, silhouette, motion, and color.

Related code:

- `src/blender_pipeline/` — color parity helpers, VAT conventions, socket names
- `src/vfx/` — Hero Core meshes/materials/spawners + decorative particles + juice
- `assets/shaders/stylized_*.wgsl` — hero shaders
- `tools/export_vat_or_frames.py` — Blender bake script

---

## 1. Color management parity

### Tonemapping

| Blender view transform | Bevy `Tonemapping` | Note |
|---|---|---|
| AgX (default) | `Tonemapping::AgX` | requires `tonemapping_luts` (enabled via `3d` feature) |
| Filmic | `Tonemapping::BlenderFilmic` | exact Blender transform |
| Standard | `Tonemapping::None` | closest available |

Project default: `constants::BLENDER_AGX_TONEMAPPING = true` → AgX.
`gameplay/camera.rs::game_tonemapping()` applies it to `Camera3d`.

### Exposure

Blender scene "Exposure" (EV) ≈ Bevy `Exposure.ev100`.
`Exposure::BLENDER` (9.7) matches Blender's implicit default.
`blender_pipeline::apply_parity_camera_defaults` inserts it on cameras.

### sRGB ↔ Linear (the #1 source of hue shifts)

- Blender shader-node colors / sRGB picker = **sRGB-encoded**.
- Bevy `LinearRgba` uniforms and PBR lighting = **linear**.
- ALWAYS convert picker values: `parity::srgb_to_linear(c)` or
  `parity::hdr_from_srgb(color, strength)` for HDR emissive (>1.0).
- Emissive strength multiplies AFTER linear conversion.
- ColorRamp stops: use `parity::ramp_stops_to_uniforms(&[RampStop])`
  which sorts, clamps positions, and converts colors.

### Bloom

HDR values > 1.0 in hero shaders feed `bevy::post_process::bloom::Bloom`.
Keep hero emission in linear HDR; do not pre-tonemap in shaders.

### Diagnostic comparison mode

`gameplay/fx/flame.rs` already ships `FlameComparisonMaterial` +
`DragonFlameMethod` settings (Flipbook / PackedTexture /
VolumeRaymarch / Layers / BakedGlb) for side-by-side Blender-vs-Bevy
calibration. For new assets, render the same frame in Blender
(AgX, same EV) and in Bevy (AgX, `Exposure::BLENDER`) and compare;
adjust `hdr_*` uniform strengths, never the tonemapper.

---

## 2. Motion & animation parity

Do NOT drop animation data on export. Three supported paths:

| Asset type | Path | Bevy reconstruction |
|---|---|---|
| Organic VFX (fire, smoke, cloth) | VAT textures (`--mode vat`) | `stylized_fire_vat.wgsl` mode 1 |
| Hero meshes needing exact deformation | Morph targets (`--mode morph` → glTF) | Bevy morph weights (StandardMaterial path) |
| Simple keyframed props | glTF node animation (default export) | Bevy `AnimationPlayer` |
| Fallback | `--mode frames` OBJ sequence | CPU-side mesh update (last resort) |

### VAT quick start

```powershell
blender --background fire.blend --python tools/export_vat_or_frames.py -- `
  --object FlamePlane --out assets/3d/vfx/fire --mode vat --fps 24 --frames 1-48
```

Outputs `*_vat_pos.png`, `*_vat_nrm.png`, `*_vat.json` (vertex/frame
counts, amplitude). In Bevy, set `BlenderFireMaterial.vat` via
`VatLayout::to_uniform()` and `params.y = 1.0` (FireMode::Vat).

VAT UV contract: `uv.x = (vertex_index + 0.5) / vertex_count` — unique
per vertex. UV-seamed meshes tear; use morph targets for those.

### Baked demo asset (verified end-to-end)

`tools/make_fire_vat_demo.py` builds a 21x21 flame-card grid and bakes
`assets/3d/vfx/FlameCard_vat_{pos,nrm}.png` + `_vat.json` (441 verts x
48 frames @24fps). Regenerate with:

```powershell
& "C:\Program Files\Blender Foundation\Blender 5.0\blender.exe" `
  --background --python tools/make_fire_vat_demo.py
```

`vfx::load_vat_fire_textures` binds the PNGs into the
`fire_material_vat` template once loaded and sets
`VfxAssets::vat_fire_ready`; the dragon-breath "スタイライズドVAT炎"
flame method then selects `FireMode::Vat` automatically (procedural
FBM until then). `vat_params.z` must be the JSON `max_offset` for
exact reconstruction — the loader parses it from the bake metadata.

**Mesh contract**: the Bevy-side mesh must have the SAME vertex count
and order as the baked object. `vfx::meshes::vat_fire_card_mesh`
mirrors the demo grid (`iy * (nu + 1) + ix`, XY plane). For real
assets, export the rest-pose mesh (glTF/OBJ) and build the matching
`Mesh` or load it directly.

### Shader-node → WGSL translation rules

When Blender uses shader nodes, replicate the math — never substitute
a flat texture:

- **Mapping** (location/rotation/scale): affine transform of UV/pos,
  same `time`-driven scroll speed.
- **Noise / Voronoi**: port to value-noise FBM in WGSL
  (`stylized_*.wgsl` already include hash/fbm helpers).
- **Wave**: `sin` bands with matching distortion inputs.
- **ColorRamp**: stops + positions → `ramp_pos`/`stop0..3` uniforms,
  sRGB→linear converted via `parity::ramp_stops_to_uniforms`.

---

## 3. Shape & silhouette fidelity

- **Axes**: Blender +Z up → Bevy +Y up is handled by the glTF exporter
  (`export_yup=True` default). For hand-built meshes in
  `vfx::meshes`, everything is authored in the Bevy XY-plane/+Z-normal
  convention already.
- **Transforms**: apply all transforms in Blender before export
  (`Ctrl+A`). Bevy expects identity-basis meshes.
- **Normals**: consistent outward normals; our procedural meshes
  compute smooth parametric normals.
- **Vertex density**: displaced flames need dense grids —
  `fire_card_mesh(1.0, 16, 48)` is the reference density; increase for
  large flames.
- **Double-sided**: open ribbons/flames → material `cull_mode: None`
  (all `stylized_*` materials already specialize this way).
- **AlphaMode parity**: Blender clip → shader hard `step` alpha;
  Blender blend → `AlphaMode::Blend`; additive glow → emissive HDR
  (preferred) or `AlphaMode::Add` (`ImpactFlareMaterial`).

---

## 4. Sword / weapon pipeline

### Sockets (exact names, see `blender_pipeline::sockets`)

`hand_r`, `blade_base`, `blade_tip`, `guard_l`, `guard_r` — EMPTY objects
in Blender, preserved as glTF nodes → Bevy `Name` components.
Look them up with `find_socket` / `find_socket_recursive` (retry while
the glTF scene streams in).

`assets/3d/sword.glb` has no .blend source, so its sockets were injected
directly into the glTF JSON chunk by `tools/add_sword_sockets.py`
(idempotent; re-run after any re-export). Positions: `hand_r` at the
weapon.rs grip point, `blade_base`/`blade_tip` bracketing the -Z blade
(node `.032`, z -5.42..-0.98), `guard_l/r` at the crossguard edges.

### Material conventions

- `blade_emissive` slot → HDR emissive for Bloom pickup.
- `use_backface_culling = False` on open meshes.
- Keep sockets unparented to deform bones (or under `weapon_root`)
  so `blade_base`/`blade_tip` stay stable for `blade_ribbon_mesh`
  trail generation during swings.

### Mesh generators available (`vfx::meshes`)

`slash_ribbon_mesh`, `shockwave_dome_mesh`, `flare_disc_mesh`,
`burst_spikes_mesh`, `blade_ribbon_mesh`, `fire_card_mesh`.

---

## 5. Uniform reference (hero materials)

| Material | Shader | Key uniforms |
|---|---|---|
| `SlashMaterial` | stylized_slash.wgsl | `params=(progress,time,noise_scale,noise_speed)`, `hdr_core/edge/dissolve_color`, `shape=(edge_softness,streak_freq,dissolve_depth,intensity)` |
| `ShockwaveMaterial` | stylized_shockwave.wgsl | `params=(progress,time,intensity,ring_width)`, same 3 colors, `shape=(fracture_scale,fresnel_power,dissolve_amount,fill_glow)` |
| `ImpactFlareMaterial` | stylized_impact_flare.wgsl | `params=(elapsed,intensity,spike_count,spare)`, same 3 colors, `shape=(spike_power,cross_sharpness,cross_length,core_size)` |
| `BlenderFireMaterial` | stylized_fire_vat.wgsl | `params=(time,mode,intensity,playback_speed)`, `shape`, `extra`, `vat=(vcount,fcount,pos_amp,normal_weight)`, `ramp_pos`, `stop0..3`, `vat_pos`/`vat_nrm` textures |

All `hdr_*_color` uniforms are `LinearRgba` — linear space, HDR (>1.0
encouraged for Bloom).
