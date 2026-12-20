import math
import tempfile
from array import array
from pathlib import Path

import bpy
from mathutils import Vector


PROJECT_ROOT = Path(bpy.data.filepath).resolve().parent
ASSET_DIR = PROJECT_ROOT / "assets" / "3d" / "dragon"

BLEND_MASK_PATH = ASSET_DIR / "flame_blend_mask.png"
FLIPBOOK_PATH = ASSET_DIR / "flame_flipbook.png"
PACKED_PATH = ASSET_DIR / "flame_packed.png"
VOLUME_PATH = ASSET_DIR / "flame_volume_atlas.png"

MASK_SIZE = 256
SIM_START = 80
FLIPBOOK_FRAMES = 64
FLIPBOOK_COLUMNS = 8
FRAME_SIZE = 128
VOLUME_SIZE = 32
VOLUME_COLUMNS = 8
VOLUME_SIGMA = 0.075


def save_rgba(path, width, height, pixels, color_space="Non-Color"):
    image = bpy.data.images.new(
        name=path.stem,
        width=width,
        height=height,
        alpha=True,
        float_buffer=False,
    )
    image.colorspace_settings.name = color_space
    image.pixels.foreach_set(pixels)
    image.filepath_raw = str(path)
    image.file_format = "PNG"
    image.save()
    bpy.data.images.remove(image)
    print(f"[flame-assets] wrote {path} ({width}x{height})")


def smoothstep(edge0, edge1, value):
    amount = min(1.0, max(0.0, (value - edge0) / (edge1 - edge0)))
    return amount * amount * (3.0 - 2.0 * amount)


def value_noise(u, v, scale):
    x = u * scale
    y = v * scale
    x0 = math.floor(x)
    y0 = math.floor(y)
    fx = smoothstep(0.0, 1.0, x - x0)
    fy = smoothstep(0.0, 1.0, y - y0)

    def lattice(ix, iy):
        value = math.sin(ix * 127.1 + iy * 311.7) * 43758.5453
        return value - math.floor(value)

    lower = lattice(x0, y0) * (1.0 - fx) + lattice(x0 + 1, y0) * fx
    upper = lattice(x0, y0 + 1) * (1.0 - fx) + lattice(x0 + 1, y0 + 1) * fx
    return lower * (1.0 - fy) + upper * fy


def bake_blend_flame_mask():
    pixels = array("f", [0.0]) * (MASK_SIZE * MASK_SIZE * 4)
    for y in range(MASK_SIZE):
        v = (y + 0.5) / MASK_SIZE
        width = 0.46 * (1.0 - v) ** 0.62 + 0.018
        center = 0.5 + 0.055 * math.sin(v * math.tau * 1.7)
        height_fade = smoothstep(0.0, 0.08, v) * (1.0 - smoothstep(0.92, 1.0, v))
        for x in range(MASK_SIZE):
            u = (x + 0.5) / MASK_SIZE
            turbulence = (value_noise(u, v, 7.0) - 0.5) * 0.36
            turbulence += (value_noise(u, v, 19.0) - 0.5) * 0.16
            contour = abs(u - center) / width + turbulence
            body = 1.0 - smoothstep(0.76, 1.02, contour)
            grain = 0.68 + 0.32 * value_noise(u, v, 13.0)
            value = max(0.0, min(1.0, body * height_fade * grain))
            offset = (y * MASK_SIZE + x) * 4
            pixels[offset] = value
            pixels[offset + 1] = value
            pixels[offset + 2] = value
            pixels[offset + 3] = 1.0

    image = bpy.data.images.new(
        name="Flame mask baked from 炎.blend",
        width=MASK_SIZE,
        height=MASK_SIZE,
        alpha=True,
        float_buffer=False,
    )
    image.colorspace_settings.name = "Non-Color"
    image.pixels.foreach_set(pixels)
    image.filepath_raw = str(BLEND_MASK_PATH)
    image.file_format = "PNG"
    image.save()

    material = bpy.data.materials.get("マテリアル")
    if material is None or material.node_tree is None:
        raise RuntimeError("炎.blend の「マテリアル」ノードツリーがありません")
    texture_nodes = [
        node for node in material.node_tree.nodes if node.type == "TEX_IMAGE"
    ]
    if not texture_nodes:
        raise RuntimeError("炎.blend の炎マテリアルに画像テクスチャがありません")
    texture_nodes[0].image = image
    print(f"[flame-assets] wrote {BLEND_MASK_PATH} ({MASK_SIZE}x{MASK_SIZE})")


def configure_render(scene):
    emitter = bpy.data.objects.get("Icosphere")
    if emitter is None:
        raise RuntimeError("炎.blend に Icosphere エミッターがありません")

    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x = FRAME_SIZE
    scene.render.resolution_y = FRAME_SIZE
    scene.render.resolution_percentage = 100
    scene.render.film_transparent = True
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.color_depth = "8"
    scene.view_settings.view_transform = "Standard"

    camera_data = bpy.data.cameras.new("FlameBakeCamera")
    camera = bpy.data.objects.new("FlameBakeCamera", camera_data)
    scene.collection.objects.link(camera)
    target = emitter.matrix_world.translation.copy()
    camera.location = target + Vector((0.0, -12.0, 0.0))
    camera.rotation_euler = (target - camera.location).to_track_quat("-Z", "Y").to_euler()
    camera_data.type = "ORTHO"
    camera_data.ortho_scale = 10.0
    scene.camera = camera
    return camera


def bake_flipbook(scene):
    atlas_width = FRAME_SIZE * FLIPBOOK_COLUMNS
    atlas_height = FRAME_SIZE * (FLIPBOOK_FRAMES // FLIPBOOK_COLUMNS)
    atlas = array("f", [0.0]) * (atlas_width * atlas_height * 4)
    packed_source = None
    with tempfile.TemporaryDirectory(prefix="kaken_flame_bake_") as temp_dir:
        for frame_index in range(FLIPBOOK_FRAMES):
            frame = SIM_START + frame_index
            scene.frame_set(frame)
            bpy.context.view_layer.update()

            frame_path = Path(temp_dir) / f"frame_{frame_index:03}.png"
            scene.render.filepath = str(frame_path)
            bpy.ops.render.render(write_still=True)
            render = bpy.data.images.load(str(frame_path), check_existing=False)
            frame_pixels = array("f", [0.0]) * (FRAME_SIZE * FRAME_SIZE * 4)
            render.pixels.foreach_get(frame_pixels)
            bpy.data.images.remove(render)
            if frame_index == FLIPBOOK_FRAMES // 2:
                packed_source = frame_pixels

            tile_x = frame_index % FLIPBOOK_COLUMNS
            tile_y = frame_index // FLIPBOOK_COLUMNS
            for row in range(FRAME_SIZE):
                source_start = row * FRAME_SIZE * 4
                target_start = (
                    ((tile_y * FRAME_SIZE + row) * atlas_width + tile_x * FRAME_SIZE) * 4
                )
                atlas[target_start : target_start + FRAME_SIZE * 4] = frame_pixels[
                    source_start : source_start + FRAME_SIZE * 4
                ]

            if frame_index % 8 == 0:
                print(f"[flame-assets] flipbook frame {frame_index + 1}/{FLIPBOOK_FRAMES}")

    save_rgba(FLIPBOOK_PATH, atlas_width, atlas_height, atlas, "sRGB")
    return packed_source


def bake_packed_texture(source):
    size = FRAME_SIZE
    density = [0.0] * (size * size)
    for index in range(size * size):
        alpha = source[index * 4 + 3]
        red = source[index * 4]
        green = source[index * 4 + 1]
        blue = source[index * 4 + 2]
        density[index] = max(alpha, (red + green + blue) / 3.0 * 0.25)

    temperature = [0.0] * (size * size)
    smoke = [0.0] * (size * size)
    for y in range(size):
        for x in range(size):
            index = y * size + x
            total = 0.0
            weight = 0.0
            for oy in range(-3, 4):
                for ox in range(-3, 4):
                    sx = min(size - 1, max(0, x + ox))
                    sy = min(size - 1, max(0, y + oy))
                    kernel = math.exp(-(ox * ox + oy * oy) / 8.0)
                    total += density[sy * size + sx] * kernel
                    weight += kernel
            blurred = total / weight
            smoke[index] = min(1.0, blurred * 0.7)
            height_heat = 1.0 - y / max(1, size - 1)
            temperature[index] = min(
                1.0, density[index] * (0.45 + 0.55 * height_heat)
            )

    pixels = array("f", [0.0]) * (size * size * 4)
    for index in range(size * size):
        base = index * 4
        pixels[base] = density[index]
        pixels[base + 1] = temperature[index]
        pixels[base + 2] = smoke[index]
        pixels[base + 3] = 1.0
    save_rgba(PACKED_PATH, size, size, pixels)


def particle_centers(scene, frame):
    scene.frame_set(frame)
    depsgraph = bpy.context.evaluated_depsgraph_get()
    centers = {}
    for instance in depsgraph.object_instances:
        if not instance.is_instance or instance.parent is None:
            continue
        parent = getattr(instance.parent, "original", instance.parent)
        if parent.name != "Icosphere":
            continue
        particle_id = int(instance.persistent_id[0])
        position = instance.matrix_world.translation.copy()
        if particle_id not in centers:
            centers[particle_id] = [position.copy(), 1]
        else:
            centers[particle_id][0] += position
            centers[particle_id][1] += 1
    if not centers:
        raise RuntimeError(f"フレーム {frame} の炎パーティクルが評価されませんでした")
    return [position / count for position, count in centers.values()]


def bake_volume_atlas(scene, frame):
    points = particle_centers(scene, frame)
    mins = [min(point[axis] for point in points) for axis in range(3)]
    maxs = [max(point[axis] for point in points) for axis in range(3)]
    center = [(mins[axis] + maxs[axis]) * 0.5 for axis in range(3)]
    half_extent = max((maxs[axis] - mins[axis]) * 0.5 for axis in range(3))
    half_extent = max(half_extent, 0.5)

    grid = [0.0] * (VOLUME_SIZE**3)
    sigma = VOLUME_SIGMA
    support = math.ceil(sigma * 3.0 * VOLUME_SIZE)
    for point in points:
        normalized = [
            0.5 + (point[axis] - center[axis]) / (2.0 * half_extent)
            for axis in range(3)
        ]
        voxel = [min(VOLUME_SIZE - 1, max(0, int(v * VOLUME_SIZE))) for v in normalized]
        for z in range(max(0, voxel[2] - support), min(VOLUME_SIZE, voxel[2] + support + 1)):
            for y in range(max(0, voxel[1] - support), min(VOLUME_SIZE, voxel[1] + support + 1)):
                for x in range(max(0, voxel[0] - support), min(VOLUME_SIZE, voxel[0] + support + 1)):
                    dx = (x + 0.5) / VOLUME_SIZE - normalized[0]
                    dy = (y + 0.5) / VOLUME_SIZE - normalized[1]
                    dz = (z + 0.5) / VOLUME_SIZE - normalized[2]
                    distance_sq = dx * dx + dy * dy + dz * dz
                    if distance_sq <= (sigma * 3.0) ** 2:
                        density = math.exp(-distance_sq / (2.0 * sigma * sigma))
                        grid[(z * VOLUME_SIZE + y) * VOLUME_SIZE + x] += density

    peak = max(grid)
    if peak <= 0.0:
        raise RuntimeError("ボリューム密度が空です")

    atlas_rows = math.ceil(VOLUME_SIZE / VOLUME_COLUMNS)
    atlas_width = VOLUME_COLUMNS * VOLUME_SIZE
    atlas_height = atlas_rows * VOLUME_SIZE
    pixels = array("f", [0.0]) * (atlas_width * atlas_height * 4)
    for z in range(VOLUME_SIZE):
        tile_x = z % VOLUME_COLUMNS
        tile_y = z // VOLUME_COLUMNS
        for y in range(VOLUME_SIZE):
            for x in range(VOLUME_SIZE):
                density = min(
                    1.0,
                    grid[(z * VOLUME_SIZE + y) * VOLUME_SIZE + x] / peak,
                )
                height_heat = 1.0 - y / max(1, VOLUME_SIZE - 1)
                temperature = density * (0.4 + 0.6 * height_heat)
                offset = (
                    ((tile_y * VOLUME_SIZE + y) * atlas_width + tile_x * VOLUME_SIZE + x)
                    * 4
                )
                pixels[offset] = density
                pixels[offset + 1] = temperature
                pixels[offset + 2] = density * 0.35
                pixels[offset + 3] = 1.0

    save_rgba(VOLUME_PATH, atlas_width, atlas_height, pixels)
    print(
        f"[flame-assets] volume source frame={frame} particles={len(points)} "
        f"bounds={tuple(round(v, 2) for v in mins)}..{tuple(round(v, 2) for v in maxs)}"
    )


def main():
    ASSET_DIR.mkdir(parents=True, exist_ok=True)
    scene = bpy.context.scene
    bake_blend_flame_mask()
    configure_render(scene)

    packed_source = bake_flipbook(scene)
    bake_packed_texture(packed_source)
    bake_volume_atlas(scene, SIM_START + FLIPBOOK_FRAMES // 2)


if __name__ == "__main__":
    main()
