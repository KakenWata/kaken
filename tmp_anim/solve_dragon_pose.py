import json, struct, sys
import numpy as np

P = 'assets/3d/dragon/dragon.glb'
data = open(P, 'rb').read()
ln = struct.unpack('<I', data[12:16])[0]
js = json.loads(data[20:20+ln])
nodes = js['nodes']

parents = {}
for i, n in enumerate(nodes):
    for c in n.get('children', []):
        parents[c] = i

def qmat(q):
    x, y, z, w = q
    return np.array([
        [1-2*(y*y+z*z), 2*(x*y-z*w),   2*(x*z+y*w)],
        [2*(x*y+z*w),   1-2*(x*x+z*z), 2*(y*z-x*w)],
        [2*(x*z-y*w),   2*(y*z+x*w),   1-2*(x*x+y*y)]])

def local_trs(i):
    n = nodes[i]
    t = np.array(n.get('translation', [0, 0, 0]), float)
    r = np.array(n.get('rotation', [0, 0, 0, 1]), float)
    s = np.array(n.get('scale', [1, 1, 1]), float)
    return t, r, s

# FK: returns world rot (3x3) and world pos for each node.
# deltas: dict node_index -> quat (x,y,z,w) applied as R' = R * D
def fk(deltas):
    wrot = {}
    wpos = {}
    wscale = {}
    def comp(i):
        if i in wrot:
            return
        t, r, s = local_trs(i)
        R = qmat(r)
        if i in deltas:
            R = R @ qmat(deltas[i])
        if i in parents:
            comp(parents[i])
            pr, ppos, ps = wrot[parents[i]], wpos[parents[i]], wscale[parents[i]]
            # world = parent * local ; rotation: pr @ (R * diag(s)) ; pos: ppos + pr @ (ps * t)
            wrot[i] = pr @ R
            wpos[i] = ppos + pr @ (ps * t)
            wscale[i] = ps * s
        else:
            wrot[i] = R
            wpos[i] = t.copy()
            wscale[i] = s.copy()
    for i in range(len(nodes)):
        comp(i)
    return wrot, wpos, wscale

def minrot(a, b):
    """quat (x,y,z,w) rotating unit vector a to unit vector b."""
    a = a / np.linalg.norm(a); b = b / np.linalg.norm(b)
    v = np.cross(a, b); d = float(np.dot(a, b))
    if d < -0.999999:
        # 180 deg: pick any perpendicular axis
        axis = np.cross(a, [1, 0, 0])
        if np.linalg.norm(axis) < 1e-6:
            axis = np.cross(a, [0, 1, 0])
        axis /= np.linalg.norm(axis)
        return np.array([axis[0], axis[1], axis[2], 0.0])
    q = np.array([v[0], v[1], v[2], 1.0 + d])
    return q / np.linalg.norm(q)

def qmul(a, b):
    ax, ay, az, aw = a; bx, by, bz, bw = b
    return np.array([
        aw*bx + ax*bw + ay*bz - az*by,
        aw*by - ax*bz + ay*bw + az*bx,
        aw*bz + ax*by - ay*bx + az*bw,
        aw*bw - ax*bx - ay*by - az*bz])

def qinv(q):
    return np.array([-q[0], -q[1], -q[2], q[3]])

def qrot(q, v):
    # rotate vector v by quat q (x,y,z,w)
    x, y, z, w = q
    R = np.array([
        [1-2*(y*y+z*z), 2*(x*y-z*w),   2*(x*z+y*w)],
        [2*(x*y+z*w),   1-2*(x*x+z*z), 2*(y*z-x*w)],
        [2*(x*z-y*w),   2*(y*z+x*w),   1-2*(x*x+y*y)]])
    return R @ v

name2idx = {n.get('name'): i for i, n in enumerate(nodes)}
children = {i: n.get('children', []) for i, n in enumerate(nodes)}

def chain_indices(names):
    return [name2idx[nm] for nm in names if nm in name2idx]

def solve_leg(side, dirs, finger_dir=None):
    """side: 'L' or 'R'. dirs: list of 3 unit world dirs for the 3 segments
    (shoulder->U1, U1->U2, U2->U3). finger_dir: unit world dir for fingers.
    Returns dict idx->quat delta."""
    pre = 'shoulder.' + side
    names = [pre, f'UpperLeg.001.{side}', f'UpperLeg.002.{side}', f'UpperLeg.003.{side}']
    idxs = chain_indices(names)
    assert len(idxs) == 4, idxs
    deltas = {}
    # iterate twice: first pass computes parent world rots with deltas so far
    for _ in range(6):
        wrot, wpos, wscale = fk(deltas)
        for k, idx in enumerate(idxs):
            # parent world rotation (posed)
            p = parents[idx]
            pr = wrot[p]
            t, r, s = local_trs(idx)
            R = qmat(r)
            # aim vector: mean of children local translations (in this bone's frame)
            ch = children.get(idx, [])
            if not ch:
                continue
            aim = np.mean([np.array(local_trs(c)[0]) for c in ch], axis=0)
            if np.linalg.norm(aim) < 1e-9:
                continue
            aim = aim / np.linalg.norm(aim)
            # desired world dir for this segment
            if k < 3:
                d = np.array(dirs[k], float); d /= np.linalg.norm(d)
            else:
                d = np.array(finger_dir if finger_dir is not None else dirs[-1], float)
                d /= np.linalg.norm(d)
            # m = R^{-1} pr^{-1} d   (R^{-1} = R^T)
            m = R.T @ (pr.T @ d)
            m = m / np.linalg.norm(m)
            D = minrot(aim, m)
            deltas[idx] = D
    return deltas

def report(side, deltas):
    wrot, wpos, wscale = fk(deltas)
    pre = 'shoulder.' + side
    names = [pre, f'UpperLeg.001.{side}', f'UpperLeg.002.{side}', f'UpperLeg.003.{side}']
    print(f'--- {side} ---')
    for nm in names:
        i = name2idx[nm]
        print(f'  {nm:16s} pos={np.round(wpos[i],3)}')
    # finger tips: descendants of UpperLeg.003
    j3 = name2idx[f'UpperLeg.003.{side}']
    tips = []
    stack = list(children.get(j3, []))
    while stack:
        c = stack.pop()
        tips.append((nodes[c].get('name'), wpos[c]))
        stack.extend(children.get(c, []))
    ys = [p[1] for _, p in tips]
    print(f'  fingers: n={len(tips)} min_y={min(ys):.3f} max_y={max(ys):.3f}')
    for nm, p in tips[:6]:
        print(f'    {nm:20s} {np.round(p,3)}')
    # euler XYZ deg of each delta (glam convention check later)
    for nm in names:
        i = name2idx[nm]
        q = deltas[i]
        # quat to euler XYZ (glam): q = qx*qy*qz? try standard: R = Rz? print both candidates
        print(f'  delta {nm}: quat={np.round(q,4)}')

if __name__ == '__main__':
    # initial guess dirs
    dirsL = [(0.45,-0.85,0.20),(0.30,-0.80,0.35),(0.15,-0.75,0.30)]
    fdL = (0.10,-0.90,0.30)
    d = solve_leg('L', dirsL, fdL)
    report('L', d)
    # mirror for R: negate x
    dirsR = [(-x, y, z) for x, y, z in dirsL]
    fdR = (-fdL[0], fdL[1], fdL[2])
    dR = solve_leg('R', dirsR, fdR)
    report('R', dR)
