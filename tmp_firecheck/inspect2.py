import bpy, json
out = {}
for ob in bpy.data.objects:
    if ob.particle_systems:
        for ps in ob.particle_systems:
            st = ps.settings
            d = {}
            for attr in ['count','frame_start','frame_end','lifetime','lifetime_random',
                         'normal_factor','factor_random','particle_size','size_random',
                         'use_dynamic_size','use_particle_size','use_rotations',
                         'rotation_mode','angular_velocity_mode','angular_velocity_factor',
                         'use_rotation_instance','use_dynamic_rotation','collection_pick_random',
                         'emit_from','use_emit_random','use_self_effect','use_modifier_stack',
                         'parent_type','use_parent_particles','child_type','child_percent',
                         'render_type','show_unborn','show_guide_halo',
                         'use_absolute_rotation','use_from_emitter','drag_factor','brownian_factor']:
                if hasattr(st, attr):
                    try: d[attr] = getattr(st, attr)
                    except: pass
            for attr in ['effector_weights']:
                pass
            d['fields'] = []
            try:
                for f in st.field_weights:
                    d['fields'].append({'name': f.field.name if f.field else None,'weight':f.weight})
            except Exception as e:
                d['fields_err'] = str(e)
            # physics
            d['physics_type'] = st.physics_type if hasattr(st,'physics_type') else None
            # children?
            out[ob.name] = d
for ob in bpy.data.objects:
    if ob.field and ob.field.type:
        f = ob.field
        d = {'type': f.type}
        for attr in ['strength','flow','use_texture','falloff_type','use_max_distance','maximum_distance','seed','use_coordinates','coordinates_object']:
            if hasattr(f, attr):
                try:
                    v = getattr(f, attr)
                    if attr=='coordinates_object' and v: v = v.name
                    if attr=='falloff_type': v = str(v)
                    d[attr] = v
                except: pass
        # texture
        try:
            if f.texture and f.texture.image:
                d['tex_image'] = f.texture.image.name
                d['tex_has_data'] = f.texture.image.has_data
        except: pass
        # direction
        try:
            d['direction'] = list(f.direction)
        except: pass
        d['rotation'] = [round(x,3) for x in ob.rotation_euler]
        d['scale'] = [round(x,3) for x in ob.scale]
        out.setdefault('FIELDS',{})[ob.name] = d
# material node links detail
for m in bpy.data.materials:
    if m.name != 'マテリアル': continue
    nodes = {}
    for n in m.node_tree.nodes:
        ni = {'type': n.type}
        for attr in ['image','default_value']:
            if hasattr(n, attr):
                v = getattr(n, attr)
                if attr=='image' and v: ni['image'] = v.name
                if attr=='default_value' and not isinstance(v, (str,)):
                    ni[attr] = list(v) if hasattr(v,'__iter__') else v
        if n.type == 'VALTORGB':
            ni['ramp'] = [(e.position, list(e.color)) for e in n.color_ramp.elements]
            ni['interpolation'] = n.color_ramp.interpolation
        nodes[n.name] = ni
    links = [(l.from_node.name, l.from_socket.name, l.to_node.name, l.to_socket.name) for l in m.node_tree.links]
    out['MATERIAL_GRAPH'] = {'nodes': nodes, 'links': links}
print('JSONOUT'+json.dumps(out, ensure_ascii=False, default=str))
