import bpy
import math
from mathutils import Quaternion, Vector

model = r"C:\Rust\kaken\assets\3d\player\panime.glb"
idle = r"C:\Rust\kaken\logs\performance\player-grounding\idle-footplant-trial9.glb"
output = r"C:\Rust\kaken\logs\performance\player-grounding"

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=model)
player_armature = next(obj for obj in bpy.data.objects if obj.type == "ARMATURE")
player_meshes = [obj for obj in bpy.data.objects if obj.type == "MESH"]
mesh = next(obj for obj in player_meshes if obj.name == "SiroinoSotai_PC")
bind_rotation = Quaternion((0.979554, 0.16216345, -0.11740413, -0.019830104))
armature_up = bind_rotation @ Vector((0, 1, 0))
alignment = armature_up.rotation_difference(Vector((0, 1, 0)))
visual_rotation = Quaternion((0, 1, 0), math.pi) @ alignment
y_to_z = Quaternion((1, 0, 0), math.pi / 2)
visual_rotation_blender = y_to_z @ visual_rotation @ y_to_z.inverted()
player_armature.matrix_world = (
    visual_rotation_blender.to_matrix().to_4x4() @ player_armature.matrix_world
)
player_armature.data.pose_position = "REST"
depsgraph = bpy.context.evaluated_depsgraph_get()
depsgraph.update()
rest_mesh = mesh.evaluated_get(depsgraph)
rest_vertices = rest_mesh.to_mesh()
static_min = min((rest_mesh.matrix_world @ v.co).z for v in rest_vertices.vertices)
rest_mesh.to_mesh_clear()
player_armature.data.pose_position = "POSE"
bpy.context.view_layer.update()
group_ids = {
    group.name: group.index for group in mesh.vertex_groups
    if group.name in {"Foot_L", "Foot_R", "Toe_L", "Toe_R"}
}
side_groups = {
    "L": (group_ids["Foot_L"], group_ids["Toe_L"]),
    "R": (group_ids["Foot_R"], group_ids["Toe_R"]),
}

bpy.ops.import_scene.gltf(filepath=idle)
clip_armature = next(
    obj for obj in reversed(list(bpy.data.objects))
    if obj.type == "ARMATURE" and obj != player_armature
)
action = clip_armature.animation_data.action
print("PLAYER_BONE_HIERARCHY", [
    (bone.name, bone.parent.name if bone.parent else None)
    for bone in player_armature.data.bones
])
player_armature.animation_data_create()
player_armature.animation_data.action = action
player_armature.animation_data.action_slot = clip_armature.animation_data.action_slot

floor_mesh = bpy.data.meshes.new("Ground")
floor_mesh.from_pydata(
    [(-4, -4, static_min), (4, -4, static_min), (4, 4, static_min), (-4, 4, static_min)],
    [],
    [(0, 1, 2, 3)],
)
floor = bpy.data.objects.new("Ground", floor_mesh)
bpy.context.collection.objects.link(floor)
floor_mat = bpy.data.materials.new("GroundMat")
floor_mat.diffuse_color = (0.18, 0.22, 0.19, 1)
floor.data.materials.append(floor_mat)

world = bpy.data.worlds.new("World")
world.color = (0.22, 0.22, 0.22)
bpy.context.scene.world = world
light_data = bpy.data.lights.new("Key", "AREA")
light_data.energy = 900
light_data.shape = "DISK"
light_data.size = 4
light = bpy.data.objects.new("Key", light_data)
bpy.context.collection.objects.link(light)
light.location = (2, -3, 3)

camera_data = bpy.data.cameras.new("Camera")
camera = bpy.data.objects.new("Camera", camera_data)
bpy.context.collection.objects.link(camera)
camera.location = (2.5, -0.2, 0.52)
target = Vector((0, 0, 0.52))
camera.rotation_euler = (target - camera.location).to_track_quat("-Z", "Y").to_euler()
camera_data.type = "ORTHO"
camera_data.ortho_scale = 1.45
scene = bpy.context.scene
scene.camera = camera
scene.render.engine = "BLENDER_EEVEE"
scene.render.resolution_x = 900
scene.render.resolution_y = 900
scene.render.resolution_percentage = 100
scene.render.image_settings.file_format = "PNG"
scene.view_settings.view_transform = "Standard"
scene.render.film_transparent = False

foot_ranges = {side: [float("inf"), float("-inf")] for side in side_groups}
whole_body_range = [float("inf"), float("-inf")]
torso_angles = []
for frame in range(1, 336):
    scene.frame_set(frame)
    hips = player_armature.pose.bones["Hips"].matrix.translation
    neck = player_armature.pose.bones["Neck"].matrix.translation
    torso_axis_world = player_armature.matrix_world.to_3x3() @ (neck - hips)
    torso_angles.append(torso_axis_world.angle(Vector((0, 0, 1))) * 180.0 / math.pi)
    depsgraph = bpy.context.evaluated_depsgraph_get()
    depsgraph.update()
    evaluated = mesh.evaluated_get(depsgraph)
    posed_mesh = evaluated.to_mesh()
    lowest = float("inf")
    for vertex in posed_mesh.vertices:
        z = (evaluated.matrix_world @ vertex.co).z
        lowest = min(lowest, z)
        memberships = {g.group for g in vertex.groups if g.weight > 0.2}
        for side, groups in side_groups.items():
            if memberships.intersection(groups):
                foot_ranges[side][0] = min(foot_ranges[side][0], z)
                foot_ranges[side][1] = max(foot_ranges[side][1], z)
    whole_body_range[0] = min(whole_body_range[0], lowest)
    whole_body_range[1] = max(whole_body_range[1], lowest)
    evaluated.to_mesh_clear()
print("ALL_FRAME_FOOT_MIN_MAX", foot_ranges)
print("ALL_FRAME_WHOLE_BODY_LOWEST_RANGE", whole_body_range,
      "STATIC_FLOOR", static_min)
print("ALL_FRAME_TORSO_TILT_RANGE_DEG", min(torso_angles), max(torso_angles))

for frame in (1, 65, 121, 236):
    scene.frame_set(frame)
    depsgraph = bpy.context.evaluated_depsgraph_get()
    depsgraph.update()
    evaluated = mesh.evaluated_get(depsgraph)
    posed_mesh = evaluated.to_mesh()
    lowest = min((evaluated.matrix_world @ v.co).z for v in posed_mesh.vertices)
    toe_positions = {
        name: tuple(player_armature.matrix_world @ player_armature.pose.bones[name].matrix.translation)
        for name in ("Toe_L", "Toe_R")
    }
    evaluated.to_mesh_clear()
    hips = player_armature.pose.bones["Hips"].matrix.translation
    neck = player_armature.pose.bones["Neck"].matrix.translation
    torso_axis_world = player_armature.matrix_world.to_3x3() @ (neck - hips)
    torso_angle = torso_axis_world.angle(Vector((0, 0, 1))) * 180.0 / 3.14159265
    print("FRAME", frame, "STATIC_FLOOR", static_min,
          "POSED_MESH_LOWEST", lowest, "CLEARANCE", lowest - static_min,
          "TORSO_ANGLE_FROM_VERTICAL_DEG", torso_angle,
          "ARMATURE_UP", tuple(player_armature.matrix_world.to_3x3() @ Vector((0, 1, 0))),
          "TOES", toe_positions)
    scene.render.filepath = rf"{output}\wholebody-pose-{frame:04}.png"
    bpy.ops.render.render(write_still=True)
