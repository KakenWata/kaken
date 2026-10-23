import bpy
from pathlib import Path

# __file__ が使えない環境（Blenderのテキストエディタなど）を考慮したパスのフォールバック
if "__file__" in globals():
    PROJECT_ROOT = Path(__file__).resolve().parents[2]
else:
    # Blenderファイル(.blend)の場所を基準にする場合（必要に応じて絶対パスに書き換えてください）
    PROJECT_ROOT = Path(bpy.data.filepath).parent.parent.parent if bpy.data.filepath else Path(r"C:\Rust\kaken") # 例としてのルート

INPUT_FILE = PROJECT_ROOT / "assets" / "3d" / "player" / "Siroinosotai.glb"

print(f"読み込み対象: {INPUT_FILE}")

if INPUT_FILE.exists():
    # 1. 念のためインポート前に選択を全解除
    bpy.ops.object.select_all(action='DESELECT')
    
    # 2. GLBファイルをインポート
    bpy.ops.import_scene.gltf(filepath=str(INPUT_FILE))
    
    # 3. 新しくインポートされたオブジェクト（選択状態のもの）からアーマチュア（リグ）を抽出
    rig_names = [obj.name for obj in bpy.context.selected_objects if obj.type == 'ARMATURE']
    
    # またはシーン全体のアーマチュアを対象にする場合
    # rig_names = [obj.name for obj in bpy.context.scene.objects if obj.type == 'ARMATURE']

    print("--- Siroinosotai.glb 内のリグ（アーマチュア）一覧 ---")
    if rig_names:
        for name in rig_names:
            print(f"・ {name}")
    else:
        print("(リグが見つかりませんでした)")
else:
    print(f"エラー: 指定されたファイルが存在しません -> {INPUT_FILE}")