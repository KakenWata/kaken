# bake_fire_particles.py — 炎.blend のパーティクルシステムを
# 実オブジェクトのアニメーションとしてベイクし dragonFire.glb へ出力する。
#
# 使い方:
#   blender -b 炎.blend --python tmp_firecheck/bake_fire_particles.py
#
# 方針:
#   - パーティクルは「評価済みインスタンス」として depsgraph.object_instances
#     から毎フレーム採取する（パーティクルID管理が不要になる）。
#   - 炎クアッド4種ごとにオブジェクトプールを作り、毎フレーム
#     生存個体の行列を割り当ててキーフレーム化。余りは scale=0 で退避。
#   - メッシュは Displace 等のモディファイア適用済み（evaluated）をコピー。
#   - export_animation_mode='SCENE' で全オブジェクトを1本の
#     アニメーションクリップとして書き出す（ゲーム側は Animation(0) で再生）。

import bpy
import sys
from mathutils import Matrix

TEX = r"C:\Rust\kaken\assets\fx\flame.png"
OUT = r"C:\Rust\kaken\assets\3d\dragon\dragonFire.glb"
EMITTER_NAME = "Icosphere"
# コレクション honoo の実メッシュ（平面 は頂点0なので除外）
PLANE_NAMES = ["平面.001", "平面.002", "平面.003", "平面.004"]
# ベイクするシーンフレーム範囲（定常状態に入ってから）
SIM_START = 51
SIM_END = 150
BAKE_FRAMES = SIM_END - SIM_START + 1  # 100
# 種類ごとのオブジェクトプール上限（同時生存数のピークを見て決める。
# 足りなければ個体を捨てる＝稀なピークでの欠落を許容）
POOL_PER_TYPE = 72

scene = bpy.context.scene

# ---------------------------------------------------------------------------
# 1) 全フレームのインスタンス行列を採取
# ---------------------------------------------------------------------------
# frames[f] = {plane_name: [Matrix, ...]}
frames = []
for f in range(SIM_START, SIM_END + 1):
    scene.frame_set(f)
    dg = bpy.context.evaluated_depsgraph_get()
    emitter_eval = bpy.data.objects[EMITTER_NAME].evaluated_get(dg)
    per_type = {n: [] for n in PLANE_NAMES}
    for inst in dg.object_instances:
        if not inst.is_instance:
            continue
        # パーティクル由来のインスタンスだけ拾う（親がエミッタ）
        parent = inst.parent
        if parent is None:
            continue
        # パーティクル由来のインスタンスだけ拾う（親がエミッタ）
        pname_parent = getattr(parent, "original", parent).name
        if pname_parent != EMITTER_NAME:
            continue
        name = inst.object.name
        if name in per_type:
            per_type[name].append(inst.matrix_world.copy())
    frames.append(per_type)
    if (f - SIM_START) % 20 == 0:
        total = sum(len(v) for v in per_type.values())
        print(f"[bake] frame {f}: {total} instances")

totals = [sum(len(frames[i][n]) for i in range(BAKE_FRAMES)) for n in PLANE_NAMES]
maxes = [max(len(frames[i][n]) for i in range(BAKE_FRAMES)) for n in PLANE_NAMES]
print("[bake] per-type totals:", dict(zip(PLANE_NAMES, totals)))
print("[bake] per-type max alive:", dict(zip(PLANE_NAMES, maxes)))

# ---------------------------------------------------------------------------
# 2) プールオブジェクト作成（評価済みメッシュ＋マテリアル）
# ---------------------------------------------------------------------------
# 画像
img = bpy.data.images.load(TEX)
img.name = "flame"

# マテリアル: 現行 dragonFire.glb と同じ見え方に合わせる
# （ベース=flame.png、発光=橙×2.0。AgXで白飛びしない値）
mat = bpy.data.materials.new("FireBakeMat")
mat.use_nodes = True
nt = mat.node_tree
nt.nodes.clear()
out_n = nt.nodes.new("ShaderNodeOutputMaterial")
bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
tex_n = nt.nodes.new("ShaderNodeTexImage")
tex_n.image = img
tex_n.interpolation = "Linear"
nt.links.new(tex_n.outputs["Color"], bsdf.inputs["Base Color"])
nt.links.new(tex_n.outputs["Alpha"], bsdf.inputs["Alpha"])
nt.links.new(bsdf.outputs["BSDF"], out_n.inputs["Surface"])
bsdf.inputs["Roughness"].default_value = 1.0
bsdf.inputs["Metallic"].default_value = 0.0
bsdf.inputs["Emission Color"].default_value = (1.0, 0.45, 0.12, 1.0)
bsdf.inputs["Emission Strength"].default_value = 2.0
try:
    mat.surface_render_method = "DITHERED"
except Exception:
    pass
try:
    mat.blend_method = "BLEND"
except Exception:
    pass

pools = {n: [] for n in PLANE_NAMES}
mesh_cache = {}
scene_col = bpy.context.scene.collection

for pname in PLANE_NAMES:
    src = bpy.data.objects[pname]
    # Displace 等を適用した評価済みメッシュを取得
    dg = bpy.context.evaluated_depsgraph_get()
    ev = src.evaluated_get(dg)
    me = bpy.data.meshes.new_from_object(ev, depsgraph=dg)
    mesh_cache[pname] = me
    for i in range(POOL_PER_TYPE):
        ob = bpy.data.objects.new(f"FB_{pname}_{i:03d}", me)
        ob.rotation_mode = 'QUATERNION'
        ob.data.materials.clear()
        ob.data.materials.append(mat)
        scene_col.objects.link(ob)
        pools[pname].append(ob)

# 元の板・エミッタはエクスポート対象から外すため非表示にする
# （エクスポートは use_selection なので選択さえしなければよい）

# ---------------------------------------------------------------------------
# 3) キーフレームベイク
# ---------------------------------------------------------------------------
# スケール0の退避行列（回転は単位四元数のままにする）
ZERO = Matrix.Scale(0.0, 4)

for bi, per_type in enumerate(frames):
    f = bi + 1  # 出力アニメーションは 1..BAKE_FRAMES
    for pname in PLANE_NAMES:
        mats = per_type[pname][:POOL_PER_TYPE]
        pool = pools[pname]
        for i, ob in enumerate(pool):
            if i < len(mats):
                m = mats[i]
                ob.matrix_world = m
            else:
                ob.matrix_world = ZERO
            ob.keyframe_insert("location", frame=f)
            ob.keyframe_insert("rotation_quaternion", frame=f)
            ob.keyframe_insert("scale", frame=f)
    if bi % 20 == 0:
        print(f"[bake] keyframed output frame {f}/{BAKE_FRAMES}")

# 補間は LINEAR（パーティクルの動きは連続なので）
def _iter_fcurves(action):
    # Blender 4.4+/5.0 のスロット付きアクションと旧 fcurves API の両対応
    try:
        for layer in action.layers:
            for strip in layer.strips:
                for cb in strip.channelbags:
                    yield from cb.fcurves
        return
    except (AttributeError, TypeError):
        pass
    try:
        yield from action.fcurves
    except AttributeError:
        return

for ob in [o for pool in pools.values() for o in pool]:
    if ob.animation_data and ob.animation_data.action:
        for fc in _iter_fcurves(ob.animation_data.action):
            for kp in fc.keyframe_points:
                kp.interpolation = 'LINEAR'

# ---------------------------------------------------------------------------
# 4) エクスポート（プールオブジェクトのみ選択）
# ---------------------------------------------------------------------------
# SCENE モードはシーンのフレーム範囲全体をベイクするので、
# ベイク済み範囲だけに切り詰める（1..BAKE_FRAMES）。
scene.frame_start = 1
scene.frame_end = BAKE_FRAMES
scene.frame_set(1)

bpy.ops.object.select_all(action='DESELECT')
for pool in pools.values():
    for ob in pool:
        ob.select_set(True)

bpy.ops.export_scene.gltf(
    filepath=OUT,
    export_format="GLB",
    use_selection=True,
    export_animation_mode="SCENE",
    export_animations=True,
    export_yup=True,
    export_apply=True,
    export_image_format="AUTO",
)
print("EXPORTED", OUT)
