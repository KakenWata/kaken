import json, struct, sys
def glb_json(p):
    data=open(p,'rb').read(); ln=struct.unpack('<I',data[12:16])[0]
    return json.loads(data[20:20+ln])
for label,p in [("old_walk",r"assets/3d/player/animations/converted/walk.glb"),
                ("new_walk",r"tmp_anim/glb_out/walk.glb"),
                ("panime",r"assets/3d/player/panime.glb")]:
    js=glb_json(p)
    parents={}
    for i,n in enumerate(js['nodes']):
        for c in n.get('children',[]): parents[c]=i
    roots=[i for i in range(len(js['nodes'])) if i not in parents]
    print(label,"scenes=",js.get('scenes'),"root nodes=",[(i,js['nodes'][i].get('name')) for i in roots])
    # path of Hips and Armature
    def path(i):
        parts=[]
        while i is not None:
            parts.append(js['nodes'][i].get('name','?')); i=parents.get(i)
        return "/".join(reversed(parts))
    for i,n in enumerate(js['nodes']):
        if n.get('name') in ('Armature','Hips','RootNode'):
            print("  ",i,n.get('name'),"path=",path(i))
