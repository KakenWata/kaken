import bpy, json
out = {}
for ob in bpy.data.objects:
    if ob.type == 'MESH':
        out[ob.name] = {'type':'MESH','hide_render':ob.hide_render}
    elif ob.type == 'EMPTY' or ob.type=='PLANE':
        pass
# particle systems
ps_out = []
for ob in bpy.data.objects:
    if ob.particle_systems:
        for ps in ob.particle_systems:
            st = ps.settings
            ps_out.append({
                'obj': ob.name,
                'count': st.count,
                'frame_start': st.frame_start,
                'frame_end': st.frame_end,
                'lifetime': st.lifetime,
                'lifetime_random': st.lifetime_random,
                'emit_from': st.emit_from,
                'use_emit_random': st.use_emit_random,
                'particle_size': st.particle_size,
                'size_random': st.size_random,
                'use_rotations': st.use_rotations,
                'rotation_mode': st.rotation_mode,
                'angular_velocity_mode': st.angular_velocity_mode,
                'render_type': st.render_type,
                'instance_object': (st.instance_object.name if getattr(st,'instance_object',None) else None),
                'use_instance_collection': getattr(st,'use_instance_collection',False),
                'instance_collection': (st.instance_collection.name if getattr(st,'instance_collection',None) else None),
                'use_dynamic_rotation': getattr(st,'use_dynamic_rotation',False),
                'effectors': [ef.name for ef in ps.effectors] if hasattr(ps,'effectors') else [],
            })
out['particle_systems'] = ps_out
# collections
out['collections'] = {c.name: [o.name for o in c.objects] for c in bpy.data.collections}
# force fields
ff = []
for ob in bpy.data.objects:
    if ob.field and ob.field.type:
        ff.append({'name':ob.name,'type':ob.field.type,'strength':ob.field.strength if hasattr(ob.field,'strength') else None})
out['fields'] = ff
# materials
mats = {}
for m in bpy.data.materials:
    nodes = []
    for n in m.node_tree.nodes if m.node_tree else []:
        info = {'type': n.type, 'name': n.name}
        if n.type=='TEX_IMAGE' and n.image:
            info['image'] = n.image.name
            info['has_data'] = n.image.has_data
            info['filepath'] = n.image.filepath
            info['packed'] = n.image.packed_file is not None
        if n.type=='BSDF_PRINCIPLED':
            for inp in ['Base Color','Emission Color','Emission Strength','Roughness','Alpha']:
                if inp in n.inputs:
                    info[inp] = n.inputs[inp].default_value if hasattr(n.inputs[inp],'default_value') else str(n.inputs[inp].links)
        if n.type=='VALTORGB':
            info['ramp'] = [(e.position, list(e.color)) for e in n.color_ramp.elements]
        nodes.append(info)
    mats[m.name] = nodes
out['materials'] = mats
# modifiers on honoo objects
mods = {}
for ob in bpy.data.objects:
    if ob.modifiers:
        mods[ob.name] = [{'type':m.type,'name':m.name,'show_viewport':m.show_viewport,'show_render':m.show_render,
                          'strength':getattr(m,'strength',None)} for m in ob.modifiers]
out['modifiers'] = mods
print('JSONOUT'+json.dumps(out, ensure_ascii=False, default=str))
