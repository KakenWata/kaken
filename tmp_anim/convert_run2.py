import bpy, sys
fbx = sys.argv[sys.argv.index("--")+1]
out = sys.argv[sys.argv.index("--")+2]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.fbx(filepath=fbx)
sc = bpy.context.scene
fr = []
for act in bpy.data.actions:
    for layer in act.layers:
        for strip in layer.strips:
            for cb in strip.channelbags:
                for fc in cb.fcurves:
                    if fc.keyframe_points:
                        fr.append((fc.keyframe_points[0].co[0], fc.keyframe_points[-1].co[0]))
if fr:
    lo=min(x[0] for x in fr); hi=max(x[1] for x in fr)
    print(f"FRAMES {lo}-{hi} dur={(hi-lo)/sc.render.fps:.2f}s fps={sc.render.fps}")
bpy.ops.export_scene.gltf(
    filepath=out, export_format='GLB', export_animations=True,
    export_animation_mode='ACTIVE_ACTIONS', export_yup=True,
    export_apply=False, export_extras=False,
)
print("EXPORTED", out)
