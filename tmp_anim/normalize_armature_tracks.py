# converted/*.glb の Armature ノードのアニメーショントラックを正規化する。
#
# 背景: FBX->GLB 変換時に Armature ノードへ焼き込まれたルートモーションと
# クリップ毎に異なる姿勢オフセットが、クリップ間遷移で姿勢残留(傾き)を
# 引き起こしていた。ゲーム側は水平方向の移動を物理/プロシージャル
# ルートモーションで管理するため、Armature の XZ はインプレース化し、
# rotation は panime.glb のバインド姿勢を入口にリベースする
# （回転モーション自体=スピン等は保持）。Y はバインドを基準に
# クリップ内変動だけを残す。
#
# GLB の BIN チャンクは長さを変えずに値だけ書き換える（インプレース）。
import json
import struct
import sys
from pathlib import Path

# panime.glb の Armature ノードのバインド TRS（ik.rs の定数と同一）。
BIND_T = (0.0016083, -0.02752477, -0.24230832)
BIND_R = (0.16216345, -0.11740413, -0.019830104, 0.979554)  # x,y,z,w

CTYPE = {5126: ("f", 4), 5123: ("H", 2), 5125: ("I", 4), 5121: ("B", 1)}
NCOMP = {"SCALAR": 1, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def qmul(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return (
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    )


def qconj(q):
    x, y, z, w = q
    return (-x, -y, -z, w)


def qnorm(q):
    x, y, z, w = q
    n = (x * x + y * y + z * z + w * w) ** 0.5
    return (x / n, y / n, z / n, w / n)


def load_glb(path):
    data = bytearray(Path(path).read_bytes())
    magic, _ver, _length = struct.unpack_from("<III", data, 0)
    assert magic == 0x46546C67, path
    jlen, jtype = struct.unpack_from("<II", data, 12)
    assert jtype == 0x4E4F534A
    js = json.loads(bytes(data[20 : 20 + jlen]))
    off = 20 + jlen
    blen, btype = struct.unpack_from("<II", data, off)
    assert btype == 0x004E4942
    bin_off = off + 8
    return data, js, bin_off, blen


def accessor_slice(js, bin_off, acc_idx):
    acc = js["accessors"][acc_idx]
    bv = js["bufferViews"][acc["bufferView"]]
    fmt, size = CTYPE[acc["componentType"]]
    n = NCOMP[acc["type"]]
    base = bin_off + bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    stride = bv.get("byteStride") or size * n
    count = acc["count"]
    return acc, fmt, n, base, stride, count


def read_vals(data, base, stride, fmt, n, count):
    out = []
    for i in range(count):
        o = base + i * stride
        out.append(struct.unpack_from("<" + fmt * n, data, o))
    return out


def write_vals(data, base, stride, fmt, n, vals):
    for i, v in enumerate(vals):
        o = base + i * stride
        struct.pack_into("<" + fmt * n, data, o, *v)


def normalize(path):
    data, js, bin_off, blen = load_glb(path)
    names = {i: n.get("name", "") for i, n in enumerate(js.get("nodes", []))}
    armature_nodes = [i for i, nm in names.items() if nm == "Armature"]
    if not armature_nodes:
        return False
    arm_set = set(armature_nodes)

    changed = False
    for anim in js.get("animations", []):
        # accessor -> 処理済みか（sampler output を共有する場合の二重適用防止）
        done_accessors = set()
        for ch in anim.get("channels", []):
            node = ch["target"]["node"]
            path_ = ch["target"]["path"]
            if node not in arm_set or path_ not in ("translation", "rotation", "scale"):
                continue
            sampler = anim["samplers"][ch["sampler"]]
            out_acc = sampler["output"]
            if out_acc in done_accessors:
                continue
            acc, fmt, n, base, stride, count = accessor_slice(js, bin_off, out_acc)
            if acc["componentType"] != 5126 or n != NCOMP.get("VEC3" if path_ == "translation" else "VEC4"):
                continue
            vals = read_vals(data, base, stride, fmt, n, count)
            if path_ == "translation":
                x0, y0, z0 = vals[0]
                new = [
                    (BIND_T[0], BIND_T[1] + (v[1] - y0), BIND_T[2]) for v in vals
                ]
            elif path_ == "rotation":
                inv_q0 = qnorm(qconj(vals[0]))
                new = [qnorm(qmul(BIND_R, qmul(inv_q0, qnorm(v)))) for v in vals]
            else:  # scale: 全て 1.0 に固定
                new = [(1.0, 1.0, 1.0)] * count
            write_vals(data, base, stride, fmt, n, new)
            done_accessors.add(out_acc)
            changed = True
    if changed:
        Path(path).write_bytes(bytes(data))
    return changed


def main():
    root = Path(__file__).resolve().parent.parent / "assets/3d/player/animations/converted"
    targets = sorted(root.glob("*.glb")) if len(sys.argv) < 2 else [Path(p) for p in sys.argv[1:]]
    for p in targets:
        print(("normalized " if normalize(p) else "skipped    ") + p.name)


if __name__ == "__main__":
    main()
