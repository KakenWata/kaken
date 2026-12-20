import bpy
for ob in bpy.data.objects:
    print("OBJ", ob.name, ob.type)
    if ob.type == 'MESH':
        for ps in ob.particle_systems:
            st = ps.settings
            print("  PSYS", ps.name, "type", st.type if hasattr(st,'type') else '?',
                  "count", getattr(st,'count',None), "life", getattr(st,'lifetime',None),
                  "emit_from", getattr(st,'emit_from',None),
                  "render_type", getattr(st,'render_type',None),
                  "instance_object", getattr(st.instance_object,'name',None) if getattr(st,'instance_object',None) else None,
                  "use_emit_random", getattr(st,'use_emit_random',None),
                  "normal_factor", getattr(st,'normal_factor',None))
    # modifiers
    for md in ob.modifiers:
        print("  MOD", md.name, md.type)
