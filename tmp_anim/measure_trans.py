import json, struct, sys, os

def read_glb_json(p):
    data = open(p,'rb').read()
    ln = struct.unpack('<I', data[12:16])[0]
    js = json.loads(data[20:20+ln])
    # find BIN chunk
    off = 20+ln
    blen, btype = struct.unpack('<II', data[off:off+8])
    bin_data = data[off+8:off+8+blen]
    return js, bin_data

def acc_read(js, bin_data, idx):
    acc = js['accessors'][idx]
    bv = js['bufferViews'][acc['bufferView']]
    start = bv.get('byteOffset',0)+acc.get('byteOffset',0)
    ncomp = {'SCALAR':1,'VEC3':3,'VEC4':4,'MAT4':16}[acc['type']]
    fmt = {5126:'f',5123:'H',5125:'I',5121:'B'}[acc['componentType']]
    sz = struct.calcsize(fmt)
    out=[]
    for i in range(acc['count']):
        vals = struct.unpack_from('<'+fmt*ncomp, bin_data, start+i*ncomp*sz)
        out.append(vals if ncomp>1 else vals[0])
    return out

p = sys.argv[sys.argv.index("--")+1]
js, bd = read_glb_json(p)
names = [n.get('name','?') for n in js['nodes']]
for anim in js.get('animations',[]):
    for ch in anim['channels']:
        if ch['target']['path']=='translation':
            nm = names[ch['target']['node']]
            if nm in ('Hips','Armature','RootNode'):
                s = anim['samplers'][ch['sampler']]
                vals = acc_read(js, bd, s['output'])
                times = acc_read(js, bd, s['input'])
                xs=[v[0] for v in vals]; ys=[v[1] for v in vals]; zs=[v[2] for v in vals]
                print(f"{nm}: t={times[0]:.2f}..{times[-1]:.2f} x[{min(xs):.3f},{max(xs):.3f}] y[{min(ys):.3f},{max(ys):.3f}] z[{min(zs):.3f},{max(zs):.3f}]")
                if nm=='Hips':
                    for i in range(0,len(vals),max(1,len(vals)//8)):
                        print("   ", f"t={times[i]:.2f}", tuple(round(c,3) for c in vals[i]))
