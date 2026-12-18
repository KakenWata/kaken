import json, struct, sys, math

def load(path):
    data=open(path,'rb').read()
    clen,_=struct.unpack('<II',data[12:20])
    js=json.loads(data[20:20+clen])
    off=20+clen
    blen,_=struct.unpack('<II',data[off:off+8])
    return js, data[off+8:off+8+blen]

def accessor(js,bd,idx):
    a=js['accessors'][idx]; bv=js['bufferViews'][a['bufferView']]
    s=bv.get('byteOffset',0)+a.get('byteOffset',0)
    nc={'SCALAR':1,'VEC3':3,'VEC4':4,'MAT4':16}[a['type']]
    return [struct.unpack_from('<'+'f'*nc,bd,s+i*nc*4) for i in range(a['count'])]

def trs(n):
    if 'matrix' in n:
        m=n['matrix']
        return [[m[0],m[4],m[8],m[12]],[m[1],m[5],m[9],m[13]],[m[2],m[6],m[10],m[14]],[m[3],m[7],m[11],m[15]]]
    t=n.get('translation',[0,0,0]); r=n.get('rotation',[0,0,0,1]); s=n.get('scale',[1,1,1])
    x,y,z,w=r
    R=[[1-2*(y*y+z*z),2*(x*y-z*w),2*(x*z+y*w)],
       [2*(x*y+z*w),1-2*(x*x+z*z),2*(y*z-x*w)],
       [2*(x*z-y*w),2*(y*z+x*w),1-2*(x*x+y*y)]]
    return [[R[i][j]*s[j] for j in range(3)]+[t[i]] for i in range(3)]+[[0,0,0,1]]

def mul(A,B):
    return [[sum(A[i][k]*B[k][j] for k in range(4)) for j in range(4)] for i in range(4)]

def sample_track(js,bd,sampler,t):
    times=accessor(js,bd,sampler['input'])
    vals=accessor(js,bd,sampler['output'])
    if t<=times[0][0]: return vals[0]
    if t>=times[-1][0]: return vals[-1]
    for i in range(1,len(times)):
        if times[i][0]>=t:
            t0,t1=times[i-1][0],times[i][0]
            f=(t-t0)/(t1-t0) if t1>t0 else 0
            a,b=vals[i-1],vals[i]
            if len(a)==4:  # quat slerp-ish (nlerp ok)
                d=sum(a[k]*b[k] for k in range(4))
                if d<0: b=[-x for x in b]; d=-d
                return [a[k]+(b[k]-a[k])*f for k in range(4)]
            return [a[k]+(b[k]-a[k])*f for k in range(len(a))]
    return vals[-1]

def hand_world(anim_path, t):
    js,bd=load(anim_path)
    nodes=js['nodes']
    anim=js['animations'][0]
    dur=max(accessor(js,bd,s['input'])[-1][0] for s in anim['samplers'])
    t=min(t,dur*0.999)
    # build per-node animated TRS overrides
    overrides={}
    for ch in anim['channels']:
        ni=ch['target']['node']; path=ch['target']['path']
        v=sample_track(js,bd,anim['samplers'][ch['sampler']],t)
        overrides.setdefault(ni,{})[path]=v
    def node_trs(i):
        n=nodes[i]
        ov=overrides.get(i,{})
        if 'matrix' in n and not ov: 
            m=n['matrix']; return [[m[0],m[4],m[8],m[12]],[m[1],m[5],m[9],m[13]],[m[2],m[6],m[10],m[14]],[m[3],m[7],m[11],m[15]]]
        t=ov.get('translation',n.get('translation',[0,0,0]))
        r=ov.get('rotation',n.get('rotation',[0,0,0,1]))
        s=n.get('scale',[1,1,1])
        x,y,z,w=r
        R=[[1-2*(y*y+z*z),2*(x*y-z*w),2*(x*z+y*w)],
           [2*(x*y+z*w),1-2*(x*x+z*z),2*(y*z-x*w)],
           [2*(x*z-y*w),2*(y*z+x*w),1-2*(x*x+y*y)]]
        return [[R[i][j]*s[j] for j in range(3)]+[t[i]] for i in range(3)]+[[0,0,0,1]]
    parent={}
    for i,n in enumerate(nodes):
        for c in n.get('children',[]): parent[c]=i
    idx=[i for i,n in enumerate(nodes) if n.get('name')=='Hand_R'][0]
    chain=[]; i=idx
    while i is not None:
        chain.append(i); i=parent.get(i)
    chain.reverse()
    M=[[1,0,0,0],[0,1,0,0],[0,0,1,0],[0,0,0,1]]
    for i in chain: M=mul(M,node_trs(i))
    return M, dur

def analyze(path,t=1.0):
    M,dur=hand_world(path,t)
    Rh=[[M[i][j] for j in range(3)] for i in range(3)]
    print(path.split('/')[-1],'t=%.2f/%.2f'%(t,dur),'hand T=',[round(M[r][3],2) for r in range(3)])
    for lbl,v in [('X',(1,0,0)),('Y',(0,1,0)),('Z',(0,0,1)),('-X',(-1,0,0)),('-Y',(0,-1,0)),('-Z',(0,0,-1))]:
        w=[sum(Rh[r][c]*v[c] for c in range(3)) for r in range(3)]
        print('   local',lbl,'-> scene',[round(x,2) for x in w])
    return Rh

if __name__=='__main__':
    analyze(sys.argv[1], float(sys.argv[2]) if len(sys.argv)>2 else 1.0)

def analyze2(path,t=1.0):
    M,dur=hand_world(path,t)
    # normalize columns to remove scale
    cols=[]
    for c in range(3):
        v=[M[r][c] for r in range(3)]
        l=math.sqrt(sum(x*x for x in v)) or 1
        cols.append([x/l for x in v])
    Rh=[[cols[c][r] for c in range(3)] for r in range(3)]
    print(path.replace(chr(92),'/').split('/')[-1],'t=%.2f'%t,'hand T=',[round(M[r][3],2) for r in range(3)])
    for lbl,v in [('X',(1,0,0)),('Y',(0,1,0)),('Z',(0,0,1)),('-X',(-1,0,0)),('-Y',(0,-1,0)),('-Z',(0,0,-1))]:
        w=[sum(Rh[r][c]*v[c] for c in range(3)) for r in range(3)]
        print('   local',lbl,'-> scene',[round(x,2) for x in w])
    return Rh
