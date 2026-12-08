import json, struct, sys, os
def glb(p):
    data=open(p,'rb').read(); ln=struct.unpack('<I',data[12:16])[0]
    js=json.loads(data[20:20+ln]); off=20+ln
    blen,_=struct.unpack('<II',data[off:off+8]); bd=data[off+8:off+8+blen]
    return js,bd
def acc(js,bd,idx):
    a=js['accessors'][idx]; bv=js['bufferViews'][a['bufferView']]
    s=bv.get('byteOffset',0)+a.get('byteOffset',0); nc={'SCALAR':1,'VEC3':3,'VEC4':4}[a['type']]
    return [struct.unpack_from('<'+'f'*nc,bd,s+i*nc*4) for i in range(a['count'])]
for fn in ['roll.glb','jump.glb','walk.glb','sprint.glb']:
    js,bd=glb(os.path.join(r"tmp_anim/glb_out",fn))
    names=[n.get('name') for n in js['nodes']]
    anim=js['animations'][0]
    print("===",fn)
    for target in ['Armature','Hips','Spine','Chest']:
        idx=[i for i,n in enumerate(js['nodes']) if n.get('name')==target]
        if not idx: continue
        idx=idx[0]
        for ch in anim['channels']:
            if ch['target']['node']==idx and ch['target']['path']=='rotation':
                vals=acc(js,bd,anim['samplers'][ch['sampler']]['output'])
                # angular range approx: max angle between any two quats -> use y component range as proxy + w
                rng=[round(max(v[i] for v in vals)-min(v[i] for v in vals),3) for i in range(4)]
                print(f"  {target} rot range={rng}")
