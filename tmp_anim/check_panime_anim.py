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
js,bd=glb(r"assets/3d/player/panime.glb")
names=[n.get('name') for n in js['nodes']]
print("animations:",[(a.get('name'),) for a in js['animations']])
ai=[i for i,n in enumerate(js['nodes']) if n.get('name')=='Armature'][0]
for anim in js['animations']:
    print("=== anim", anim.get('name'))
    for ch in anim['channels']:
        if ch['target']['node']==ai:
            vals=acc(js,bd,anim['samplers'][ch['sampler']]['output'])
            print(" Armature",ch['target']['path'],"n=",len(vals),"first=",[round(c,3) for c in vals[0]],"last=",[round(c,3) for c in vals[-1]])
