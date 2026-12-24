#!/usr/bin/env python3
"""剣のアニメーションとトレイルを修正（Blender 5.3対応）"""

import bpy
import math
import sys
import os

# sword_trailアドオンのパス
ADDON_PATH = r"C:\Rust\kaken\sword_trail"

def main():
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
    sword_trail.ensure_assets()

    # メッシュオブジェクトを探す
    mesh_obj = None
    for obj in bpy.data.objects:
        if obj.type == 'MESH':
            mesh_obj = obj
            print(f"Found mesh: {obj.name}")
            break

    if mesh_obj is None:
        print("Error: No mesh object found")
        return

    # アクティブオブジェクトに設定
    bpy.context.view_layer.objects.active = mesh_obj
    mesh_obj.select_set(True)

    # スケールを大きくして見やすく
    print(f"Original scale: {mesh_obj.scale}")
    mesh_obj.scale = (1.0, 1.0, 1.0)
    print(f"New scale: {mesh_obj.scale}")

    # 既存のアニメーションをクリア
    if mesh_obj.animation_data:
        if mesh_obj.animation_data.action:
            bpy.data.actions.remove(mesh_obj.animation_data.action)
        mesh_obj.animation_data_clear()

    # 新しいアクションを作成
    action = bpy.data.actions.new(name="SwordSlash")
    mesh_obj.animation_data_create()
    mesh_obj.animation_data.action = action

    # シーン設定
    scene = bpy.context.scene
    scene.frame_start = 1
    scene.frame_end = 30

    # 斬撃アニメーションを設定（Blender 5.3のslotted actions対応）
    print("Setting up slash animation...")

    # フレーム1: 初期位置
    scene.frame_set(1)
    mesh_obj.rotation_euler = (math.radians(-60), 0, 0)
    mesh_obj.keyframe_insert(data_path="rotation_euler")

    # フレーム10: 斬撃開始
    scene.frame_set(10)
    mesh_obj.rotation_euler = (math.radians(-60), 0, 0)
    mesh_obj.keyframe_insert(data_path="rotation_euler")

    # フレーム15: 斬撃中間
    scene.frame_set(15)
    mesh_obj.rotation_euler = (math.radians(60), 0, 0)
    mesh_obj.keyframe_insert(data_path="rotation_euler")

    # フレーム20: 斬撃終了
    scene.frame_set(20)
    mesh_obj.rotation_euler = (math.radians(90), 0, 0)
    mesh_obj.keyframe_insert(data_path="rotation_euler")

    # フレーム30: 元の位置
    scene.frame_set(30)
    mesh_obj.rotation_euler = (math.radians(-60), 0, 0)
    mesh_obj.keyframe_insert(data_path="rotation_euler")

    # Sword Trailモディファイアを設定
    ng = bpy.data.node_groups.get(sword_trail.GROUP_NAME)
    if ng is None:
        print("Error: Could not load the Sword Trail node group")
        return

    mod = next((m for m in mesh_obj.modifiers
                if m.type == 'NODES' and m.node_group is ng), None)

    if mod is None:
        mod = mesh_obj.modifiers.new(name=sword_trail.MODIFIER_NAME, type='NODES')
        mod.node_group = ng
        print("Added Sword Trail modifier")
    else:
        print("Sword Trail modifier already exists, reconfiguring...")

    # モディファイアを有効化
    mod.show_viewport = True
    mod.show_render = True

    # コンフィグレーション
    try:
        info = sword_trail.configure(mesh_obj, mod, material_name="TrailMat_ToonFire")
        print(f"Configured trail: blade along {info['axis']}, "
              f"verts {info['base']}/{info['mid']}/{info['tip']}, "
              f"{'curved' if info['curved'] else 'straight'}")
    except Exception as e:
        print(f"Error configuring trail: {e}")
        return

    # モディファイアの順序を調整
    sword_trail.order_after_armature(mesh_obj, mod)

    # トレイルアニメーションを設定
    print("Setting up trail animation...")
    ids = sword_trail._socket_ids(mod.node_group)

    # フレーム1: Trail OFF
    scene.frame_set(1)
    sword_trail._set(mod, ids, "Trail Active", False)
    path = f'modifiers["{mod.name}"].properties.inputs.{ids["Trail Active"]}.value'
    mesh_obj.keyframe_insert(path)

    # フレーム10: Trail ON
    scene.frame_set(10)
    sword_trail._set(mod, ids, "Trail Active", True)
    mesh_obj.keyframe_insert(path)

    # フレーム20: Trail OFF
    scene.frame_set(20)
    sword_trail._set(mod, ids, "Trail Active", False)
    mesh_obj.keyframe_insert(path)

    # インターポレーションをCONSTANTに設定
    sword_trail._make_constant(mesh_obj)

    # 保存
    output_blend = r"C:\Rust\kaken\assets\3d\sword.blend"
    bpy.ops.wm.save_as_mainfile(filepath=output_blend)
    print(f"Saved to {output_blend}")
    print("\n=== Setup Complete ===")
    print("Sword scale set to 1.0")
    print("Animation: frames 10-20 (rotation -60 to 90 degrees)")
    print("Trail: active frames 10-20")

if __name__ == "__main__":
    main()
