import bpy
# plane vert/face counts
for o in bpy.data.objects:
    if o.type=='MESH':
        print('MESH', o.name, 'verts', len(o.data.vertices), 'faces', len(o.data.polygons), 'dims', tuple(round(d,3) for d in o.dimensions))
# icosphere
ob=bpy.data.objects['Icosphere']
print('icosphere dims', tuple(round(d,3) for d in ob.dimensions), 'scale', tuple(ob.scale))
# particle system evaluated count at a mid frame
bpy.context.scene.frame_set(100)
dg = bpy.context.evaluated_depsgraph_get()
ps = ob.particle_systems[0]
# count alive particles via particle_system evaluated
try:
    eps = ob.evaluated_get(dg).particle_systems[0]
    print('alive particles at f100:', eps.particles.__len__())
except Exception as e:
    print('ps eval err', e)
