import bpy, sys, os, json
d = sys.argv[sys.argv.index("--")+1]
for fn in sorted(os.listdir(d)):
    if not fn.lower().endswith(".fbx"): continue
    bpy.ops.wm.read_factory_settings(use_empty=True)
    try:
        bpy.ops.import_scene.fbx(filepath=os.path.join(d,fn))
        sc = bpy.context.scene
        # find action frame range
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
            print(f"{fn}: frames {lo:.0f}-{hi:.0f} dur={(hi-lo)/sc.render.fps:.2f}s fps={sc.render.fps}")
        else:
            print(f"{fn}: no keys")
    except Exception as e:
        print(f"{fn}: ERR {e}")
