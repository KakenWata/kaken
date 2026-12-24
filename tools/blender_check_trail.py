# Blender内のText Editorで実行 - トレイルの状態を確認

import bpy

# アクティブオブジェクトを取得
obj = bpy.context.active_object

if obj is None:
    print("No active object selected. Select the sword mesh first.")
else:
    print(f"Active object: {obj.name} (type: {obj.type})")

    # モディファイアを確認
    print(f"\nModifiers on {obj.name}:")
    for i, mod in enumerate(obj.modifiers):
        print(f"  {i}. {mod.name} (type: {mod.type})")
        if mod.type == 'NODES' and mod.node_group:
            print(f"     Node group: {mod.node_group.name}")

    # Sword Trailモディファイアを探す
    trail_mod = None
    for mod in obj.modifiers:
        if mod.type == 'NODES' and mod.node_group and 'Sword Trail' in mod.node_group.name:
            trail_mod = mod
            break

    if trail_mod:
        print(f"\n=== Sword Trail Modifier Found ===")
        print(f"Name: {trail_mod.name}")
        print(f"Node group: {trail_mod.node_group.name}")

        # 入力ソケットを確認
        ng = trail_mod.node_group
        print(f"\nInput sockets:")
        for socket in ng.interface.items_tree:
            if getattr(socket, "item_type", "") == "SOCKET" and socket.in_out == 'INPUT':
                try:
                    sid = socket.identifier
                    val = getattr(trail_mod.properties.inputs, sid).value
                    print(f"  {socket.name}: {val}")
                except:
                    try:
                        val = trail_mod[sid]
                        print(f"  {socket.name}: {val}")
                    except:
                        print(f"  {socket.name}: (unreadable)")

        # アニメーションデータを確認
        if obj.animation_data and obj.animation_data.action:
            print(f"\nAnimation curves:")
            for fc in obj.animation_data.action.fcurves:
                print(f"  Path: {fc.data_path}")
                print(f"  Keyframes: {len(fc.keyframe_points)}")
                for k in fc.keyframe_points:
                    print(f"    Frame {k.co.x}: {k.co.y}")
    else:
        print("\nNo Sword Trail modifier found. Need to add it first.")

    # 現在のフレーム
    print(f"\nCurrent frame: {bpy.context.scene.frame_current}")
    print(f"Frame range: {bpy.context.scene.frame_start} - {bpy.context.scene.frame_end}")
