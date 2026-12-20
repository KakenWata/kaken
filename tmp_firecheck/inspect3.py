import bpy, json
out={}
m = bpy.data.materials.get('マテリアル')
if m:
    for n in m.node_tree.nodes:
        ins={}
        for s in n.inputs:
            try:
                v = s.default_value
                ins[s.name] = list(v) if hasattr(v,'__iter__') and not isinstance(v,str) else v
            except: pass
        out[n.name]={'type':n.type,'inputs':ins}
# scene render settings
sc = bpy.context.scene
out['render']={'engine':sc.render.engine,'res':[sc.render.resolution_x,sc.render.resolution_y],
               'fps':sc.render.fps,'frame_end':sc.frame_end,'film_transparent':sc.render.film_transparent}
try:
    out['view_transform']=sc.view_settings.view_transform
    out['exposure']=sc.view_settings.exposure
except: pass
# Icosphere scale
for ob in bpy.data.objects:
    if ob.name=='Icosphere':
        out['Icosphere']={'scale':list(ob.scale),'dimensions':list(ob.dimensions),'location':list(ob.location)}
# honoo plane dims
for ob in bpy.data.objects:
    if ob.name.startswith('平面'):
        out[ob.name]={'dimensions':[round(x,3) for x in ob.dimensions],'scale':list(ob.scale)}
# wind field texture check via effector weights? particle effectors list
for ob in bpy.data.objects:
    if ob.particle_systems:
        ps = ob.particle_systems[0]
        out['effector_names']=[e.effector.name if hasattr(e,'effector') else str(e) for e in ps.effectors] if hasattr(ps,'effectors') else 'n/a'
print('JSONOUT'+json.dumps(out, ensure_ascii=False, default=str))
