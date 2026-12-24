#!/usr/bin/env python3
"""CLIでBlenderのsword_trailアドオンを使って剣にトレイルを追加

使用方法:
    blender -b path/to/sword.blend -P this_script.py -- sword.blend output.glb [material_name]

手順:
    1. sword.glbをBlenderで開いてsword.blendとして保存
    2. このスクリプトを実行してトレイルを追加
    3. 出力されたGLBをBevyで使用
"""

import sys
import os
import bpy

# sword_trailアドオンのパス
ADDON_PATH = r"C:\Rust\kaken\sword_trail"

def parse_args(argv):
    """コマンドライン引数を解析"""
    if len(argv) < 2:
        print("Usage: blender -b input.blend -P this_script.py -- input.blend output.glb [material_name]")
        print("Materials: TrailMat_ToonFire, TrailMat_EnergyBlue, TrailMat_PlasmaFlame")
        sys.exit(1)
    return {
        "input": argv[0],
        "output": argv[1],
        "material": argv[2] if len(argv) > 2 else "TrailMat_ToonFire"
    }

def main():
    args = parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])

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
        print("Error: No mesh object found in the file")
        sys.exit(1)

    # アクティブオブジェクトに設定
    bpy.context.view_layer.objects.active = mesh_obj
    mesh_obj.select_set(True)

    # ノードグループを取得
    ng = bpy.data.node_groups.get(sword_trail.GROUP_NAME)
    if ng is None:
        print("Error: Could not load the Sword Trail node group")
        sys.exit(1)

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
        info = sword_trail.configure(mesh_obj, mod, material_name=args["material"])
        print(f"Configured trail: blade along {info['axis']}, "
              f"verts {info['base']}/{info['mid']}/{info['tip']}, "
              f"{'curved' if info['curved'] else 'straight'}")
    except Exception as e:
        print(f"Error configuring trail: {e}")
        sys.exit(1)

    # モディファイアの順序を調整（Armatureの後ろに）
    sword_trail.order_after_armature(mesh_obj, mod)

    # シーンをエクスポート
    output_path = args["output"]
    print(f"Exporting to {output_path}...")

    # エクスポート設定
    bpy.ops.export_scene.gltf(
        filepath=output_path,
        export_format='GLB',
        use_visible=True,
        export_yup=True,
    )

    print(f"Successfully exported to {output_path}")

if __name__ == "__main__":
    main()
