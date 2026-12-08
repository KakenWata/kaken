import json, struct, sys, os
d = sys.argv[sys.argv.index("--")+1]
for fn in ["jog_diagonal.glb","side_step.glb","walk.glb"]:
    p = os.path.join(d,fn)
    data = open(p,'rb').read()
    ln = struct.unpack('<I', data[12:16])[0]
    js = json.loads(data[20:20+ln])
    names = [n.get('name','?') for n in js['nodes']]
    print(f"=== {fn} ===")
    for anim in js.get('animations',[]):
        for ch in anim['channels']:
            if ch['target']['path']=='translation':
                print("  node", ch['target']['node'], names[ch['target']['node']] if ch['target']['node']<len(names) else '?')
