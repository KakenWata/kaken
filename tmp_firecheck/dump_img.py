import bpy
for img in bpy.data.images:
    print('IMG', repr(img.name), 'filepath=', repr(img.filepath), 'packed=', img.packed_file is not None, 'has_data=', img.has_data, 'size=', img.size[:])
    if img.name == '炎' or 'honoo' in img.name.lower():
        try:
            img.filepath_raw = '//honoo.png'
            img.file_format = 'PNG'
            img.save()
            print('SAVED', img.filepath)
        except Exception as e:
            print('save err', e)
        # try unpack
        try:
            bpy.ops.file.unpack_all(method='WRITE_LOCAL')
            print('unpacked all')
        except Exception as e:
            print('unpack err', e)
