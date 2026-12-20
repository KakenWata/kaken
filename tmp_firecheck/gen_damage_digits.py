# ダメージ数字用の氷グラデーション数字スプライトを生成する。
# Orbitron 可変フォントをスーパサンプリングで描画し、
# 上=氷白 → 下=深い青の縦グラデーションを乗せて PNG 出力する。
import os

import numpy as np
from PIL import Image, ImageDraw, ImageFont

SS = 4  # スーパーサンプリング倍率
FONT_PATH = "assets/fonts/Orbitron-VariableFont_wght.ttf"
OUT_DIR = "assets/ui/damage"
FONT_PX = 120  # SS適用前の基準サイズ

# 縦グラデーションの色止め（上→下）。氷の白→水色→深い青。
STOPS = [
    (0.00, (235, 247, 255)),
    (0.30, (168, 218, 255)),
    (0.65, (96, 168, 240)),
    (1.00, (38, 92, 185)),
]


def gradient_rgb(h: int, w: int) -> np.ndarray:
    """(h, w, 3) の縦グラデーション画像を返す。"""
    t = np.linspace(0.0, 1.0, h, dtype=np.float32)
    ts = [s[0] for s in STOPS]
    cols = np.array([s[1] for s in STOPS], dtype=np.float32)  # (4,3)
    rgb = np.stack(
        [np.interp(t, ts, cols[:, c]) for c in range(3)], axis=1
    )  # (h,3)
    return np.repeat(rgb[:, None, :], w, axis=1)


def main() -> None:
    os.makedirs(OUT_DIR, exist_ok=True)
    font = ImageFont.truetype(FONT_PATH, FONT_PX * SS)
    try:
        font.set_variation_by_axes([700])  # Orbitron の wght=Bold
    except Exception:
        pass
    # まず全数字のグリフ bbox を測り、全桁共通の送り幅・高さに揃える
    probe_w, probe_h = 260, 320
    boxes = {}
    masks = {}
    for d in "0123456789":
        m = Image.new("L", (probe_w * SS, probe_h * SS), 0)
        dd = ImageDraw.Draw(m)
        dd.text(
            (probe_w * SS / 2, probe_h * SS / 2),
            d,
            font=font,
            fill=255,
            anchor="mm",
            stroke_width=int(SS * 4),
            stroke_fill=255,
        )
        boxes[d] = m.getbbox()
        masks[d] = m
    max_w = max(b[2] - b[0] for b in boxes.values())
    max_h = max(b[3] - b[1] for b in boxes.values())
    advance = max_w + int(max_w * 0.18)  # 桁間の余白込みの送り幅
    cell_h = max_h + int(max_h * 0.12)
    print(f"glyph max: {max_w}x{max_h} @SS -> cell {advance}x{cell_h}")

    for d in "0123456789":
        m = masks[d]
        box = boxes[d]
        glyph = m.crop(box)
        gw, gh = glyph.size
        # 全桁共通セルに中央配置
        cell = Image.new("L", (advance, cell_h), 0)
        cell.paste(glyph, ((advance - gw) // 2, (cell_h - gh) // 2))
        alpha = np.asarray(cell, dtype=np.float32) / 255.0
        grad = gradient_rgb(cell_h, advance)
        rgba = np.dstack([grad, alpha * 255.0]).astype(np.uint8)
        img = Image.fromarray(rgba, "RGBA")
        out_w = max(1, advance // SS)
        out_h = max(1, cell_h // SS)
        img = img.resize((out_w, out_h), Image.LANCZOS)
        img.save(os.path.join(OUT_DIR, f"d{d}.png"))
        print(f"d{d}.png {out_w}x{out_h}")


if __name__ == "__main__":
    main()
