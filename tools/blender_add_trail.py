# Blender内のText Editorで実行するスクリプト
# 手順:
# 1. Blenderで sword.blend を開く
# 2. Shift+A > Text > New で新しいテキストを作成
# 3. このスクリプトの内容を貼り付け
# 4. Alt+P で実行

import bpy
import sys
import os

# sword_trailアドオンのパス
ADDON_PATH = r"C:\Rust\kaken\sword_trail"

# アドオンのディレクトリをPythonパスに追加
addon_dir = os.path.dirname(ADDON_PATH)
if addon_dir not in sys.path:
    sys.path.insert(0, addon_dir)

# アドオンをインポート
import importlib.util
spec = importlib.util.spec_from_file_location("sword_trail", os.path.join(ADDON_PATH, "__init__.py"))
sword_trail = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sword_trail)

# アセットをロード
print("Loading sword_trail assets...")
appended = sword_trail.ensure_assets()
print(f"Appended: {appended}")

# メッシュオブジェクトを探す
mesh_obj = None
for obj in bpy.data.objects:
    if obj.type == 'MESH':
        mesh_obj = obj
        print(f"Found mesh: {obj.name}")
        break

if mesh_obj is None:
    print("Error: No mesh object found")
else:
    # アクティブオブジェクトに設定
    bpy.context.view_layer.objects.active = mesh_obj
    mesh_obj.select_set(True)

    # ノードグループを取得
    ng = bpy.data.node_groups.get(sword_trail.GROUP_NAME)
    if ng is None:
        print("Error: Could not load the Sword Trail node group")
    else:
        # 既存のモディファイアを確認
        mod = next((m for m in mesh_obj.modifiers
                    if m.type == 'NODES' and m.node_group is ng), None)

        if mod is None:
            # 新しいモディファイアを追加
            mod = mesh_obj.modifiers.new(name=sword_trail.MODIFIER_NAME, type='NODES')
            mod.node_group = ng
            print("Added Sword Trail modifier")
        else:
            print("Sword Trail modifier already exists, reconfiguring...")

        # コンフィグレーション
        try:
            info = sword_trail.configure(mesh_obj, mod, material_name="TrailMat_ToonFire")
            print(f"Configured trail: blade along {info['axis']}, "
                  f"verts {info['base']}/{info['mid']}/{info['tip']}, "
                  f"{'curved' if info['curved'] else 'straight'}")
        except Exception as e:
            print(f"Error configuring trail: {e}")

        # モディファイアの順序を調整
        sword_trail.order_after_armature(mesh_obj, mod)

        # シーン設定
        scene = bpy.context.scene
        scene.frame_start = 1
        scene.frame_end = 30

        # キーフレーム設定
        print("Setting up trail animation...")
        ids = sword_trail._socket_ids(mod.node_group)

        print("  Frame 1: Trail OFF")
        scene.frame_set(1)
        sword_trail._set(mod, ids, "Trail Active", False)
        try:
            mesh_obj.keyframe_insert(modifier=mod.name, data_path=f"[{ids['Trail Active']}]")
        except:
            path = f'modifiers["{mod.name}"].properties.inputs.{ids["Trail Active"]}.value'
            mesh_obj.keyframe_insert(path)

        print("  Frame 10: Trail ON (slash start)")
        scene.frame_set(10)
        sword_trail._set(mod, ids, "Trail Active", True)
        try:
            mesh_obj.keyframe_insert(modifier=mod.name, data_path=f"[{ids['Trail Active']}]")
        except:
            path = f'modifiers["{mod.name}"].properties.inputs.{ids["Trail Active"]}.value'
            mesh_obj.keyframe_insert(path)

        print("  Frame 20: Trail OFF (slash end)")
        scene.frame_set(20)
        sword_trail._set(mod, ids, "Trail Active", False)
        try:
            mesh_obj.keyframe_insert(modifier=mod.name, data_path=f"[{ids['Trail Active']}]")
        except:
            path = f'modifiers["{mod.name}"].properties.inputs.{ids["Trail Active"]}.value'
            mesh_obj.keyframe_insert(path)

        # インターポレーションをCONSTANTに設定
        sword_trail._make_constant(mesh_obj)

        print("\nDone! Now press Space to play animation (frames 10-20 show the trail)")
