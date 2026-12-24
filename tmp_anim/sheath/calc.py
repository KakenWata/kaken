import numpy as np, struct, json

def quat_to_mat(q):
    x,y,z,w = q
    return np.array([
        [1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)],
        [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)],
        [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)],
    ])

def trs(t, q, s=(1,1,1)):
    m = np.eye(4)
    m[:3,:3] = quat_to_mat(q) * np.array(s)
    m[:3,3] = t
    return m

d=open('assets/3d/player/panime.glb','rb').read()
jl=struct.unpack('<I',d[12:16])[0]
g=json.loads(d[20:20+jl])
nodes=g['nodes']
name2idx={n.get('name'):i for i,n in enumerate(nodes)}
pmap={}
for i,n in enumerate(nodes):
    for c in n.get('children',[]): pmap[c]=i

def local(i):
    n=nodes[i]
    return trs(n.get('translation',[0,0,0]), n.get('rotation',[0,0,0,1]), n.get('scale',[1,1,1]))

def world_rel_armature(idx):
    path=[]; cur=idx
    while cur!=61:
        path.append(cur); cur=pmap[cur]
    m=np.eye(4)
    for i in path[::-1]: m=m@local(i)
    return m

for name in ['Hips','Spine','Chest','Neck','Head','Shoulder_L','Shoulder_R','Hand_L','Hand_R','Foot_L','Foot_R','Toe_L','Toe_R','UpperLeg_L','UpperLeg_R','LowerArm_R']:
    idx=name2idx[name]
    w=world_rel_armature(idx)
    print(f'{name:12s} rel_arm pos={np.round(w[:3,3],3)}')
