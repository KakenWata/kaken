import bpy
ob = bpy.data.objects["Icosphere"]
ps = ob.pparticle_systems[0] if hasattr(ob,'pparticle_systems') else ob.particle_systems[0]
st = ps.settings
attrs = ['count','lifetime','lifetime_random','emit_from','use_emit_random','frame_start','frame_end','normal_factor','factor_random','object_factor','random_factor','effector_weights','use_dynamic_rotation','rotation_mode','phase_factor','phase_min','phase_max','render_type','instance_object','use_collection_pick_random','use_collection_count','billboard_object','use_parent_particles','use_emit_from_part','use_strand_primitive','child_type','render_step','size','size_random','material_slot','color','texture','vertex_group_density','vertex_group_velocity','effector_weights']
for a in attrs:
    try: print(a, '=', getattr(st, a))
    except Exception as e: pass
print('--- collection ---')
try:
    col = st.instance_collection
    print('collection:', col.name if col else None)
    if col:
        for o in col.objects: print('  member:', o.name, o.type)
except Exception as e: print('no collection', e)
print('--- velocity ---')
for a in ['normal','object','radial','random','size','tan','damp','use_advanced_hair','hair_length']:
    try: print(a,'=',getattr(st,a))
    except Exception: pass
