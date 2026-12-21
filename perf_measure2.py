"""kaken 計測その2: KAKEN_ANIMATION_TEST=1 でメニューをスキップして自動起動し、
ウィンドウを前面に保ちながら FPS オーバーレイを撮る。"""
import os
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import perf_measure as pm

ROOT = Path(__file__).resolve().parent
OUTPUT = ROOT / "logs" / "performance"
SHOTS = OUTPUT / "shots-02"
SAMPLE_SECONDS = 90
SHOT_INTERVAL = 6.0


def main() -> int:
    SHOTS.mkdir(parents=True, exist_ok=True)
    for old in SHOTS.glob("*.png"):
        old.unlink()

    env = dict(os.environ, KAKEN_ANIMATION_TEST="1")
    print("[*] kaken.exe をアニメーションテストモードで起動します...")
    log_file = open(OUTPUT / "perf_run2.log", "w", encoding="utf-8", errors="replace")
    proc = subprocess.Popen(
        [str(pm.EXE)],
        cwd=ROOT,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
        bufsize=1,
    )
    pm._log_lines.clear()
    reader = threading.Thread(
        target=pm.stdout_reader, args=(proc.stdout, log_file), daemon=True
    )
    reader.start()

    hwnd = None
    win_rect = None
    try:
        # ウィンドウ出現を待ち、矩形を記録
        deadline = time.time() + 300
        while time.time() < deadline and hwnd is None:
            wins = pm._kaken_windows(proc.pid)
            if wins:
                hwnd, l, t, r, b = max(wins, key=lambda w: (w[3]-w[1])*(w[4]-w[2]))
                win_rect = (l, t, r, b)
                print(f"[*] ウィンドウ検出 {r-l}x{b-t} @ {l},{t}")
            else:
                time.sleep(2)
        if hwnd is None:
            print("[WARN] ウィンドウ未検出")

        # InGame マーカー待ち（最大600秒）
        print("[*] InGame 到達を待機中...")
        deadline = time.time() + 600
        while time.time() < deadline:
            if proc.poll() is not None:
                print("[ERROR] 終了しました")
                return 1
            if pm.log_has_ingame_marker():
                print("[*] マーカー検出。90秒後に計測開始。")
                time.sleep(90)
                break
            time.sleep(2)
        else:
            print("[WARN] マーカー未検出")

        print(f"[*] 計測 {SAMPLE_SECONDS}秒")
        results = []
        t0 = time.time()
        i = 0
        while time.time() - t0 < SAMPLE_SECONDS:
            elapsed = time.time() - t0
            if hwnd:
                pm._set_foreground(hwnd)
                time.sleep(0.3)
            pm.shot(SHOTS / f"g_{i:02d}_{int(elapsed)}s.png", win_rect)
            gpu_util, gpu_mem = pm.gpu_stats()
            cpu, mem_mb, thr = pm.process_stats()
            results.append((elapsed, gpu_util, gpu_mem, cpu, mem_mb))
            print(
                f"    {elapsed:5.1f}s GPU={gpu_util:5.1f}% VRAM={gpu_mem:7.0f}MiB "
                f"CPU={cpu:5.1f}% RAM={mem_mb:7.0f}MiB",
                flush=True,
            )
            i += 1
            time.sleep(SHOT_INTERVAL)

        print("\n=== 集計 ===")
        for idx, name in [(1, "GPU%"), (2, "VRAM MiB"), (3, "CPU%"), (4, "RAM MiB")]:
            vals = [r[idx] for r in results if r[idx] >= 0]
            if vals:
                print(f"{name:>10}: avg={sum(vals)/len(vals):8.1f} min={min(vals):8.1f} max={max(vals):8.1f}")
        return 0
    finally:
        try:
            proc.terminate()
            proc.wait(timeout=10)
        except Exception:
            try:
                proc.kill()
            except Exception:
                pass
        log_file.close()


if __name__ == "__main__":
    sys.exit(main())
