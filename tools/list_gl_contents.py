#!/usr/bin/env python3
"""GLBファイル内のメッシュ/オブジェクトを一覧表示"""

import sys
import bpy

if len(sys.argv) < 2:
    print("Usage: blender -b path/to/file.glb -P this_script.py -- glb_path")
    sys.exit(1)

# 引数を取得（-- の後ろ）
glb_path = None
for i, arg in enumerate(sys.argv):
    if arg == "--" and i + 1 < len(sys.argv):
        glb_path = sys.argv[i + 1]
        break

if not glb_path:
    print("Error: GLB path not provided after --")
    sys.exit(1)

# GLTFアドオンを有効化
bpy.ops.preferences.addon_enable(module="io_scene_gltf")

# 既存のデータをクリア
bpy.ops.wm.read_homefile(use_empty=True)

# GLBをインポート
if glb_path.lower().endswith('.glb') or glb_path.lower().endswith('.gltf'):
    bpy.ops.import_scene.gltf(filepath=glb_path)
elif glb_path.lower().endswith('.fbx'):
    bpy.ops.import_scene.fbx(filepath=glb_path)
else:
    print(f"Unsupported file format: {glb_path}")
    sys.exit(1)

# オブジェクトを一覧表示
print("\n=== Objects in GLB ===")
for obj in bpy.data.objects:
    if obj.type == 'MESH':
        print(f"Mesh: {obj.name}")
        print(f"  Vertices: {len(obj.data.vertices)}")
        print(f"  Parent: {obj.parent.name if obj.parent else 'None'}")
    elif obj.type == 'ARMATURE':
        print(f"Armature: {obj.name}")
    else:
        print(f"{obj.type}: {obj.name}")

print("\n=== Done ===")
