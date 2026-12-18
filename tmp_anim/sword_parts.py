import json, struct, sys
exec(open('tmp_anim/hand_anim.py').read().split('def hand_world')[0])
g,bd=load(r'assets/3d/sword.glb')
nodes=g['nodes']
parent={}
for i,n in enumerate(nodes):
    for c in n.get('children',[]): parent[c]=i
def world(i):
    M=trs(nodes[i]); p=parent.get(i)
    while p is not None:
        M=mul(trs(nodes[p]),M); p=parent.get(p)
    return M
names={0:'mesh0',6:'suton',19:'unitbox'}
for i,n in enumerate(nodes):
    if 'mesh' not in n: continue
    M=world(i)
    accs=[g['accessors'][p['attributes']['POSITION']] for p in g['meshes'][n['mesh']]['primitives']]
    zs=[];ys=[]
    for acc in accs:
        for cx in (acc['min'][0],acc['max'][0]):
            for cy in (acc['min'][1],acc['max'][1]):
                for cz in (acc['min'][2],acc['max'][2]):
                    w=[sum(M[r][c]*[cx,cy,cz,1][c] for c in range(4)) for r in range(3)]
                    zs.append(w[2]); ys.append(w[1])
    nm=n.get('name','?')
    print(f"node{i} '{nm}' z:[{min(zs):.2f},{max(zs):.2f}] y:[{min(ys):.2f},{max(ys):.2f}]")
