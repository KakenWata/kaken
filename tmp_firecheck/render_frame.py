import bpy
from mathutils import Vector
sc = bpy.context.scene
# icosphere のワールド位置を確認
ico = bpy.data.objects.get('Icosphere')
print('ico loc', tuple(ico.matrix_world.translation) if ico else None)
target = ico.matrix_world.translation.copy() if ico else Vector((0,0,0))

cam_data = bpy.data.cameras.new('BakeCam')
cam = bpy.data.objects.new('BakeCam', cam_data)
sc.collection.objects.link(cam)
# 対象の少し前（-Y側）から見る
cam.location = target + Vector((3.0, -6.0, 1.5))
direction = target - cam.location
cam.rotation_euler = direction.to_track_quat('-Z', 'Y').to_euler()
sc.camera = cam

sc.render.engine = 'BLENDER_EEVEE'
sc.render.resolution_x = 640
sc.render.resolution_y = 640
sc.render.resolution_percentage = 100
sc.render.image_settings.file_format = 'PNG'
sc.frame_set(80)
sc.render.filepath = r'C:\Rust\kaken\tmp_firecheck\blend_f80.png'
bpy.ops.render.render(write_still=True)
print('RENDERED')
