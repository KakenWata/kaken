import bpy, sys
fbx = sys.argv[sys.argv.index("--")+1]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.fbx(filepath=fbx)
print("=== OBJECTS ===")
for o in bpy.data.objects:
    print("OBJ", o.type, o.name)
arm = next((o for o in bpy.data.objects if o.type=='ARMATURE'), None)
if arm:
    print("=== BONES (first 15) ===")
    for b in list(arm.data.bones)[:15]:
        print("BONE", b.name)
    print("total bones:", len(arm.data.bones))
    ad = arm.animation_data
    print("armature action:", ad.action.name if ad and ad.action else None)
print("=== ACTIONS ===")
for act in bpy.data.actions:
    print("ACTION", act.name)
    try:
        for layer in act.layers:
            for strip in layer.strips:
                for cb in strip.channelbags:
                    paths = {}
                    for fc in cb.fcurves:
                        paths[fc.data_path] = paths.get(fc.data_path,0)+1
                    for k,v in sorted(paths.items()):
                        print("  ", k, v)
    except Exception as e:
        print("  ERR", e)
