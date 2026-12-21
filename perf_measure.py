"""kaken のパフォーマンス実測スクリプト。

使い方:
  1. cargo build --release を済ませる
  2. python perf_measure.py   (リポジトリルートで実行)

流れ:
  - target/release/kaken.exe を起動（settings.ron の show_fps/show_perf_overlay=true が前提）
  - StartMenu で Enter を送って InGame へ
  - stdout ログの "[Scene] Player model spawned" 等をマーカーに InGame 判定
  - 60秒間、5秒ごとに画面キャプチャ＋nvidia-smi/psutil をサンプリング
  - キャプチャ画像は logs/performance/shots-01/ に保存（あとでFPS値を目視確認する）
"""
import ctypes
import subprocess
import sys
import threading
import time
from pathlib import Path

import psutil
from PIL import ImageGrab

# 高DPI環境で pyautogui/ImageGrab の座標と GetWindowRect の
# 物理ピクセルを一致させるため、起動直後に DPI awareness を設定する。
try:
    ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
except Exception:
    try:
        ctypes.windll.user32.SetProcessDPIAware()
    except Exception:
        pass

ROOT = Path(__file__).resolve().parent
EXE = ROOT / "target" / "release" / "kaken.exe"
OUTPUT = ROOT / "logs" / "performance"
SHOTS = OUTPUT / "shots-01"
LOG = OUTPUT / "perf_run.log"
SAMPLE_SECONDS = 60
SHOT_INTERVAL = 5.0

# InGame 到達の目印（stdout に出る info! ログ）。
# mainMap.glb のパース＋コライダー生成に数分かかるため長めに待つ。
INGAME_MARKERS = (
    "Player model spawned",
    "[Dragon] Spawned",
)
# マーカー検出後、Loading動画の終了と InGame 遷移を待つ追加時間。
POST_MARKER_WAIT_SECONDS = 90.0

_log_lines: list[str] = []
_log_lock = threading.Lock()


def shot(path: Path, bbox: tuple[int, int, int, int] | None = None) -> None:
    img = ImageGrab.grab(bbox=bbox) if bbox else ImageGrab.grab()
    img.save(path)


def gpu_stats() -> tuple[float, float]:
    """(GPU利用率%, VRAM使用MiB) を返す。"""
    try:
        out = subprocess.check_output(
            [
                "nvidia-smi",
                "--query-gpu=utilization.gpu,memory.used",
                "--format=csv,noheader,nounits",
            ],
            text=True,
            timeout=5,
        ).strip()
        util, mem = out.split(",")
        return float(util), float(mem)
    except Exception:
        return -1.0, -1.0


def find_kaken() -> psutil.Process | None:
    for p in psutil.process_iter(["name", "pid"]):
        try:
            if p.info["name"] and "kaken" in p.info["name"].lower():
                return psutil.Process(p.info["pid"])
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            continue
    return None


def process_stats() -> tuple[float, float, int]:
    """(CPU%, RAM MiB, スレッド数)"""
    kp = find_kaken()
    if kp is None:
        return -1.0, -1.0, -1
    try:
        cpu = kp.cpu_percent(interval=0.2)
        mem_mb = kp.memory_info().rss / 1024 / 1024
        return cpu, mem_mb, kp.num_threads()
    except (psutil.NoSuchProcess, psutil.AccessDenied):
        return -1.0, -1.0, -1


def log_has_ingame_marker() -> bool:
    with _log_lock:
        text = "".join(_log_lines)
    return any(m in text for m in INGAME_MARKERS)


def stdout_reader(stream, log_file):
    for line in iter(stream.readline, ""):
        with _log_lock:
            _log_lines.append(line)
        try:
            log_file.write(line)
            log_file.flush()
        except Exception:
            pass


def _kaken_windows(pid: int) -> list[tuple[int, int, int, int, int]]:
    """指定PIDの可視トップレベルウィンドウの (hwnd, left, top, right, bottom) を列挙。"""
    user32 = ctypes.windll.user32
    wins: list[tuple[int, int, int, int, int]] = []

    @ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
    def enum_proc(hwnd, _lparam):
        wpid = ctypes.c_ulong()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(wpid))
        if wpid.value == pid and user32.IsWindowVisible(hwnd):
            class RECT(ctypes.Structure):
                _fields_ = [("left", ctypes.c_long), ("top", ctypes.c_long),
                            ("right", ctypes.c_long), ("bottom", ctypes.c_long)]
            rect = RECT()
            if user32.GetWindowRect(hwnd, ctypes.byref(rect)):
                w = rect.right - rect.left
                h = rect.bottom - rect.top
                if w > 400 and h > 300:
                    wins.append((hwnd, rect.left, rect.top, rect.right, rect.bottom))
        return True

    user32.EnumWindows(enum_proc, 0)
    return wins


def _set_foreground(hwnd: int) -> None:
    """可能な限りウィンドウを前面化する（失敗しても無視）。"""
    user32 = ctypes.windll.user32
    try:
        user32.ShowWindow(hwnd, 9)  # SW_RESTORE
    except Exception:
        pass
    try:
        user32.SetForegroundWindow(hwnd)
    except Exception:
        pass
    # SetForegroundWindow が拒否される場合の定番ワークアラウンド。
    try:
        fg = user32.GetForegroundWindow()
        cur = ctypes.windll.kernel32.GetCurrentThreadId()
        tgt = user32.GetWindowThreadProcessId(hwnd, None)
        fg_thread = user32.GetWindowThreadProcessId(fg, None)
        user32.AttachThreadInput(cur, fg_thread, True)
        user32.AttachThreadInput(cur, tgt, True)
        user32.SetForegroundWindow(hwnd)
        user32.BringWindowToTop(hwnd)
        user32.AttachThreadInput(cur, fg_thread, False)
        user32.AttachThreadInput(cur, tgt, False)
    except Exception:
        pass


def press_enter_on_kaken_window(pid: int) -> tuple[bool, tuple[int, int, int, int] | None]:
    """kaken.exe の可視ウィンドウを前面化して Enter を送る。

    Returns: (送信したか, ウィンドウ矩形 or None)
    """
    try:
        import pyautogui
    except ImportError:
        print("[ERROR] pyautogui が必要です: python -m pip install pyautogui")
        return False, None

    deadline = time.time() + 180
    while time.time() < deadline:
        wins = _kaken_windows(pid)
        if wins:
            hwnd, left, top, right, bottom = max(
                wins, key=lambda w: (w[3] - w[1]) * (w[4] - w[2])
            )
            _set_foreground(hwnd)
            time.sleep(0.6)
            pyautogui.press("enter")
            print(f"[*] Enter を送信しました（{right-left}x{bottom-top} @ {left},{top}）")
            return True, (left, top, right, bottom)
        time.sleep(2)
    return False, None


def main() -> int:
    if not EXE.exists():
        print(f"[ERROR] {EXE} がありません。先に cargo build --release を実行してください。")
        return 1

    SHOTS.mkdir(parents=True, exist_ok=True)
    for old in SHOTS.glob("*.png"):
        old.unlink()

    print("[*] kaken.exe を起動します...")
    log_file = open(LOG, "w", encoding="utf-8", errors="replace")
    proc = subprocess.Popen(
        [str(EXE)],
        cwd=ROOT,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
        bufsize=1,
    )
    reader = threading.Thread(
        target=stdout_reader, args=(proc.stdout, log_file), daemon=True
    )
    reader.start()

    try:
        # StartMenu 到達後に Enter（メニュー決定）
        time.sleep(8)  # Boot の最低限の待機
        sent, win_rect = press_enter_on_kaken_window(proc.pid)
        if not sent:
            print("[WARN] ウィンドウが見つかりませんでした。手動で Enter を押してください。")
        shot_bbox = win_rect

        # InGame 到達をログマーカーで待つ（最大600秒）。
        # マーカーが遅い場合は StartMenu に残っている可能性があるため
        # 90秒経過時点でもう一度 Enter を送る（ゲーム内では無害）。
        print("[*] InGame 到達を待機中（最大600秒）...")
        deadline = time.time() + 600
        retried = False
        last_wait_shot = 0.0
        while time.time() < deadline:
            if proc.poll() is not None:
                print("[ERROR] kaken.exe が終了しました。ログ末尾:")
                with _log_lock:
                    for line in _log_lines[-30:]:
                        print("   ", line.rstrip())
                return 1
            if log_has_ingame_marker():
                print(
                    f"[*] マーカーを検出。"
                    f"{POST_MARKER_WAIT_SECONDS:.0f}秒後に計測を開始します。"
                )
                time.sleep(POST_MARKER_WAIT_SECONDS)
                break
            now = time.time()
            if now - last_wait_shot >= 30:
                shot(SHOTS / f"wait_{int(now)}.png", win_rect)
                last_wait_shot = now
            if not retried and time.time() > deadline - 510:
                print("[*] マーカー未検出のため Enter を再送します。")
                press_enter_on_kaken_window(proc.pid)
                retried = True
            time.sleep(2)
        else:
            print("[WARN] InGame マーカーが検出できませんでした。そのまま計測します。")

        print(f"[*] 計測フェーズ: {SAMPLE_SECONDS}秒サンプリング（{SHOT_INTERVAL}秒ごと）")
        results = []
        t0 = time.time()
        i = 0
        while time.time() - t0 < SAMPLE_SECONDS:
            elapsed = time.time() - t0
            shot(SHOTS / f"game_{i:02d}_{int(elapsed)}s.png", shot_bbox)
            gpu_util, gpu_mem = gpu_stats()
            cpu, mem_mb, thr = process_stats()
            results.append((elapsed, gpu_util, gpu_mem, cpu, mem_mb))
            print(
                f"    {elapsed:5.1f}s GPU={gpu_util:5.1f}% VRAM={gpu_mem:7.0f}MiB "
                f"CPU={cpu:5.1f}% RAM={mem_mb:7.0f}MiB threads={thr}",
                flush=True,
            )
            i += 1
            time.sleep(SHOT_INTERVAL)

        print("\n=== 集計 ===")
        for idx, name in [(1, "GPU%"), (2, "VRAM MiB"), (3, "CPU%"), (4, "RAM MiB")]:
            vals = [r[idx] for r in results if r[idx] >= 0]
            if vals:
                print(
                    f"{name:>10}: avg={sum(vals)/len(vals):8.1f} "
                    f"min={min(vals):8.1f} max={max(vals):8.1f}"
                )
        print(f"\nスクリーンショット: {SHOTS}")
        print("FPS値は game_*.png を開いて perf オーバーレイを確認してください。")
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
