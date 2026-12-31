# -*- coding: utf-8 -*-
"""パリィリング検証: mp4 から青白系ピクセルが多いフレームを検出する。

リング色:
  Energy   srgba(0.92..0.57, 0.97..0.82, 1.0)  -> 白〜淡シアン
  Shockwave srgba(0.6, 0.78, 1.0)              -> 淡い青
どちらも B 成分が R より大きい「青白い発光」を出す。
ベースライン(パリィ無しフレーム)とピークを比較する。
"""
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image


def frame_stats(video: Path, workdir: Path):
    """全フレームをデコードし、青白ピクセル数と平均輝度を返す。"""
    pattern = workdir / "f_%04d.png"
    subprocess.run(
        [
            "ffmpeg", "-y", "-v", "error", "-i", str(video),
            str(pattern),
        ],
        check=True,
    )
    rows = []
    for i, png in enumerate(sorted(workdir.glob("f_*.png")), start=1):
        img = Image.open(png).convert("RGB")
        # 中央領域(キャラ・接触点が映る範囲)のみ集計
        w, h = img.size
        crop = img.crop((w // 4, h // 4, 3 * w // 4, 3 * h // 4))
        px = crop.load()
        cw, ch = crop.size
        blue = 0
        bright = 0
        total = cw * ch
        for y in range(0, ch, 2):
            for x in range(0, cw, 2):
                r, g, b = px[x, y]
                if b > 110 and b - r > 25 and b - g > 5:
                    blue += 1
                if r + g + b > 600:
                    bright += 1
        rows.append((i, blue * 4, bright * 4, total))
        png.unlink()
    return rows


def main():
    root = Path(__file__).resolve().parent.parent
    for name in ["parry_tail_sweep", "parry_bite"]:
        video = root / "captures" / f"{name}.mp4"
        if not video.exists():
            print(f"{name}: missing")
            continue
        with tempfile.TemporaryDirectory() as td:
            rows = frame_stats(video, Path(td))
        blues = [r[1] for r in rows]
        ordered = sorted(blues)
        median = ordered[len(ordered) // 2]
        peak = max(blues)
        peak_i = blues.index(peak) + 1
        top = sorted(range(len(blues)), key=lambda i: blues[i], reverse=True)[:5]
        print(f"== {name}: {len(rows)} frames")
        print(f"   blue px: median={median} peak={peak} @frame {peak_i}")
        print(f"   top5 frames: {[(i + 1, blues[i]) for i in top]}")
        # ピーク周辺のコントラスト: 前後10フレーム平均との比
        lo, hi = max(0, peak_i - 11), min(len(rows), peak_i + 10)
        ctx = [blues[i] for i in range(lo, hi) if abs(i - (peak_i - 1)) > 3]
        ctx_avg = sum(ctx) / max(1, len(ctx))
        print(f"   peak/context = {peak / max(1, ctx_avg):.2f}x")


if __name__ == "__main__":
    sys.exit(main())
