import json, struct, sys, os
def glb_json(p):
    data=open(p,'rb').read(); ln=struct.unpack('<I',data[12:16])[0]
    return json.loads(data[20:20+ln])
old=glb_json(r"assets/3d/player/animations/converted/walk.glb")
new=glb_json(r"tmp_anim/glb_out/walk.glb")
on=[n.get('name','?') for n in old['nodes']]
nn=[n.get('name','?') for n in new['nodes']]
print("old-only:", sorted(set(on)-set(nn)))
print("new-only:", sorted(set(nn)-set(on)))
# compare rest translations of common nodes
def tmap(js):
    m={}
    for n in js['nodes']:
        m[n.get('name','?')]=n.get('translation')
    return m
ot,nt=tmap(old),tmap(new)
for k in ['Hips','Armature','RootNode','Spine','Head']:
    print(k, "old=",ot.get(k), "new=",nt.get(k))
