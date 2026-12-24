#!/usr/bin/env python3
"""Blenderでsword_trailのアニメーションを自動設定

使用方法:
    blender path/to/sword.blend --python this_script.py

内容:
    - フレーム1でTrail Active OFF
    - フレーム10でTrail Active ON（斬撃開始）
    - フレーム20でTrail Active OFF（斬撃終了）
"""

import bpy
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

    # トレイルモディファイアを取得
    mod = sword_trail._trail_modifier(mesh_obj)
    if mod is None:
        print("Error: No Sword Trail modifier found")
        return

    # シーン設定
    scene = bpy.context.scene
    scene.frame_start = 1
    scene.frame_end = 30
    scene.frame_set(1)

    # キーフレーム設定
    print("Setting up trail animation...")
    print("  Frame 1: Trail OFF")
    scene.frame_set(1)
    sword_trail._set(mod, sword_trail._socket_ids(mod.node_group), "Trail Active", False)
    mesh_obj.keyframe_insert(modifier=mod.name, data_path=f"[{sword_trail._socket_ids(mod.node_group)['Trail Active']}]")

    print("  Frame 10: Trail ON (slash start)")
    scene.frame_set(10)
    sword_trail._set(mod, sword_trail._socket_ids(mod.node_group), "Trail Active", True)
    mesh_obj.keyframe_insert(modifier=mod.name, data_path=f"[{sword_trail._socket_ids(mod.node_group)['Trail Active']}]")

    print("  Frame 20: Trail OFF (slash end)")
    scene.frame_set(20)
    sword_trail._set(mod, sword_trail._socket_ids(mod.node_group), "Trail Active", False)
    mesh_obj.keyframe_insert(modifier=mod.name, data_path=f"[{sword_trail._socket_ids(mod.node_group)['Trail Active']}]")

    # インターポレーションをCONSTANTに設定
    sword_trail._make_constant(mesh_obj)

    # 保存
    bpy.ops.wm.save_as_mainfile(filepath=r"C:\Rust\kaken\assets\3d\sword.blend")
    print("Saved with trail animation")
    print("\nNow open this file in Blender and press Space to play animation")
    print("You should see the trail appear between frames 10-20")

if __name__ == "__main__":
    main()
