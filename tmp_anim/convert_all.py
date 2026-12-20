import bpy, sys, os

# Mixamo FBX ソースは tmp_anim/fbx_src/ に隔離済み（assets/ は実行時アセットのみ）。
SRC = r"C:\Rust\kaken\tmp_anim\fbx_src"
OUT = r"C:\Rust\kaken\tmp_anim\glb_out"
os.makedirs(OUT, exist_ok=True)

MAP = {
    "idle": "Great Sword Idle_2.fbx",
    "walk": "Great Sword Walk.fbx",
    "sprint": "Sprint.fbx",
    "sprint_left": "Sprint Forward Left.fbx",
    "jog_diagonal": "Jog Forward Diagonal.fbx",
    "side_step": "Side Step.fbx",
    "jump": "Great Sword Jump.fbx",
    "roll": "Sprinting Forward Roll.fbx",
    "guard": "Great Sword Blocking.fbx",
    "cast": "Great Sword Casting.fbx",
}

only = sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else list(MAP)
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
