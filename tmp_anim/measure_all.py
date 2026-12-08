import json, struct, os, math
def glb(p):
    data=open(p,'rb').read(); ln=struct.unpack('<I',data[12:16])[0]
    js=json.loads(data[20:20+ln]); off=20+ln
    blen,_=struct.unpack('<II',data[off:off+8]); bd=data[off+8:off+8+blen]
    return js,bd
def acc(js,bd,idx):
    a=js['accessors'][idx]; bv=js['bufferViews'][a['bufferView']]
    s=bv.get('byteOffset',0)+a.get('byteOffset',0); nc={'SCALAR':1,'VEC3':3,'VEC4':4}[a['type']]
    return [struct.unpack_from('<'+'f'*nc,bd,s+i*nc*4) for i in range(a['count'])]
d=r"tmp_anim/glb_out"
for fn in sorted(os.listdir(d)):
    js,bd=glb(os.path.join(d,fn))
    names=[n.get('name') for n in js['nodes']]
    try: ai=[i for i,n in enumerate(js['nodes']) if n.get('name')=='Armature'][0]
    except: print(fn,"no Armature"); continue
    anim=js['animations'][0]
    dur=0
    for smp in anim['samplers']:
        t=acc(js,bd,smp['input']); dur=max(dur,t[-1][0])
    for ch in anim['channels']:
        if ch['target']['node']==ai and ch['target']['path']=='translation':
            sm=anim['samplers'][ch['sampler']]
            vals=acc(js,bd,sm['output'])
            first,last=vals[0],vals[-1]
            disp=math.dist((first[0],first[2]),(last[0],last[2]))
            # horizontal path length (sum of horizontal deltas, ignoring none)
            plen=0
            for a,b in zip(vals,vals[1:]):
                plen+=math.hypot(b[0]-a[0],b[2]-a[2])
            print(f"{fn}: dur={dur:.2f}s first={[round(c,2) for c in first]} last={[round(c,2) for c in last]} dispXZ={disp:.2f} pathLen={plen:.2f} speed(first-last)={disp/dur:.2f}m/s pathSpeed={plen/dur:.2f}m/s")
        if ch['target']['node']==ai and ch['target']['path']=='rotation':
            sm=anim['samplers'][ch['sampler']]
            vals=acc(js,bd,sm['output'])
            rng=[round(max(v[i] for v in vals)-min(v[i] for v in vals),3) for i in range(4)]
            print(f"   Armature rot range={rng}")
