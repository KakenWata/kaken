import json, struct, sys, os
def glb(p):
    data=open(p,'rb').read(); ln=struct.unpack('<I',data[12:16])[0]
    js=json.loads(data[20:20+ln]); off=20+ln
    blen,btype=struct.unpack('<II',data[off:off+8]); bd=data[off+8:off+8+blen]
    return js,bd
def acc(js,bd,idx):
    a=js['accessors'][idx]; bv=js['bufferViews'][a['bufferView']]
    s=bv.get('byteOffset',0)+a.get('byteOffset',0); nc={'SCALAR':1,'VEC3':3,'VEC4':4}[a['type']]
    fmt={5126:'f'}[a['componentType']]; out=[]
    for i in range(a['count']):
        out.append(struct.unpack_from('<'+fmt*nc,bd,s+i*nc*4))
    return out
js,bd=glb(r"tmp_anim/glb_out/walk.glb")
pj,_=glb(r"assets/3d/player/panime.glb")
pnames=[n.get('name') for n in pj['nodes']]
prest={n.get('name'):n.get('translation',[0,0,0]) for n in pj['nodes']}
names=[n.get('name') for n in js['nodes']]
anim=js['animations'][0]
import collections
stats=collections.defaultdict(list)
for ch in anim['channels']:
    if ch['target']['path']!='translation': continue
    nm=names[ch['target']['node']]
    s=anim['samplers'][ch['sampler']]
    vals=acc(js,bd,s['output'])
    # range of each component
    rng=[max(v[i] for v in vals)-min(v[i] for v in vals) for i in range(3)]
    first=vals[0]; pr=prest.get(nm)
    diff = None if pr is None else max(abs(first[i]-pr[i]) for i in range(3))
    stats[nm]=(rng,diff,first,pr)
for nm in ['Hips','Spine','Chest','UpperArm_L','LowerArm_L','Hand_L','UpperLeg_L','Head','Armature']:
    if nm in stats:
        rng,diff,first,pr=stats[nm]
        print(f"{nm}: range={[round(r,4) for r in rng]} first={[round(c,4) for c in first]} panime_rest={[round(c,4) for c in pr] if pr else None} diff={round(diff,4) if diff is not None else 'N/A'}")
# how many bones have non-constant translation (range>0.001)?
nz=[nm for nm,(rng,_,_,_) in stats.items() if max(rng)>0.001]
print("bones with moving translation:", nz)
