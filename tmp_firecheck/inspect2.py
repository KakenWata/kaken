import bpy
sc = bpy.context.scene
print('fps', sc.render.fps, 'engine', sc.render.engine, 'res', sc.render.resolution_x, sc.render.resolution_y)
print('frame range', sc.frame_start, sc.frame_end)
# force fields / effectors
for ob in bpy.data.objects:
    if ob.field: print('FIELD', ob.name, ob.field.type if ob.field else '')
# particle details
ob = bpy.data.objects['Icosphere']
ps = ob.particle_systems[0]
st = ps.settings
for a in ['count','lifetime','frame_start','frame_end','size','size_random','render_type','billboard_object','use_billboard_lock','use_absolute_path','use_strand_render','strand_render_ref','strand_uvs','render_step','color_ramp']:
    try: print('ps',a,'=',getattr(st,a))
    except Exception as e: print('ps',a,'ERR')
try:
    print('use_rotation_instance', st.use_rotation_instance)
except: pass
# textures on planes' material
for name in ['マテリアル']:
    m = bpy.data.materials.get(name)
    if m and m.use_nodes:
        for n in m.node_tree.nodes:
            print('node', n.type, getattr(n,'image',None).name if getattr(n,'image',None) else '')
# wind object
w = bpy.data.objects.get('Wind')
print('wind type', w.type if w else None)
# displace modifiers texture
for o in bpy.data.objects:
    for md in o.modifiers:
        if md.type=='DISPLACE':
            print('displace', o.name, 'strength', md.strength, 'tex', md.texture.name if md.texture else None)
