import bpy, sys, os

# 被弾リアクション／死亡モーション用の FBX → GLB 変換（convert_all.py と同じ手順）。
SRC = r"C:\Rust\kaken\tmp_anim\GreatSwordPack"
OUT = r"C:\Rust\kaken\tmp_anim\glb_out"
os.makedirs(OUT, exist_ok=True)

MAP = {
    "hurt": "great sword impact (2).fbx",
    "death": "two handed sword death.fbx",
}

only = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else list(MAP)
for name in only:
    fbx = os.path.join(SRC, MAP[name])
    out = os.path.join(OUT, name + ".glb")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=fbx)
    bpy.ops.export_scene.gltf(
        filepath=out,
        export_format='GLB',
        export_animations=True,
        export_animation_mode='ACTIVE_ACTIONS',
        export_yup=True,
        export_apply=False,
        export_extras=False,
    )
    print("EXPORTED", name, "->", out, flush=True)
