import json, struct, sys

path = sys.argv[1] if len(sys.argv) > 1 else r"assets/3d/map/mainMap.glb"
data = open(path, 'rb').read()
ln = struct.unpack('<I', data[12:16])[0]
js = json.loads(data[20:20+ln])
nodes = js['nodes']

def trs_mat(node):
    if 'matrix' in node:
        return node['matrix']
    t = node.get('translation',[0,0,0]); r = node.get('rotation',[0,0,0,1]); s = node.get('scale',[1,1,1])
    x,y,z,w = r
    R = [
        1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w),
        2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w),
        2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y),
    ]
    m = [0.0]*16
    for c in range(3):
        for r_ in range(3):
            m[c*4+r_] = R[c*3+r_]*s[c]
    m[3],m[7],m[11] = t
    m[15] = 1.0
    return m

def mat_mul(a,b):
    o=[0.0]*16
    for c in range(4):
        for r in range(4):
            o[c*4+r] = sum(a[k*4+r]*b[c*4+k] for k in range(4))
    return o

children = {}
is_child = set()
for i,n in enumerate(nodes):
    for c in n.get('children',[]):
        children.setdefault(i,[]).append(c)
        is_child.add(c)
roots = [i for i in range(len(nodes)) if i not in is_child]

world = {}
def walk(i, parent_m, chain):
    m = mat_mul(parent_m, trs_mat(nodes[i]))
    world[i] = (m, chain + [i])
    for c in children.get(i,[]):
        walk(c, m, chain + [i])
IDENT=[1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1]
for r in roots:
    walk(r, IDENT, [])

want = sys.argv[2].lower().split(',') if len(sys.argv)>2 else ['elevator','goal','arena','transport']
for i,n in enumerate(nodes):
    name = n.get('name','')
    if any(w in name.lower() for w in want):
        m,_ = world.get(i,(None,None))
        t = (m[12],m[13],m[14]) if m else (0,0,0)
        has_mesh = 'mesh' in n
        print(f"node[{i}] name={name!r} mesh={has_mesh} world_t=({t[0]:.2f},{t[1]:.2f},{t[2]:.2f}) children={len(n.get('children',[]))}")
