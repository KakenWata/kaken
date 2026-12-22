"""Builds a demo flame-card mesh and bakes VAT textures for Bevy.

Run headless:

    blender --background --python tools/make_fire_vat_demo.py

Outputs into assets/3d/vfx/:
    FlameCard_vat_pos.png / FlameCard_vat_nrm.png / FlameCard_vat.json

The baked mesh is a (NU+1)x(NV+1) grid in the Blender XY plane with
vertex order `iy * (NU + 1) + ix` — identical to
`vfx::meshes::vat_fire_card_mesh` so the Bevy mesh lines up 1:1 with
the VAT texel columns (uv.x = (vertex_index + 0.5) / vertex_count).
"""

import bpy
import math
import os
import sys

TOOLS_DIR = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TOOLS_DIR)
import export_vat_or_frames as ev  # noqa: E402

NU = 20
NV = 20
HALF = 0.5
FPS = 24
FRAMES = list(range(1, 49))
OUT_DIR = os.path.join(
    os.path.dirname(TOOLS_DIR), "assets", "3d", "vfx"
)


def grid_mesh():
    verts = []
    for iy in range(NV + 1):
        for ix in range(NU + 1):
            x = (ix / NU - 0.5) * 2.0 * HALF
            y = (iy / NV - 0.5) * 2.0 * HALF
            verts.append((x, y, 0.0))
    faces = []
    for iy in range(NV):
        for ix in range(NU):
            a = iy * (NU + 1) + ix
            b = a + 1
            c = a + NU + 2
            d = a + NU + 1
            faces.append((a, b, c, d))
    me = bpy.data.meshes.new("FlameCard")
    me.from_pydata(verts, [], faces)
    me.update()
    return me


def value_noise(x, y):
    """Cheap deterministic value noise in [0, 1]."""
    xi = math.floor(x)
    yi = math.floor(y)
    xf = x - xi
    yf = y - yi
    xf = xf * xf * (3.0 - 2.0 * xf)
    yf = yf * yf * (3.0 - 2.0 * yf)

    def h(ix, iy):
        s = math.sin(ix * 127.1 + iy * 311.7) * 43758.5453
        return s - math.floor(s)

    a = h(xi, yi)
    b = h(xi + 1, yi)
    c = h(xi, yi + 1)
    d = h(xi + 1, yi + 1)
    return a + (b - a) * xf + (c - a) * yf + (a - b - c + d) * xf * yf


def fbm(x, y, octaves=3):
    total = 0.0
    amp = 0.5
    fx, fy = x, y
    for _ in range(octaves):
        total += value_noise(fx, fy) * amp
        fx = fx * 2.03 + 11.3
        fy = fy * 2.03 + 7.1
        amp *= 0.5
    return total


def make_flame_co(frame, rest):
    """Flame-like vertex offsets: rising noise + top-heavy envelope."""
    t = (frame - 1) / float(FRAMES[-1] - FRAMES[0])
    ramp = min(1.0, (frame - 1) / 6.0)
    amp = 0.16 * ramp
    out = []
    for (x, y, _z) in rest:
        # Envelope: flames live above the card center, fade at edges.
        env = max(0.0, y + HALF) / (2.0 * HALF)
        env = env * env
        edge = max(0.0, 1.0 - abs(x) / HALF)
        w = env * (0.35 + 0.65 * edge)
        n1 = fbm(x * 3.0 + t * 0.9, y * 3.0 - t * 1.7, 3)
        n2 = fbm(x * 5.0 - t * 0.6, y * 5.0 + t * 1.1, 2)
        dz = (n1 - 0.5) * 2.0 * amp * w
        dx = (n2 - 0.5) * 2.0 * amp * 0.6 * w
        # Slight upward stretch for a licking silhouette.
        dy = math.sin(t * math.pi * 2.0 + y * 6.0) * amp * 0.35 * w
        out.append((x + dx, y + dy, dz))
    return out


def main():
    me = grid_mesh()
    ob = bpy.data.objects.new("FlameCard", me)
    bpy.context.collection.objects.link(ob)

    flat = [0.0] * (len(me.vertices) * 3)
    me.vertices.foreach_get("co", flat)
    rest = [tuple(flat[i : i + 3]) for i in range(0, len(flat), 3)]

    def displace(scene):
        co = make_flame_co(scene.frame_current, rest)
        flat_out = []
        for v in co:
            flat_out.extend(v)
        me.vertices.foreach_set("co", flat_out)
        me.update()

    bpy.app.handlers.frame_change_post.append(displace)

    scene = bpy.context.scene
    scene.frame_start = FRAMES[0]
    scene.frame_end = FRAMES[-1]
    scene.render.fps = FPS

    ev.bake_vat(ob, FRAMES, FPS, OUT_DIR, 1.0)
    print(f"[DEMO] VAT assets written to {OUT_DIR}")


main()
