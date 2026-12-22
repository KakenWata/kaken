"""Blender -> Bevy VAT / morph-target / frame-sequence bake tool.

Run inside Blender (4.x/5.x):

    blender --background scene.blend --python tools/export_vat_or_frames.py -- \
        --object FlamePlane --out assets/3d/vfx/flame --mode vat --fps 24 --frames 1-48

Modes:
    vat     Bake per-frame vertex position offsets + normals into two PNG
            textures (`*_vat_pos.png`, `*_vat_nrm.png`) for
            `stylized_fire_vat.wgsl` mode 1. Also writes `*_vat.json`
            with the VatLayout parameters.
    morph   Bake each frame into a shape key (morph target) on the object,
            suitable for glTF export with morph weights animation.
    frames  Export one OBJ per frame (`frame_0001.obj` ...) for engines
            without VAT/morph support.

VAT texture layout (must match src/blender_pipeline/vat.rs):
    width  = vertex_count (one texel column per vertex, x = vertex index)
    height = frame_count   (y = frame index)
    pos texel = (offset_from_rest / max_abs_component) * 0.5 + 0.5  (RGBA)
    nrm texel = normal * 0.5 + 0.5                               (RGBA)

NOTE: the shader samples position by uv.x = (vertex_index + 0.5) /
vertex_count. The object's UVs must be unique per vertex; meshes with
UV seams will tear. For hero assets prefer --mode morph (glTF morph
targets handle seams correctly).
"""

import bpy
import json
import math
import os
import sys

import numpy as np


def parse_args(argv):
    args = {"mode": "vat", "fps": 24, "frames": None, "out": "vat_out",
            "object": None, "pos_amp": 0.3}
    it = iter(argv)
    for a in it:
        if a == "--mode":
            args["mode"] = next(it)
        elif a == "--fps":
            args["fps"] = int(next(it))
        elif a == "--frames":
            args["frames"] = next(it)
        elif a == "--out":
            args["out"] = next(it)
        elif a == "--object":
            args["object"] = next(it)
        elif a == "--pos-amp":
            args["pos_amp"] = float(next(it))
    return args


def frame_range(spec, scene):
    if spec:
        if "-" in spec:
            a, b = spec.split("-", 1)
            return range(int(a), int(b) + 1)
        return [int(spec)]
    return range(int(scene.frame_start), int(scene.frame_end) + 1)


def evaluated_mesh(obj, depsgraph):
    ev = obj.evaluated_get(depsgraph)
    return ev.to_mesh()


def mesh_arrays(me):
    me.calc_loop_triangles()
    verts = np.empty(len(me.vertices) * 3, dtype=np.float32)
    me.vertices.foreach_get("co", verts)
    verts = verts.reshape(-1, 3)
    norms = np.empty(len(me.vertices) * 3, dtype=np.float32)
    me.vertices.foreach_get("normal", norms)
    norms = norms.reshape(-1, 3)
    return verts, norms


def write_png(path, width, height, rgba):
    """rgba: (height, width, 4) float32 in 0..1."""
    img = bpy.data.images.new(os.path.basename(path), width, height, alpha=True)
    img.pixels = rgba.reshape(-1).tolist()
    img.filepath_raw = path
    img.file_format = "PNG"
    img.save()
    bpy.data.images.remove(img)


def bake_vat(obj, frames, fps, out_dir, pos_amp):
    scene = bpy.context.scene
    depsgraph = bpy.context.evaluated_depsgraph_get()

    # Rest pose = first frame.
    scene.frame_set(frames[0])
    rest, _ = mesh_arrays(evaluated_mesh(obj, depsgraph))
    vcount = rest.shape[0]
    fcount = len(frames)

    pos_tex = np.zeros((fcount, vcount, 4), dtype=np.float32)
    nrm_tex = np.zeros((fcount, vcount, 4), dtype=np.float32)

    max_off = 1e-6
    frame_data = []
    for fi, f in enumerate(frames):
        scene.frame_set(f)
        depsgraph.update()
        verts, norms = mesh_arrays(evaluated_mesh(obj, depsgraph))
        off = verts - rest
        frame_data.append((f, verts, norms))
        max_off = max(max_off, float(np.abs(off).max()))

    # Normalization: offsets scaled so max component maps to +-1.
    scale = pos_amp / max_off if pos_amp > 0 else 1.0 / max_off
    for fi, (f, verts, norms) in enumerate(frame_data):
        off = (verts - rest) * scale
        pos_tex[fi, :, :3] = np.clip(off * 0.5 + 0.5, 0.0, 1.0)
        pos_tex[fi, :, 3] = 1.0
        n = norms / np.maximum(np.linalg.norm(norms, axis=1, keepdims=True), 1e-8)
        nrm_tex[fi, :, :3] = np.clip(n * 0.5 + 0.5, 0.0, 1.0)
        nrm_tex[fi, :, 3] = 1.0

    os.makedirs(out_dir, exist_ok=True)
    base = os.path.join(out_dir, obj.name)
    write_png(base + "_vat_pos.png", vcount, fcount, pos_tex)
    write_png(base + "_vat_nrm.png", vcount, fcount, nrm_tex)

    meta = {
        "object": obj.name,
        "vertex_count": int(vcount),
        "frame_count": int(fcount),
        "fps": int(fps),
        "frames": list(frames),
        "pos_amplitude": float(pos_amp),
        "pos_normalize_scale": float(scale),
        "max_offset": float(max_off),
        "uv_contract": "uv.x = (vertex_index + 0.5) / vertex_count",
    }
    with open(base + "_vat.json", "w", encoding="utf-8") as fp:
        json.dump(meta, fp, indent=2)
    print(f"[VAT] wrote {base}_vat_pos.png / _vat_nrm.png "
          f"({vcount} verts x {fcount} frames)")


def bake_morph(obj, frames):
    """Bake each frame into a shape key (morph target).

    Basis = rest pose (first frame). Each subsequent frame becomes a
    shape key named frame_XXXX; key values are animated 1.0 at their
    frame so glTF exports weights animation.
    """
    if obj.type != "MESH":
        raise RuntimeError("--mode morph requires a mesh object")
    if obj.data.shape_keys is None:
        obj.shape_key_add(name="Basis", from_mix=False)

    scene = bpy.context.scene
    depsgraph = bpy.context.evaluated_depsgraph_get()
    vcount = len(obj.data.vertices)

    scene.frame_set(frames[0])
    rest, _ = mesh_arrays(evaluated_mesh(obj, depsgraph))

    for f in frames[1:]:
        scene.frame_set(f)
        depsgraph.update()
        verts, _ = mesh_arrays(evaluated_mesh(obj, depsgraph))
        key = obj.shape_key_add(name=f"frame_{f:04d}", from_mix=False)
        for i, co in enumerate(verts):
            key.data[i].co = co
        # Best-effort weight animation (legacy fcurve API; Blender 4.4+
        # slotted actions may reject this — shape keys are still baked
        # and can be weighted manually or via the glTF exporter).
        try:
            kb = obj.data.shape_keys
            if kb.animation_data is None:
                kb.animation_data_create()
            act = kb.animation_data.action
            if act is None:
                act = bpy.data.actions.new(f"{obj.name}_morph")
                kb.animation_data.action = act
            path = f'key_blocks["frame_{f:04d}"].value'
            fc = None
            for layer in getattr(act, "layers", []):
                for strip in getattr(layer, "strips", []):
                    for cb in getattr(strip, "channelbags", []):
                        for c in getattr(cb, "fcurves", []):
                            if c.data_path == path:
                                fc = c
            if fc is None:
                fc = act.fcurves.new(path, index=0)
            fc.keyframe_points.insert(f, 1.0)
        except Exception as exc:  # noqa: BLE001 - tooling must not hard-fail
            print(f"[MORPH] weight keyframe skipped for frame {f}: {exc}")
    print(f"[MORPH] baked {len(frames) - 1} shape keys on {obj.name}")


def export_frames(obj, frames, out_dir):
    """Write one OBJ per frame (positions + faces + normals omitted for
    size; add --with-normals later if needed)."""
    scene = bpy.context.scene
    depsgraph = bpy.context.evaluated_depsgraph_get()
    os.makedirs(out_dir, exist_ok=True)

    me0 = evaluated_mesh(obj, depsgraph)
    me0.calc_loop_triangles()
    faces = [tuple(p.vertices) for p in me0.loop_triangles]
    me0.calc_loop_triangles()

    for f in frames:
        scene.frame_set(f)
        depsgraph.update()
        me = evaluated_mesh(obj, depsgraph)
        me.calc_loop_triangles()
        verts, norms = mesh_arrays(me)
        path = os.path.join(out_dir, f"frame_{f:04d}.obj")
        with open(path, "w", encoding="utf-8") as fp:
            fp.write(f"# frame {f} object {obj.name}\n")
            for v in verts:
                fp.write(f"v {v[0]:.6f} {v[1]:.6f} {v[2]:.6f}\n")
            for p in faces:
                fp.write("f " + " ".join(str(i + 1) for i in p) + "\n")
    print(f"[FRAMES] wrote {len(frames)} OBJ files to {out_dir}")


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    args = parse_args(argv)

    obj = bpy.data.objects.get(args["object"]) if args["object"] else None
    if obj is None:
        # Fallback: active object, then first mesh.
        obj = bpy.context.active_object
        if obj is None or obj.type != "MESH":
            obj = next((o for o in bpy.data.objects if o.type == "MESH"), None)
    if obj is None:
        raise RuntimeError("No mesh object found; pass --object <name>")

    scene = bpy.context.scene
    frames = list(frame_range(args["frames"], scene))
    if not frames:
        raise RuntimeError("Empty frame range")

    mode = args["mode"]
    if mode == "vat":
        bake_vat(obj, frames, args["fps"], args["out"], args["pos_amp"])
    elif mode == "morph":
        bake_morph(obj, frames)
    elif mode == "frames":
        export_frames(obj, frames, args["out"])
    else:
        raise RuntimeError(f"Unknown mode: {mode}")


if __name__ == "__main__":
    main()
