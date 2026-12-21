import sys, math
sys.path.insert(0,'tmp_anim')
import hand_anim as ha

def node_world(path, name, t):
    js,bd=ha.load(path); nodes=js['nodes']
    anim=js['animations'][0]
    dur=max(ha.accessor(js,bd,s['input'])[-1][0] for s in anim['samplers'])
    t=min(t,dur*0.999)
    overrides={}
    for ch in anim['channels']:
        ni=ch['target']['node']; pa=ch['target']['path']
        v=ha.sample_track(js,bd,anim['samplers'][ch['sampler']],t)
        overrides.setdefault(ni,{})[pa]=v
    def node_trs(i):
        n=nodes[i]; ov=overrides.get(i,{})
        if 'matrix' in n and not ov:
            m=n['matrix']; return [[m[0],m[4],m[8],m[12]],[m[1],m[5],m[9],m[13]],[m[2],m[6],m[10],m[14]],[m[3],m[7],m[11],m[15]]]
        tt=ov.get('translation',n.get('translation',[0,0,0]))
        r=ov.get('rotation',n.get('rotation',[0,0,0,1]))
        s=n.get('scale',[1,1,1])
        x,y,z,w=r
        R=[[1-2*(y*y+z*z),2*(x*y-z*w),2*(x*z+y*w)],[2*(x*y+z*w),1-2*(x*x+z*z),2*(y*z-x*w)],[2*(x*z-y*w),2*(y*z+x*w),1-2*(x*x+y*y)]]
        return [[R[i][j]*s[j] for j in range(3)]+[tt[i]] for i in range(3)]+[[0,0,0,1]]
    parent={}
    for i,n in enumerate(nodes):
        for c in n.get('children',[]): parent[c]=i
    idx=[i for i,n in enumerate(nodes) if n.get('name')==name][0]
    chain=[]; i=idx
    while i is not None: chain.append(i); i=parent.get(i)
    chain.reverse()
    M=[[1,0,0,0],[0,1,0,0],[0,0,1,0],[0,0,0,1]]
    for i in chain: M=ha.mul(M,node_trs(i))
    return [M[r][3] for r in range(3)]

if __name__=='__main__':
    p=sys.argv[1]
    names=sys.argv[2].split(',') if len(sys.argv)>2 else ['Hips','Head','Foot_L','Foot_R','Hand_L','Hand_R']
    for t in [i*0.2 for i in range(13)]:
        vals=[]
        for nm in names:
            p3=node_world(p,nm,t); vals.append(f"{nm}=({p3[0]:.2f},{p3[1]:.2f},{p3[2]:.2f})")
        print(f"t={t:.1f}", ' '.join(vals))
