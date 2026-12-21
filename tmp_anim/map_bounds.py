import json, struct, sys
from collections import deque

path = sys.argv[1] if len(sys.argv) > 1 else r"assets/3d/map/mainMap.glb"
data = open(path, 'rb').read()
ln = struct.unpack('<I', data[12:16])[0]
js = json.loads(data[20:20+ln])
bin_start = 20 + ln + 8

def read_accessor(idx):
    acc = js['accessors'][idx]
    bv = js['bufferViews'][acc['bufferView']]
    off = bin_start + bv.get('byteOffset', 0) + acc.get('byteOffset', 0)
    n = acc['count']
    t = acc['type']
    ncomp = {'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4,'MAT4':16}[t]
    fmt = {5126:'f',5123:'H',5125:'I',5121:'B'}[acc['componentType']]
    size = struct.calcsize(fmt)
    stride = bv.get('byteStride') or ncomp*size
    out = []
    for i in range(n):
        o = off + i*stride
        out.append(struct.unpack_from('<'+fmt*ncomp, data, o))
    return out

nodes = js['nodes']
# world transform per node (TRS, ignoring matrix for simplicity but handle both)
world = [None]*len(nodes)
order = []
def trs_mat(node):
    if 'matrix' in node:
        return node['matrix']  # column-major 16
    t = node.get('translation',[0,0,0]); r = node.get('rotation',[0,0,0,1]); s = node.get('scale',[1,1,1])
    x,y,z,w = r
    # quaternion to 3x3
    R = [
        1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w),
        2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w),
        2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y),
    ]
    # build 4x4 column-major
    m = [0.0]*16
    for c in range(3):
        for r_ in range(3):
            m[c*4+r_] = R[c*3+r_]*s[c]
    m[3],m[7],m[11] = t
    m[15] = 1.0
    return m

def mat_mul(a,b):
    # column-major a*b
    o=[0.0]*16
    for c in range(4):
        for r in range(4):
            o[c*4+r] = sum(a[k*4+r]*b[c*4+k] for k in range(4))
    return o

def mat_point(m,p):
    x,y,z = p
    return (
        m[0]*x+m[4]*y+m[8]*z+m[12],
        m[1]*x+m[5]*y+m[9]*z+m[13],
        m[2]*x+m[6]*y+m[10]*z+m[14],
    )

# traverse hierarchy
children = {}
roots = []
for i,n in enumerate(nodes):
    for c in n.get('children',[]):
        children.setdefault(i,[]).append(c)
    if 'matrix' not in n and 'translation' not in n and 'rotation' not in n and 'scale' not in n and 'mesh' not in n and 'skin' not in n:
        pass
# find roots: nodes not referenced as child
is_child = set()
for k,v in children.items():
    is_child.update(v)
roots = [i for i in range(len(nodes)) if i not in is_child]

def walk(i, parent_m):
    m = mat_mul(parent_m, trs_mat(nodes[i]))
    world[i] = m
    order.append(i)
    for c in children.get(i,[]):
        walk(c, m)
IDENT=[1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1]
for r in roots:
    walk(r, IDENT)
for i in range(len(nodes)):
    if world[i] is None:
        world[i] = trs_mat(nodes[i])

# gather per-node-name bounds for mesh nodes
def nodename(i):
    return nodes[i].get('name','')

results = {}
for i,n in enumerate(nodes):
    if 'mesh' not in n: continue
    name = nodename(i)
    mesh = js['meshes'][n['mesh']]
    mn=[1e30]*3; mx=[-1e30]*3; cnt=0
    for prim in mesh['primitives']:
        if 'POSITION' not in prim['attributes']: continue
        pos = read_accessor(prim['attributes']['POSITION'])
        for p in pos:
            w = mat_point(world[i], p)
            for k in range(3):
                mn[k]=min(mn[k],w[k]); mx[k]=max(mx[k],w[k])
            cnt+=1
    if cnt:
        results.setdefault(name, [mn,mx,0])
        results[name][2]+=cnt

for name,(mn,mx,c) in sorted(results.items()):
    if any(k in name.lower() for k in ['arena','elevator','goal','landscape','geometry','dirt','平面','円柱','ground','island']):
        print(f"{name}: n={c} min=({mn[0]:.2f},{mn[1]:.2f},{mn[2]:.2f}) max=({mx[0]:.2f},{mx[1]:.2f},{mx[2]:.2f})")
print("---all names---")
for name in sorted(results): print(name)
