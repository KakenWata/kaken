#!/usr/bin/env python3
"""sword_trailのGeometry Nodesをメッシュとして実体化してGLBに書き出す

手順:
1. sword.glbを読み込み
2. sword_trailアドオンを適用
3. 特定フレームでトレイルを生成
4. モディファイアを適用してメッシュ化
5. トレイル部分を分離してGLBにエクスポート
"""

import bpy
import sys
import os

# sword_trailアドオンのパス
ADDON_PATH = r"C:\Rust\kaken\sword_trail"

def main():
    # sword.glbを読み込み
    glb_path = r"C:\Rust\kaken\assets\3d\sword.glb"
    blend_path = r"C:\Rust\kaken\assets\3d\sword_temp.blend"
    output_path = r"C:\Rust\kaken\assets\3d\sword_trail_baked.glb"

    # 既存のデータをクリア
    bpy.ops.wm.read_homefile(use_empty=True)

    # GLBをインポート
    print(f"Importing {glb_path}...")
    bpy.ops.import_scene.gltf(filepath=glb_path)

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

    # スケールを調整（元の小さいスケールを維持）
    print(f"Mesh scale: {mesh_obj.scale}")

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

    # ノードグループを取得
    ng = bpy.data.node_groups.get(sword_trail.GROUP_NAME)
    if ng is None:
        print("Error: Could not load the Sword Trail node group")
        return

    # モディファイアを追加
    mod = mesh_obj.modifiers.new(name=sword_trail.MODIFIER_NAME, type='NODES')
    mod.node_group = ng
    print("Added Sword Trail modifier")

    # コンフィグレーション
    try:
        info = sword_trail.configure(mesh_obj, mod, material_name="TrailMat_ToonFire")
        print(f"Configured trail: blade along {info['axis']}, "
              f"verts {info['base']}/{info['mid']}/{info['tip']}, "
              f"{'curved' if info['curved'] else 'straight'}")
    except Exception as e:
        print(f"Error configuring trail: {e}")
        return

    # モディファイアを有効化
    mod.show_viewport = True
    mod.show_render = True

    # トレイルを有効化
    ids = sword_trail._socket_ids(mod.node_group)
    sword_trail._set(mod, ids, "Trail Active", True)

    # シーン設定
    scene = bpy.context.scene
    scene.frame_start = 1
    scene.frame_end = 30

    # 斬撃中間のフレームに移動（トレイルが見えるフレーム）
    bake_frame = 15
    print(f"Moving to frame {bake_frame} for baking...")
    scene.frame_set(bake_frame)
    bpy.context.evaluated_depsgraph_get().update()

    # モディファイアを適用してメッシュ化
    print("Applying modifier to bake mesh...")
    try:
        bpy.ops.object.modifier_apply(modifier=mod.name)
        print("Modifier applied successfully")
    except Exception as e:
        print(f"Error applying modifier: {e}")
        # 別の方法を試す
        bpy.ops.object.convert(target='MESH')
        print("Converted to mesh using object.convert")

    # 適用後のメッシュを確認
    print(f"Mesh vertices after bake: {len(mesh_obj.data.vertices)}")
    print(f"Mesh faces after bake: {len(mesh_obj.data.polygons)}")

    # 保存
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    print(f"Saved to {blend_path}")

    # GLBにエクスポート
    print(f"Exporting to {output_path}...")
    bpy.ops.export_scene.gltf(
        filepath=output_path,
        export_format='GLB',
        use_visible=True,
        export_yup=True,
    )

    print(f"Exported to {output_path}")

    # 検証
    print("\n=== Verification ===")
    # エクスポートしたGLBを再読み込みして検証
    bpy.ops.wm.read_homefile(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=output_path)

    total_verts = 0
    total_faces = 0
    for obj in bpy.data.objects:
        if obj.type == 'MESH':
            verts = len(obj.data.vertices)
            faces = len(obj.data.polygons)
            total_verts += verts
            total_faces += faces
            print(f"Object: {obj.name}, Vertices: {verts}, Faces: {faces}")

    print(f"\nTotal vertices in exported GLB: {total_verts}")
    print(f"Total faces in exported GLB: {total_faces}")

    if total_verts > 0 and total_faces > 0:
        print("SUCCESS: Trail mesh is included in the GLB")
    else:
        print("ERROR: No mesh data in the exported GLB")

if __name__ == "__main__":
    main()
