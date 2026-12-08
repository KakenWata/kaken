import json, struct, os
def glb(p):
    data=open(p,'rb').read(); ln=struct.unpack('<I',data[12:16])[0]
    js=json.loads(data[20:20+ln])
    return js
for label,p in [("new_walk",r"tmp_anim/glb_out/walk.glb"),("new_roll",r"tmp_anim/glb_out/roll.glb"),("panime",r"assets/3d/player/panime.glb"),("old_walk",r"assets/3d/player/animations/converted/walk.glb")]:
    js=glb(p)
    for n in js['nodes']:
        if n.get('name')=='Armature':
            print(label,"Armature rest: T=",[round(c,4) for c in n.get('translation',[0,0,0])],"R=",[round(c,4) for c in n.get('rotation',[0,0,0,1])],"S=",n.get('scale'))
