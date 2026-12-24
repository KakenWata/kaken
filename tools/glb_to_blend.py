#!/usr/bin/env python3
"""GLBファイルをBlenderで開いて.blendとして保存

使用方法:
    blender -b --python this_script.py -- input.glb output.blend
"""

import sys
import bpy

def parse_args(argv):
    if len(argv) < 2:
        print("Usage: blender -b --python this_script.py -- input.glb output.blend")
        sys.exit(1)
    return {"input": argv[0], "output": argv[1]}

def main():
    args = parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])

    # 既存のデータをクリア
    bpy.ops.wm.read_homefile(use_empty=True)

    # GLBをインポート
    print(f"Importing {args['input']}...")
    bpy.ops.import_scene.gltf(filepath=args["input"])

    # インポートされたオブジェクトを確認
    print(f"Imported {len(bpy.data.objects)} objects")
    for obj in bpy.data.objects:
        if obj.type == 'MESH':
            print(f"  Mesh: {obj.name}")
        elif obj.type == 'ARMATURE':
            print(f"  Armature: {obj.name}")

    # .blendとして保存
    print(f"Saving to {args['output']}...")
    bpy.ops.wm.save_as_mainfile(filepath=args["output"])
    print("Done!")

if __name__ == "__main__":
    main()
