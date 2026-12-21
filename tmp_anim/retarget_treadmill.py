"""Mixamo リグの FBX をプレイヤーリグ（panime.glb）へリターゲットして GLB 出力する。

使い方:
  blender -b --python tmp_anim/retarget_treadmill.py -- <src.fbx> <out.glb>

- panime.glb のアーマチュアをインポートし、ボーン名対応表で
  Mixamo 側の各ボーンへ COPY_ROTATION / COPY_LOCATION(WORLD) 制約を掛ける。
- Hips はワールド位置をコピーした後、バインド高比率でローカル移動量を
  スケールして焼き付ける（キャラの身長差で浮かないようにするため）。
- 制約評価済みポーズを nla.bake でアクション化し、アーマチュアのみ GLB 出力。
"""
import bpy, sys, os
from mathutils import Vector

argv = sys.argv[sys.argv.index("--") + 1:]
SRC_FBX = argv[0]
OUT_GLB = argv[1]
PANIME = r"C:\Rust\kaken\assets\3d\player\panime.glb"

# プレイヤー骨名 -> Mixamo 骨名（"mixamorig:" プレフィックス付き）
MAP = {
    "Hips": "mixamorig:Hips",
    "Spine": "mixamorig:Spine",
    "Chest": "mixamorig:Spine2",
    "Neck": "mixamorig:Neck",
    "Head": "mixamorig:Head",
    "Shoulder_L": "mixamorig:LeftShoulder",
    "Shoulder_R": "mixamorig:RightShoulder",
    "UpperArm_L": "mixamorig:LeftArm",
    "UpperArm_R": "mixamorig:RightArm",
    "LowerArm_L": "mixamorig:LeftForeArm",
    "LowerArm_R": "mixamorig:RightForeArm",
    "Hand_L": "mixamorig:LeftHand",
    "Hand_R": "mixamorig:RightHand",
    "UpperLeg_L": "mixamorig:LeftUpLeg",
    "UpperLeg_R": "mixamorig:RightUpLeg",
    "LowerLeg_L": "mixamorig:LeftLeg",
    "LowerLeg_R": "mixamorig:RightLeg",
    "Foot_L": "mixamorig:LeftFoot",
    "Foot_R": "mixamorig:RightFoot",
    "Toe_L": "mixamorig:LeftToeBase",
    "Toe_R": "mixamorig:RightToeBase",
}
for side, pre in (("L", "Left"), ("R", "Right")):
    for finger, mix in (
        ("Thumb", "Thumb"),
        ("Index", "Index"),
        ("Middle", "Middle"),
        ("Ring", "Ring"),
        ("Little", "Pinky"),
    ):
        for i, part in enumerate(("Proximal", "Intermediate", "Distal"), 1):
            MAP[f"{finger}{part}_{side}"] = f"mixamorig:{pre}Hand{mix}{i}"


def find_armature(pred):
    for o in bpy.data.objects:
        if o.type == "ARMATURE" and pred(o):
            return o
    return None


# --- 1. プレイヤーリグ（panime.glb）をインポート -------------------------
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=PANIME)
player_arm = find_armature(lambda o: "Hand_R" in o.data.bones)
assert player_arm, "panime armature not found"

# --- 2. Mixamo FBX をインポート ------------------------------------------
bpy.ops.import_scene.fbx(filepath=SRC_FBX)
src_arm = find_armature(lambda o: any("mixamorig" in b.name for b in o.data.bones))
assert src_arm, "mixamo armature not found"
# メッシュ等の余計なオブジェクトは両アーマチュア以外削除
for o in list(bpy.data.objects):
    if o != player_arm and o != src_arm:
        bpy.data.objects.remove(o, do_unlink=True)

# Mixamo 側のアクションを明示的にアクティブ化
if src_arm.animation_data and src_arm.animation_data.action is None:
    acts = [a for a in bpy.data.actions if a.users > 0]
    if acts:
        src_arm.animation_data.action = acts[0]
src_action = src_arm.animation_data.action if src_arm.animation_data else None
assert src_action, "no action on mixamo armature"

# フレーム範囲をアクションのキー範囲から取得
scn = bpy.context.scene
lo, hi = 1e9, -1e9
for layer in src_action.layers:
    for strip in layer.strips:
        for cb in strip.channelbags:
            for fc in cb.fcurves:
                if fc.keyframe_points:
                    lo = min(lo, fc.keyframe_points[0].co[0])
                    hi = max(hi, fc.keyframe_points[-1].co[0])
scn.frame_start = int(lo)
scn.frame_end = int(hi)
scn.frame_set(int(lo))

# --- 3. バインド時の腰高比率を計算 ---------------------------------------
def bone_head_world(arm_obj, bone_name):
    pb = arm_obj.pose.bones.get(bone_name)
    if pb:
        return arm_obj.matrix_world @ pb.head
    b = arm_obj.data.bones.get(bone_name)
    return arm_obj.matrix_world @ b.head_local if b else None


# プレイヤー側リグの Rest ポーズ（シーン評価前）での腰高
player_hips_rest = bone_head_world(player_arm, "Hips")
src_hips_rest = bone_head_world(src_arm, MAP["Hips"])
print("player hips rest:", player_hips_rest, "src hips rest:", src_hips_rest)
scale = player_hips_rest.z / src_hips_rest.z if src_hips_rest and src_hips_rest.z else 1.0
print("hips height scale:", scale)

# --- 4. 制約を張る --------------------------------------------------------
matched = 0
for p_name, s_name in MAP.items():
    pb = player_arm.pose.bones.get(p_name)
    if pb is None or s_name not in src_arm.pose.bones:
        print("SKIP", p_name, "->", s_name)
        continue
    rot = pb.constraints.new("COPY_ROTATION")
    rot.target = src_arm
    rot.subtarget = s_name
    rot.target_space = "WORLD"
    rot.owner_space = "WORLD"
    rot.mix_mode = "REPLACE"
    if p_name == "Hips":
        loc = pb.constraints.new("COPY_LOCATION")
        loc.target = src_arm
        loc.subtarget = s_name
        loc.target_space = "WORLD"
        loc.owner_space = "WORLD"
    matched += 1
print("constraints:", matched)

# --- 5. ベイク（評価済みポーズ行列を matrix_basis に戻して焼き付け） ---------
scn.frame_set(int(lo))
for pb in player_arm.pose.bones:
    pb.rotation_mode = "QUATERNION"
player_arm.animation_data_create()
act = bpy.data.actions.new("run_treadmill")
player_arm.animation_data.action = act

n_frames = int(hi) - int(lo) + 1
# 親→子の順に処理するため深さ順にソート
bone_depth = {}
def depth(pb):
    d = 0
    p = pb.parent
    while p is not None:
        d += 1
        p = p.parent
    return d
ordered = sorted(player_arm.pose.bones, key=depth)

for i, f in enumerate(range(int(lo), int(hi) + 1)):
    scn.frame_set(f)
    bpy.context.view_layer.update()
    finals = {}
    for pb in ordered:
        # 最終ポーズ（アーマチュア空間）を rest 基準の basis に変換。
        # final = parent_final @ (parent_rest^-1 @ rest) @ basis
        M = pb.matrix.copy()
        rest = pb.bone.matrix_local
        if pb.parent is None:
            basis = rest.inverted() @ M
        else:
            PF = finals[pb.parent.name]
            PR = pb.parent.bone.matrix_local
            basis = rest.inverted() @ PR @ PF.inverted() @ M
        finals[pb.name] = M
        loc, rot, sca = basis.decompose()
        pb.location = loc
        pb.rotation_quaternion = rot
        pb.scale = sca
        pb.keyframe_insert("location", frame=f)
        pb.keyframe_insert("rotation_quaternion", frame=f)
        pb.keyframe_insert("scale", frame=f)
    if i % 30 == 0:
        print("bake", f, "/", int(hi), flush=True)

# 補間を LINEAR に
for layer in act.layers:
    for strip in layer.strips:
        for cb in strip.channelbags:
            for fc in cb.fcurves:
                for kp in fc.keyframe_points:
                    kp.interpolation = "LINEAR"

# --- 6. Hips のローカル移動量を身長比でスケール ---------------------------
for layer in act.layers:
    for strip in layer.strips:
        for cb in strip.channelbags:
            for fc in cb.fcurves:
                if fc.data_path == 'pose.bones["Hips"].location':
                    for kp in fc.keyframe_points:
                        kp.co[1] *= scale
                        kp.handle_left[1] *= scale
                        kp.handle_right[1] *= scale

# --- 7. 制約を除去して Mixamo 側を削除 ------------------------------------
for pb in player_arm.pose.bones:
    for con in list(pb.constraints):
        pb.constraints.remove(con)
for o in list(bpy.data.objects):
    if o != player_arm:
        bpy.data.objects.remove(o, do_unlink=True)
# 他のアクションを整理（ACTIVE_ACTIONS で今のものだけ出るように）
for a in list(bpy.data.actions):
    if player_arm.animation_data and a != player_arm.animation_data.action:
        bpy.data.actions.remove(a)

os.makedirs(os.path.dirname(OUT_GLB), exist_ok=True)
bpy.ops.export_scene.gltf(
    filepath=OUT_GLB,
    export_format="GLB",
    export_animations=True,
    export_animation_mode="ACTIVE_ACTIONS",
    export_yup=True,
    export_apply=False,
    export_extras=False,
)
print("EXPORTED", OUT_GLB)
