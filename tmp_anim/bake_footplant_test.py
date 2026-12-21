import bpy
import math
from mathutils import Matrix, Quaternion, Vector

model = r"C:\Rust\kaken\assets\3d\player\panime.glb"
idle = r"C:\Rust\kaken\assets\3d\player\animations\converted\idle.glb"
output = r"C:\Rust\kaken\logs\performance\player-grounding\idle-footplant-trial9.glb"

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=model)
player_armature = next(obj for obj in bpy.data.objects if obj.type == "ARMATURE")
mesh_obj = next(obj for obj in bpy.data.objects if obj.name == "SiroinoSotai_PC")
bind_rotation = Quaternion((0.979554, 0.16216345, -0.11740413, -0.019830104))
armature_up = bind_rotation @ Vector((0, 1, 0))
alignment = armature_up.rotation_difference(Vector((0, 1, 0)))
facing = Quaternion((0, 1, 0), math.pi)
y_to_z = Quaternion((1, 0, 0), math.pi / 2)
visual_root_rotation = y_to_z @ (facing @ alignment) @ y_to_z.inverted()
bind_translation = Vector((0.0016083, -0.02752477, -0.24230832))
visual_root_translation = (
    facing @ (bind_translation - alignment @ bind_translation)
    - Vector((0, 0.484, 0))
)
player_armature.matrix_world = (
    Matrix.Translation(y_to_z @ visual_root_translation)
    @ visual_root_rotation.to_matrix().to_4x4()
    @ player_armature.matrix_world
)

bpy.ops.import_scene.gltf(filepath=idle)
clip_armature = next(
    obj for obj in reversed(list(bpy.data.objects))
    if obj.type == "ARMATURE" and obj != player_armature
)
source_action = clip_armature.animation_data.action
action = source_action.copy()
slot = action.slots[0]
player_armature.animation_data_create()
player_armature.animation_data.action = action
player_armature.animation_data.action_slot = slot

scene = bpy.context.scene
scene.frame_start = 1
scene.frame_end = 335

group_ids = {
    group.name: group.index for group in mesh_obj.vertex_groups
    if group.name in {"Foot_L", "Foot_R", "Toe_L", "Toe_R"}
}
side_groups = {
    "L": (group_ids["Foot_L"], group_ids["Toe_L"]),
    "R": (group_ids["Foot_R"], group_ids["Toe_R"]),
}

def mesh_foot_minima():
    depsgraph = bpy.context.evaluated_depsgraph_get()
    depsgraph.update()
    evaluated = mesh_obj.evaluated_get(depsgraph)
    mesh = evaluated.to_mesh()
    result = {"L": float("inf"), "R": float("inf")}
    for vertex in mesh.vertices:
        z = (evaluated.matrix_world @ vertex.co).z
        memberships = {group.group for group in vertex.groups if group.weight > 0.2}
        for side, groups in side_groups.items():
            if memberships.intersection(groups):
                result[side] = min(result[side], z)
    evaluated.to_mesh_clear()
    return result

player_action = player_armature.animation_data.action
player_slot = player_armature.animation_data.action_slot
player_armature.animation_data.action = None
player_pose_position = player_armature.data.pose_position
player_armature.data.pose_position = "REST"
static = mesh_foot_minima()
player_armature.data.pose_position = player_pose_position
player_armature.animation_data.action = player_action
player_armature.animation_data.action_slot = player_slot
bpy.context.view_layer.update()

location_curves = {}
spine_rotation_curves = {}
for layer in action.layers:
    for strip in layer.strips:
        for bag in strip.channelbags:
            for curve in bag.fcurves:
                if curve.data_path in (
                    'pose.bones["Foot_L"].location',
                    'pose.bones["Foot_R"].location',
                ):
                    curve.mute = True
                    bone_name = "Foot_L" if "Foot_L" in curve.data_path else "Foot_R"
                    location_curves[(bone_name, curve.array_index)] = curve
                elif curve.data_path == 'pose.bones["Spine"].rotation_quaternion':
                    spine_rotation_curves[curve.array_index] = curve
print("ACTION", action.name, "SLOTS", len(action.slots),
      "RANGE", tuple(action.frame_range), "STATIC_FOOT_MIN", static,
      "MUTED_LOCATION_CURVES", len(location_curves),
      "SPINE_ROTATION_CURVES", len(spine_rotation_curves))
print("SPINE_ROTATION_MODE", player_armature.pose.bones["Spine"].rotation_mode,
      "SPINE_CURVES", [
          (curve.data_path, curve.array_index, len(curve.keyframe_points))
          for layer in action.layers
          for strip in layer.strips
          for bag in strip.channelbags
          for curve in bag.fcurves
          if 'pose.bones["Spine"]' in curve.data_path
      ])

location_samples = {
    (bone_name, axis): []
    for bone_name in ("Foot_L", "Foot_R")
    for axis in range(3)
}
spine_rotation_samples = {axis: [] for axis in range(4)}
previous_spine_rotation = None
for frame in range(1, 336):
    scene.frame_set(frame)
    bpy.context.view_layer.update()
    armature_rotation = player_armature.matrix_world.to_quaternion()
    spine = player_armature.pose.bones["Spine"]
    for _ in range(4):
        hips = player_armature.pose.bones["Hips"].matrix.translation
        neck = player_armature.pose.bones["Neck"].matrix.translation
        torso_axis = neck - hips
        torso_axis_world = armature_rotation @ torso_axis
        if torso_axis_world.angle(Vector((0, 0, 1))) < math.radians(0.01):
            break
        world_delta = torso_axis_world.rotation_difference(Vector((0, 0, 1)))
        armature_delta = (
            armature_rotation.inverted()
            @ world_delta
            @ armature_rotation
        )
        head = spine.matrix.translation.copy()
        pivot = Matrix.Translation(head)
        spine.matrix = (
            pivot
            @ armature_delta.to_matrix().to_4x4()
            @ pivot.inverted()
            @ spine.matrix
        )
        bpy.context.view_layer.update()
    spine_rotation = spine.rotation_quaternion.copy()
    rotation_values = tuple(spine_rotation)
    if previous_spine_rotation is not None and spine_rotation.dot(
        Quaternion(previous_spine_rotation)
    ) < 0:
        rotation_values = tuple(-value for value in rotation_values)
    previous_spine_rotation = rotation_values
    for axis, value in enumerate(rotation_values):
        spine_rotation_samples[axis].append((frame, value))
    current = mesh_foot_minima()
    for side, bone_name in (("L", "Foot_L"), ("R", "Foot_R")):
        correction = static[side] - current[side]
        bone = player_armature.pose.bones[bone_name]
        armature_delta = (
            player_armature.matrix_world.to_3x3().inverted()
            @ Vector((0, 0, correction))
        )
        matrix = bone.matrix.copy()
        matrix.translation += armature_delta
        bone.matrix = matrix
        bpy.context.view_layer.update()
        for axis in range(3):
            location_samples[(bone_name, axis)].append(
                (frame, bone.location[axis])
            )
        if frame == 121:
            print("BAKED_LOCATION", bone_name, tuple(bone.location))

for key, curve in location_curves.items():
    curve.keyframe_points.clear()
    for frame, value in location_samples[key]:
        point = curve.keyframe_points.insert(frame, value, options={"FAST"})
        point.interpolation = "LINEAR"
    curve.mute = False
    curve.update()
for axis, curve in spine_rotation_curves.items():
    curve.keyframe_points.clear()
    for frame, value in spine_rotation_samples[axis]:
        point = curve.keyframe_points.insert(frame, value, options={"FAST"})
        point.interpolation = "LINEAR"
    curve.update()
print("LOCATION_CURVE_SAMPLES", {
    key: (len(curve.keyframe_points),
          min(point.co.y for point in curve.keyframe_points),
          max(point.co.y for point in curve.keyframe_points))
    for key, curve in location_curves.items()
})
print("SPINE_ROTATION_SAMPLES", {
    axis: len(curve.keyframe_points)
    for axis, curve in spine_rotation_curves.items()
})

def collect_range():
    ranges = {side: [float("-inf"), float("inf")] for side in side_groups}
    for frame in range(1, 336):
        scene.frame_set(frame)
        current = mesh_foot_minima()
        for side in side_groups:
            delta = current[side] - static[side]
            ranges[side][0] = max(ranges[side][0], delta)
            ranges[side][1] = min(ranges[side][1], delta)
    return ranges

print("FOOT_DEVIATION_RANGES_AFTER_BAKE", collect_range())

clip_armature.animation_data.action = action
clip_armature.animation_data.action_slot = slot
scene.frame_set(121)
bpy.context.view_layer.update()
print("EXPORT_POSE_LOCATIONS", {
    name: tuple(clip_armature.pose.bones[name].location)
    for name in ("Foot_L", "Foot_R")
})
bpy.ops.object.select_all(action="DESELECT")
clip_armature.select_set(True)
bpy.context.view_layer.objects.active = clip_armature
bpy.ops.export_scene.gltf(
    filepath=output,
    export_format="GLB",
    use_selection=True,
    export_animations=True,
    export_animation_mode="SCENE",
    export_frame_range=True,
)
print("EXPORTED", output)
