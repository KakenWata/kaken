"""Inject attachment socket empty nodes into assets/3d/sword.glb.

The source .blend is unavailable, so sockets are patched directly into
the glTF JSON chunk. Node names match src/blender_pipeline/sockets.rs:

    hand_r      grip center (matches SWORD_GRIP_MODEL_POSITION in weapon.rs)
    blade_base  blade root where it meets the guard
    blade_tip   blade tip (node '.032' blade spans z -5.42..-0.98)
    guard_l/r   crossguard edges ('suton' node, x +/-0.12 at z -0.94..-0.66)

Usage: python tools/add_sword_sockets.py [path/to/sword.glb]
Idempotent: existing socket nodes are left untouched.
"""

import json
import struct
import sys
from pathlib import Path

SOCKETS = {
    "hand_r": [0.0, 0.0, 0.55],
    "blade_base": [0.0, 0.0, -0.90],
    "blade_tip": [0.0, 0.0, -5.20],
    "guard_l": [-0.12, 0.0, -0.80],
    "guard_r": [0.12, 0.0, -0.80],
}


def load_glb(path: Path):
    data = path.read_bytes()
    magic, version, total = struct.unpack("<III", data[:12])
    assert magic == 0x46546C67, "not a GLB"
    off = 12
    chunks = []
    while off < total:
        clen, ctype = struct.unpack("<II", data[off : off + 8])
        payload = data[off + 8 : off + 8 + clen]
        if ctype == 0x4E4F534A:  # JSON chunk: spec pads with spaces
            payload = payload.rstrip(b" ")
        chunks.append((ctype, payload))
        off += 8 + clen
    return chunks


def save_glb(path: Path, chunks):
    body = bytearray()
    for ctype, payload in chunks:
        pad_byte = 0x20 if ctype == 0x4E4F534A else 0x00
        pad = (4 - len(payload) % 4) % 4
        body += struct.pack("<II", len(payload) + pad, ctype)
        body += payload + bytes([pad_byte]) * pad
    total = 12 + len(body)
    out = bytearray(struct.pack("<III", 0x46546C67, 2, total)) + body
    path.write_bytes(bytes(out))


def main() -> None:
    path = Path(sys.argv[1] if len(sys.argv) > 1 else "assets/3d/sword.glb")
    chunks = load_glb(path)
    json_chunk = next(c for t, c in chunks if t == 0x4E4F534A)
    gltf = json.loads(json_chunk.decode("utf-8"))

    existing = {n.get("name") for n in gltf["nodes"]}
    scene = gltf["scenes"][gltf.get("scene", 0)]
    added = []
    for name, translation in SOCKETS.items():
        if name in existing:
            print(f"skip {name} (already present)")
            continue
        node = {"name": name, "translation": translation}
        gltf["nodes"].append(node)
        scene["nodes"].append(len(gltf["nodes"]) - 1)
        added.append(name)

    if not added:
        print("no changes")
        return

    new_json = json.dumps(gltf, separators=(",", ":")).encode("utf-8")
    new_chunks = [(t, new_json if t == 0x4E4F534A else c) for t, c in chunks]
    save_glb(path, new_chunks)
    print(f"added sockets to {path}: {', '.join(added)}")


if __name__ == "__main__":
    main()
