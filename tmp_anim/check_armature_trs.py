import json, struct, sys
def glb(p):
    data=open(p,'rb').read(); ln=struct.unpack('<I',data[12:16])[0]
    js=json.loads(data[20:20+ln]); off=20+ln
    blen,_=struct.unpack('<II',data[off:off+8]); bd=data[off+8:off+8+blen]
    return js,bd
def acc(js,bd,idx):
    a=js['accessors'][idx]; bv=js['bufferViews'][a['bufferView']]
    s=bv.get('byteOffset',0)+a.get('byteOffset',0); nc={'SCALAR':1,'VEC3':3,'VEC4':4}[a['type']]
    out=[]
    for i in range(a['count']):
        out.append(struct.unpack_from('<'+'f'*nc,bd,s+i*nc*4))
    return out
js,bd=glb(r"tmp_anim/glb_out/walk.glb")
names=[n.get('name') for n in js['nodes']]
from collections import Counter
paths=Counter()
arm_idx=[i for i,n in enumerate(js['nodes']) if n.get('name')=='Armature'][0]
for ch in js['animations'][0]['channels']:
    node=ch['target']['node']; path=ch['target']['path']
    paths[path]+=1
    if node==arm_idx:
        s=js['animations'][0]['samplers'][ch['sampler']]
        vals=acc(js,bd,s['output'])
        rng=[round(max(v[i] for v in vals)-min(v[i] for v in vals),4) for i in range(len(vals[0]))]
        print("Armature",path,"first=",[round(c,4) for c in vals[0]],"range=",rng)
print("channel path counts:",dict(paths))
# old glb: which nodes had channels
js2,_=glb(r"assets/3d/player/animations/converted/walk.glb")
n2=[n.get('name') for n in js2['nodes']]
oldnodes=set()
for ch in js2['animations'][0]['channels']:
    oldnodes.add((n2[ch['target']['node']],ch['target']['path']))
print("old channel nodes sample:",sorted(oldnodes)[:10],"total",len(oldnodes))
print("Armature in old channels?", [x for x in oldnodes if x[0]=='Armature'])
