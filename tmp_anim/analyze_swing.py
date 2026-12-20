"""攻撃クリップの Hand_R 世界速度プロファイルを測り、
ヒット判定を有効にすべき時間帯（スイング区間）を推定する。
使い方: python tmp_anim/analyze_swing.py tmp_anim/glb_out/attack_*.glb
"""
import sys, math, glob
from hand_anim import hand_world

def hand_pos(path, t):
    M, dur = hand_world(path, t)
    return [M[r][3] for r in range(3)], dur

def analyze(path):
    # まず尺を取得
    _, dur = hand_world(path, 0.0)
    n = max(2, int(dur * 120))
    pts = []
    for i in range(n + 1):
        t = dur * i / n
        p, _ = hand_pos(path, t)
        pts.append((t, p))
    # 速度（中央差分）
    speeds = []
    for i in range(1, n):
        t0, p0 = pts[i - 1]
        t1, p1 = pts[i + 1]
        dt = t1 - t0
        v = math.dist(p0, p1) / dt if dt > 0 else 0.0
        speeds.append((pts[i][0], v))
    if not speeds:
        return
    peak = max(v for _, v in speeds)
    thresh = peak * 0.35
    active = [t for t, v in speeds if v >= thresh]
    t_start = min(active) if active else 0.0
    t_end = max(active) if active else dur
    # ピーク時刻
    t_peak = max(speeds, key=lambda x: x[1])[0]
    name = path.replace("\\", "/").split("/")[-1]
    print(f"{name}: dur={dur:.2f}s peak={peak:.2f}m/s@t={t_peak:.2f} "
          f"active=[{t_start/dur:.2f}..{t_end/dur:.2f}] "
          f"({t_start:.2f}s..{t_end:.2f}s)")

if __name__ == "__main__":
    for pat in sys.argv[1:]:
        for path in sorted(glob.glob(pat)):
            analyze(path)
