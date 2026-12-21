import bpy
from mathutils import Vector

model = r"C:\Rust\kaken\assets\3d\player\panime.glb"
idle = r"C:\Rust\kaken\assets\3d\player\animations\converted\idle.glb"

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=model)
armature = next(obj for obj in bpy.data.objects if obj.type == "ARMATURE")
mesh_obj = next(obj for obj in bpy.data.objects if obj.name == "SiroinoSotai_PC")
group_ids = {
    group.name: group.index for group in mesh_obj.vertex_groups
    if group.name in {"Foot_L", "Foot_R", "Toe_L", "Toe_R"}
}
side_groups = {
    "L": (group_ids["Foot_L"], group_ids["Toe_L"]),
    "R": (group_ids["Foot_R"], group_ids["Toe_R"]),
}

bpy.ops.import_scene.gltf(filepath=idle)
clip_armature = next(
    obj for obj in reversed(list(bpy.data.objects))
    if obj.type == "ARMATURE" and obj != armature
)
action = clip_armature.animation_data.action
armature.animation_data_create()
armature.animation_data.action = clip_armature.animation_data.action
armature.animation_data.action_slot = clip_armature.animation_data.action_slot
foot_location_curves = []
for layer in action.layers:
    for strip in layer.strips:
        for bag in strip.channelbags:
            for curve in bag.fcurves:
                if curve.data_path in ('pose.bones["Foot_L"].location',
                                       'pose.bones["Foot_R"].location'):
                    foot_location_curves.append(curve)
                if 'Foot_L' in curve.data_path or 'Foot_R' in curve.data_path:
                    print("CURVE", curve.data_path, curve.array_index,
                          [(round(k.co.x, 2), round(k.co.y, 6)) for k in curve.keyframe_points[:4]])

def minima(frame):
    bpy.context.scene.frame_set(frame)
    depsgraph = bpy.context.evaluated_depsgraph_get()
    depsgraph.update()
    evaluated = mesh_obj.evaluated_get(depsgraph)
    mesh = evaluated.to_mesh()
    result = {"L": float("inf"), "R": float("inf")}
    for vertex in mesh.vertices:
        z = (evaluated.matrix_world @ vertex.co).z
        memberships = {g.group for g in vertex.groups if g.weight > 0.2}
        for side, groups in side_groups.items():
            if memberships.intersection(groups):
                result[side] = min(result[side], z)
    evaluated.to_mesh_clear()
    return result

static = {"L": float("inf"), "R": float("inf")}
for vertex in mesh_obj.data.vertices:
    z = (mesh_obj.matrix_world @ vertex.co).z
    memberships = {g.group for g in vertex.groups if g.weight > 0.2}
    for side, groups in side_groups.items():
        if memberships.intersection(groups):
            static[side] = min(static[side], z)

frame = 121
before = minima(frame)
print("STATIC", static, "BEFORE", before)
for curve in foot_location_curves:
    curve.mute = True
scene = bpy.context.scene
scene.frame_set(frame)
bpy.context.view_layer.update()
for side, bone_name in (("L", "Foot_L"), ("R", "Foot_R")):
    correction = static[side] - before[side]
    bone = armature.pose.bones[bone_name]
    armature_delta = armature.matrix_world.to_3x3().inverted() @ Vector((0, 0, correction))
    matrix = bone.matrix.copy()
    matrix.translation += armature_delta
    bone.matrix = matrix
    bpy.context.view_layer.update()
depsgraph = bpy.context.evaluated_depsgraph_get()
depsgraph.update()
evaluated = mesh_obj.evaluated_get(depsgraph)
posed_mesh = evaluated.to_mesh()
after = {"L": float("inf"), "R": float("inf")}
for vertex in posed_mesh.vertices:
    z = (evaluated.matrix_world @ vertex.co).z
    memberships = {g.group for g in vertex.groups if g.weight > 0.2}
    for side, groups in side_groups.items():
        if memberships.intersection(groups):
            after[side] = min(after[side], z)
evaluated.to_mesh_clear()
print("AFTER", after, "CHANGE", {side: after[side] - before[side] for side in before})
