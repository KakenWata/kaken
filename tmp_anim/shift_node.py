"""GLB内の指定ノードの translation トラックを平行移動する。
リターゲットで腰が浮いた分を、足裏の最下点が接地高になるよう補正する用途。

使い方:
  python tmp_anim/shift_node.py <in.glb> <out.glb> <node名> <dx> <dy> <dz>
"""
import sys, json, struct

def load_glb(path):
    data = open(path, 'rb').read()
    clen, _ = struct.unpack('<II', data[12:20])
    js = json.loads(data[20:20 + clen])
    off = 20 + clen
    blen, _ = struct.unpack('<II', data[off:off + 8])
    bin_chunk = data[off + 8:off + 8 + blen]
    return js, bytearray(bin_chunk)

def save_glb(path, js, bin_chunk):
    js_bytes = json.dumps(js, separators=(',', ':')).encode()
    js_bytes += b' ' * ((4 - len(js_bytes) % 4) % 4)
    bin_chunk = bytes(bin_chunk)
    bin_chunk += b'\x00' * ((4 - len(bin_chunk) % 4) % 4)
    total = 12 + 8 + len(js_bytes) + 8 + len(bin_chunk)
    out = struct.pack('<III', 0x46546C67, 2, total)
    out += struct.pack('<II', len(js_bytes), 0x4E4F534A) + js_bytes
    out += struct.pack('<II', len(bin_chunk), 0x004E4942) + bin_chunk
    open(path, 'wb').write(out)

def main():
    src, dst, node_name = sys.argv[1], sys.argv[2], sys.argv[3]
    delta = [float(sys.argv[4]), float(sys.argv[5]), float(sys.argv[6])]
    js, bd = load_glb(src)
    anim = js['animations'][0]
    node_idx = next(i for i, n in enumerate(js['nodes']) if n.get('name') == node_name)
    for ch in anim['channels']:
        if ch['target']['node'] == node_idx and ch['target']['path'] == 'translation':
            acc_idx = anim['samplers'][ch['sampler']]['output']
            acc = js['accessors'][acc_idx]
            bv = js['bufferViews'][acc['bufferView']]
            base = bv.get('byteOffset', 0) + acc.get('byteOffset', 0)
            n = acc['count']
            for i in range(n):
                for axis in range(3):
                    o = base + (i * 3 + axis) * 4
                    v = struct.unpack_from('<f', bd, o)[0] + delta[axis]
                    struct.pack_into('<f', bd, o, v)
            print(f"shifted {node_name} translation by {delta} ({n} keys)")
            break
    save_glb(dst, js, bd)

if __name__ == '__main__':
    main()
