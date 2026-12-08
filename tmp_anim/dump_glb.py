import json, struct, sys, os
d = sys.argv[sys.argv.index("--")+1]
for fn in sorted(os.listdir(d)):
    if not fn.endswith(".glb"): continue
    p = os.path.join(d,fn)
    try:
        data = open(p,'rb').read()
        ln = struct.unpack('<I', data[12:16])[0]
        js = json.loads(data[20:20+ln])
        accs = js.get('accessors',[])
        maxend = 0
        for anim in js.get('animations',[]):
            for s in anim['samplers']:
                acc = accs[s['input']]
                mx = acc.get('max')
                if mx: maxend = max(maxend, mx[-1])
        ntrans=0; nch=0
        for anim in js.get('animations',[]):
            nch += len(anim['channels'])
            for ch in anim['channels']:
                if ch['target']['path']=='translation': ntrans+=1
        print(f"{fn}: dur={maxend:.3f}s ch={nch} trans={ntrans} nodes={len(js.get('nodes',[]))} meshes={len(js.get('meshes',[]))}", flush=True)
    except Exception as e:
        print(f"{fn}: ERR {e}", flush=True)
