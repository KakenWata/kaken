import json, struct
def glb(p):
    data=open(p,'rb').read(); ln=struct.unpack('<I',data[12:16])[0]
    js=json.loads(data[20:20+ln]); off=20+ln
    blen,_=struct.unpack('<II',data[off:off+8]); bd=data[off+8:off+8+blen]
    return js,bd
def acc(js,bd,idx):
    a=js['accessors'][idx]; bv=js['bufferViews'][a['bufferView']]
    s=bv.get('byteOffset',0)+a.get('byteOffset',0); nc={'SCALAR':1,'VEC3':3,'VEC4':4}[a['type']]
    return [struct.unpack_from('<'+'f'*nc,bd,s+i*nc*4) for i in range(a['count'])]
js,bd=glb(r"tmp_anim/glb_out/walk.glb")
names=[n.get('name') for n in js['nodes']]
ai=[i for i,n in enumerate(js['nodes']) if n.get('name')=='Armature'][0]
for ch in js['animations'][0]['channels']:
    if ch['target']['node']==ai and ch['target']['path']=='rotation':
        vals=acc(js,bd,js['animations'][0]['samplers'][ch['sampler']]['output'])
        times=[t[0] for t in acc(js,bd,js['animations'][0]['samplers'][ch['sampler']]['input'])]
        step=max(1,len(vals)//12)
        for i in range(0,len(vals),step):
            print(f"t={times[i]:.2f} quat={[round(c,3) for c in vals[i]]}")
