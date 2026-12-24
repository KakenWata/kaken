#!/usr/bin/env python3
"""剣の現在の状態をデバッグ"""

import bpy

print("=== Debugging Sword State ===")

# アクティブオブジェクトを取得
obj = bpy.context.active_object
if obj is None:
    print("No active object - trying to find mesh...")
    for o in bpy.data.objects:
        if o.type == 'MESH':
            obj = o
            bpy.context.view_layer.objects.active = obj
            obj.select_set(True)
            print(f"Selected: {obj.name}")
            break

if obj is None:
    print("ERROR: No mesh object found!")
else:
    print(f"Active object: {obj.name}")
    print(f"Type: {obj.type}")
    print(f"Location: {obj.location}")
    print(f"Rotation: {obj.rotation_euler}")
    print(f"Scale: {obj.scale}")

    # アニメーションデータを確認
    print(f"\nAnimation data:")
    if obj.animation_data:
        print(f"  Has animation_data: True")
        if obj.animation_data.action:
            print(f"  Action: {obj.animation_data.action.name}")
            print(f"  F-curves: {len(obj.animation_data.action.fcurves)}")
            for fc in obj.animation_data.action.fcurves:
                print(f"    Path: {fc.data_path}")
                print(f"    Keyframes: {len(fc.keyframe_points)}")
        else:
            print(f"  Action: None")
    else:
        print(f"  Has animation_data: False")

    # モディファイアを確認
    print(f"\nModifiers:")
    for i, mod in enumerate(obj.modifiers):
        print(f"  {i}. {mod.name} (type: {mod.type})")
        if mod.type == 'NODES' and mod.node_group:
            print(f"     Node group: {mod.node_group.name}")
            print(f"     Show viewport: {mod.show_viewport}")
            print(f"     Show render: {mod.show_render}")

    # シーン情報
    scene = bpy.context.scene
    print(f"\nScene:")
    print(f"  Current frame: {scene.frame_current}")
    print(f"  Frame range: {scene.frame_start} - {scene.frame_end}")

# 全オブジェクトのアニメーションを確認
print(f"\n=== All objects with animation ===")
for obj in bpy.data.objects:
    if obj.animation_data and obj.animation_data.action:
        print(f"{obj.name}: {len(obj.animation_data.action.fcurves)} f-curves")
