#!/usr/bin/env python3
"""KAKEN キャプチャ動画/画像の定量評価ツール。

画像を直接見られない環境向けに、フレーム統計量で品質を評価する:
- 平均輝度・最大輝度（暗すぎ/白飛び検出）
- 飽和/黒つぶれピクセル率
- VFX色クラス（金=グロー/パリィ、シアン=スキル/ガイド、白=フラッシュ）
- フレーム間輝度ジャンプ（ちらつき検出）

使い方:
  python tools/analyze_capture.py <file.mp4|file.png> [more files...]
  python tools/analyze_capture.py --dir captures/parry_bite.mp4
"""
import subprocess
import sys
import os
import json

try:
    from PIL import Image
except ImportError:
    sys.exit("Pillow が必要です: pip install pillow")


def extract_frames(video: str, out_dir: str, fps: int = 15, max_frames: int = 120):
    os.makedirs(out_dir, exist_ok=True)
    pattern = os.path.join(out_dir, "f_%04d.png")
    subprocess.run(
        [
            "ffmpeg", "-y", "-v", "error",
            "-i", video,
            "-vf", f"fps={fps}",
            "-frames:v", str(max_frames),
            pattern,
        ],
        check=True,
    )
    return sorted(
        os.path.join(out_dir, f)
        for f in os.listdir(out_dir)
        if f.endswith(".png")
    )


def frame_stats(path: str) -> dict:
    im = Image.open(path).convert("RGB")
    w, h = im.size
    px = im.load()
    step = 4
    n = 0
    lum_sum = 0.0
    black = sat = gold = cyan = white = 0
    for y in range(0, h, step):
        for x in range(0, w, step):
            r, g, b = px[x, y]
            n += 1
            lum = 0.299 * r + 0.587 * g + 0.114 * b
            lum_sum += lum
            if lum < 8:
                black += 1
            if r > 250 and g > 250 and b > 250:
                sat += 1
            # 金: パリィグロー/テレグラフの暖色発光
            if r > 170 and 90 < g < 215 and b < 110 and r > b + 70:
                gold += 1
            # シアン/青白: スキル・誘導・氷系
            if b > 170 and g > 150 and r < 130 and b > r + 60:
                cyan += 1
            # 白: フラッシュ・高輝度発光
            if r > 225 and g > 225 and b > 225:
                white += 1
    return {
        "lum": lum_sum / max(n, 1),
        "black_pct": 100.0 * black / max(n, 1),
        "sat_pct": 100.0 * sat / max(n, 1),
        "gold": gold,
        "cyan": cyan,
        "white": white,
    }


def analyze_video(video: str) -> dict:
    tmp = os.path.join("tmp_parry_check", "aq_frames", os.path.splitext(os.path.basename(video))[0])
    frames = extract_frames(video, tmp)
    if not frames:
        return {"file": video, "error": "no frames"}
    stats = [frame_stats(f) for f in frames]
    lums = [s["lum"] for s in stats]
    golds = [s["gold"] for s in stats]
    whites = [s["white"] for s in stats]
    cyans = [s["cyan"] for s in stats]
    # フレーム間輝度ジャンプ（ちらつき/爆発的変化の指標）
    jumps = [abs(lums[i] - lums[i - 1]) for i in range(1, len(lums))]
    return {
        "file": video,
        "frames": len(frames),
        "lum_avg": sum(lums) / len(lums),
        "lum_min": min(lums),
        "lum_max": max(lums),
        "black_pct_max": max(s["black_pct"] for s in stats),
        "sat_pct_max": max(s["sat_pct"] for s in stats),
        "gold_max": max(golds),
        "gold_avg": sum(golds) / len(golds),
        "cyan_max": max(cyans),
        "white_max": max(whites),
        "lum_jump_max": max(jumps) if jumps else 0.0,
        "lum_jump_avg": sum(jumps) / len(jumps) if jumps else 0.0,
    }


def main():
    args = sys.argv[1:]
    results = []
    for path in args:
        if not os.path.exists(path):
            print(f"skip (not found): {path}")
            continue
        if path.lower().endswith(".mp4"):
            results.append(analyze_video(path))
        elif path.lower().endswith((".png", ".jpg")):
            s = frame_stats(path)
            s["file"] = path
            results.append(s)
    print(json.dumps(results, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
