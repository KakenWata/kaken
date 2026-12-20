import bpy
for img in bpy.data.images:
    print('IMG', img.name, img.filepath, img.size[:], 'packed', img.packed_file is not None)
# emission/ramp details of マテリアル
m = bpy.data.materials.get('マテリアル')
if m and m.use_nodes:
    for n in m.node_tree.nodes:
        print('NODE', n.name, n.type, n.bl_idname)
        if n.type=='VALTORGB':
            cr = n.color_ramp
            print('  ramp elems', [(e.position, tuple(round(c,2) for c in e.color)) for e in cr.elements])
        if n.type=='EMISSION':
            print('  strength', n.inputs['Strength'].default_value, 'color', tuple(n.inputs['Color'].default_value))
# particle velocity/effector summary
st = bpy.data.objects['Ircosphere' if False else 'Icosphere'].particle_systems[0].settings
print('normal', st.normal_factor if hasattr(st,'normal_factor') else '?')
for a in ['object','radial','random','size','tan','damp','effector_weights']:
    try: print('vel', a, getattr(st,a))
    except Exception as e: print('vel',a,'ERR',e)
