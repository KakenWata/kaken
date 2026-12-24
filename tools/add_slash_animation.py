#!/usr/bin/env python3
"""剣に斬撃アニメーションを追加

使用方法:
    blender -b sword.blend -P this_script.py
"""

import bpy
import math

def main():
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

    # シーン設定
    scene = bpy.context.scene
    scene.frame_start = 1
    scene.frame_end = 30

    # 斬撃アニメーションを設定
    print("Setting up slash animation...")

    # フレーム1: 初期位置（剣を振り上げた状態）
    scene.frame_set(1)
    mesh_obj.rotation_euler = (math.radians(-45), 0, 0)  # 上に振り上げ
    mesh_obj.keyframe_insert(data_path="rotation_euler")

    # フレーム10: 斬撃開始位置
    scene.frame_set(10)
    mesh_obj.rotation_euler = (math.radians(-45), 0, 0)
    mesh_obj.keyframe_insert(data_path="rotation_euler")

    # フレーム15: 斬撃中間（水平に切り下ろす）
    scene.frame_set(15)
    mesh_obj.rotation_euler = (math.radians(45), 0, 0)  # 下に振り下ろす
    mesh_obj.keyframe_insert(data_path="rotation_euler")

    # フレーム20: 斬撃終了位置
    scene.frame_set(20)
    mesh_obj.rotation_euler = (math.radians(90), 0, 0)  # 完全に下まで
    mesh_obj.keyframe_insert(data_path="rotation_euler")

    # フレーム30: 元の位置に戻る
    scene.frame_set(30)
    mesh_obj.rotation_euler = (math.radians(-45), 0, 0)
    mesh_obj.keyframe_insert(data_path="rotation_euler")

    # 保存
    output_blend = r"C:\Rust\kaken\assets\3d\sword.blend"
    bpy.ops.wm.save_as_mainfile(filepath=output_blend)
    print(f"Saved to {output_blend}")
    print("\n=== Animation Setup Complete ===")
    print("Open in Blender and press Space to play")
    print("Sword will rotate up-down between frames 10-20")
    print("Trail should appear during the slash")

if __name__ == "__main__":
    main()
