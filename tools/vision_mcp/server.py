"""KAKEN 視覚評価 MCP サーバー。

llama.cpp の llama-server（OpenAI 互換 /v1/chat/completions）に
スクリーンショット/動画フレームを投げ、構造化された日本語の
評価結果を返す。ローカル VLM（Qwen2.5-VL 等）を想定し、
外部 API には一切送信しない。

必要な環境変数（全て任意・既定値あり）:
  KAKEN_VISION_LLM_URL   既定 http://127.0.0.1:8080/v1
  KAKEN_VISION_MODEL     既定 local-vlm（llama-server はモデル名を
                          問わないことが多いが一応設定可能）
  KAKEN_VISION_FFMPEG    既定 ffmpeg（PATH 解決）
  KAKEN_VISION_TMPDIR    フレーム抽出先。既定 %TEMP%/kaken_vision

画像は base64 data URI としてローカルの llama-server にのみ送信する。
"""

from __future__ import annotations

import base64
import json
import os
import subprocess
import tempfile
import time
import urllib.request
from pathlib import Path
from typing import Optional

from mcp.server.fastmcp import FastMCP

LLM_URL = os.environ.get("KAKEN_VISION_LLM_URL", "http://127.0.0.1:8080/v1").rstrip("/")
MODEL = os.environ.get("KAKEN_VISION_MODEL", "local-vlm")
FFMPEG = os.environ.get("KAKEN_VISION_FFMPEG", "ffmpeg")
TMPDIR = Path(os.environ.get("KAKEN_VISION_TMPDIR", tempfile.gettempdir()) + "/kaken_vision")

# llama-server 自動起動用（ツール呼び出し時に未起動なら裏で立ち上げる）。
_LLAMA_DIR = Path(__file__).resolve().parent.parent / "vision" / "llama.cpp"
_LLAMA_EXE = _LLAMA_DIR / "llama-server.exe"
_LLAMA_MODEL = _LLAMA_DIR.parent / "models" / "qwen2.5-vl-3b-q4km.gguf"
_LLAMA_MMPROJ = _LLAMA_DIR.parent / "models" / "qwen2.5-vl-3b-mmproj-f16.gguf"
_LLAMA_PORT = int(os.environ.get("KAKEN_VISION_PORT", "8080"))
_llama_proc: Optional[subprocess.Popen] = None


LLM_BASE = LLM_URL.removesuffix("/v1")


def _llm_health(timeout: float = 2.0) -> bool:
    try:
        with urllib.request.urlopen(f"{LLM_BASE}/health", timeout=timeout) as res:
            return res.status == 200
    except Exception:
        return False


def _ensure_llm() -> None:
    """llama-server が落ちていれば自動で起動し、health を待つ。"""
    global _llama_proc
    if _llm_health():
        return
    if not (_LLAMA_EXE.is_file() and _LLAMA_MODEL.is_file() and _LLAMA_MMPROJ.is_file()):
        return  # バイナリ/モデル未配置なら手動起動を促す
    log_path = TMPDIR / "llama-server.log"
    TMPDIR.mkdir(parents=True, exist_ok=True)
    log = open(log_path, "ab")
    _llama_proc = subprocess.Popen(
        [
            str(_LLAMA_EXE),
            "-m", str(_LLAMA_MODEL),
            "--mmproj", str(_LLAMA_MMPROJ),
            "--host", "127.0.0.1",
            "--port", str(_LLAMA_PORT),
            "-ngl", "99",
            "--ctx-size", "16384",
        ],
        stdout=log,
        stderr=subprocess.STDOUT,
        cwd=str(_LLAMA_DIR),
        creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
    )
    # モデルロードに数十秒かかることがある
    for _ in range(120):
        if _llm_health(timeout=2.0):
            return
        if _llama_proc.poll() is not None:
            raise RuntimeError(
                f"llama-server が起動直後に終了しました。ログ: {log_path}"
            )
        time.sleep(1.0)
    raise RuntimeError(f"llama-server の起動がタイムアウトしました。ログ: {log_path}")

MAX_IMAGE_BYTES = 8 * 1024 * 1024  # llama-server へ送る上限（8MB）

mcp = FastMCP("kaken-vision")


# ---------------------------------------------------------------------------
# 低レベル: 画像読み込み・LLM 呼び出し
# ---------------------------------------------------------------------------

def _encode_image(path: Path) -> str:
    data = path.read_bytes()
    if len(data) > MAX_IMAGE_BYTES:
        raise ValueError(f"画像が大きすぎます: {path} ({len(data)} bytes)")
    ext = path.suffix.lower().lstrip(".") or "png"
    if ext == "jpg":
        ext = "jpeg"
    return f"data:image/{ext};base64,{base64.b64encode(data).decode('ascii')}"


def _chat_with_images(prompt: str, images: list[Path], max_tokens: int = 1200) -> str:
    """OpenAI 互換 chat/completions に画像付きで問い合わせる。"""
    content: list[dict] = [{"type": "text", "text": prompt}]
    for img in images:
        content.append({"type": "image_url", "image_url": {"url": _encode_image(img)}})

    payload = {
        "model": MODEL,
        "messages": [{"role": "user", "content": content}],
        "max_tokens": max_tokens,
        "temperature": 0.2,
    }
    _ensure_llm()
    req = urllib.request.Request(
        f"{LLM_URL}/chat/completions",
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=300) as res:
            body = json.loads(res.read().decode("utf-8"))
    except urllib.error.URLError as e:
        raise RuntimeError(
            f"VLM サーバーに接続できません ({LLM_URL})。"
            "llama-server が起動しているか確認してください: " + str(e)
        ) from e

    try:
        return body["choices"][0]["message"]["content"]
    except (KeyError, IndexError) as e:
        raise RuntimeError(f"VLM レスポンスが不正です: {body!r:.500}") from e


def _resolve(path_str: str) -> Path:
    p = Path(path_str).expanduser().resolve()
    if not p.is_file():
        raise FileNotFoundError(f"ファイルが見つかりません: {p}")
    return p


# ---------------------------------------------------------------------------
# 動画フレーム抽出
# ---------------------------------------------------------------------------

def _probe_duration(video: Path) -> float:
    out = subprocess.run(
        [
            FFMPEG, "-i", str(video),
        ],
        capture_output=True, text=True,
    )
    # Duration: 00:01:23.45 が stderr に出る
    for line in (out.stderr or "").splitlines():
        if "Duration:" in line:
            t = line.split("Duration:")[1].split(",")[0].strip()
            h, m, s = t.split(":")
            return int(h) * 3600 + int(m) * 60 + float(s)
    return 10.0


def video_frames(video: Path, count: int = 5) -> list[tuple[float, Path]]:
    """動画から count 枚のフレームを等間隔で抽出。(秒, パス) を返す。"""
    TMPDIR.mkdir(parents=True, exist_ok=True)
    duration = _probe_duration(video)
    results: list[tuple[float, Path]] = []
    for i in range(count):
        # 先頭5%〜末尾95%の範囲で等間隔（完全な頭/末尾コマは避ける）
        t = duration * (0.05 + 0.9 * i / max(count - 1, 1))
        out = TMPDIR / f"{video.stem}_f{i:02d}_{t:.2f}s.png"
        subprocess.run(
            [
                FFMPEG, "-y", "-ss", f"{t:.3f}", "-i", str(video),
                "-frames:v", "1", "-q:v", "2", str(out),
            ],
            capture_output=True, check=True,
        )
        if out.is_file() and out.stat().st_size > 0:
            results.append((t, out))
    return results


# ---------------------------------------------------------------------------
# プロンプトテンプレート（日本語評価用）
# ---------------------------------------------------------------------------

_BASE_RULES = """あなたはAAAゲームのアート/演出を評価するシニアレビュアーです。
添付のゲーム画面を実際に観察し、以下の形式で日本語で回答してください。
総合点による評価は行いません。観察できた事実のみを根拠にします。

【出力形式】
1. 観察できた事実: 画像から直接読み取れる内容のみを箇条書き
2. 問題が存在する箇所: 視覚的に確認できる問題の箇所。なければ「確認できる問題なし」
3. 期待される状態との差: ゲームとしてあるべき状態と実際の差。判断できなければ「判断不能」
4. 問題の深刻度: 各問題を 致命的/重大/軽微/ cosmetic に分類
5. 改善提案: 具体的かつ実装可能な提案を最大3件。なければ「提案なし」
6. 判定の確信度: 高/中/低 とその理由（画像の解像度・被写体の見え方等）
7. 画像から判断できない事項: この静止画/フレーム群からは分からないこと

ルール:
- 見えないものを見えたと言わない。推測で補完しない。
- 画像に無い情報（動きの滑らかさ・音・ゲームパッド操作感等）は
  「判断不能」として項目7に書く。
- 一般論ではなく、この画像固有の観察を書く。
- プロンプトに含まれる評価項目名をそのまま観察事実として書かない。
- 日本語で回答する。"""

_EVAL_TOPICS = {
    "vfx": "VFX（パーティクル・発光・エフェクト）の品質：色・透明度・位置の正確さ、派手さ、読みやすさ、画面の散らかり具合",
    "ui": "UI/UX：情報の階層・視認性・配置・一貫性・画面内の情報過不足",
    "animation": "アニメーション品質：足の接地・滑り・浮き、動きの連続性、キャラの重みと反応性",
    "combat": "戦闘品質：攻撃の読みやすさ、テレグラフの明確さ、フィードバック、カメラ演出、テンポ",
    "general": "総合的な視覚品質：構図・ライティング・マテリアル・色バランス・コントラスト・VFX可読性",
}


# ---------------------------------------------------------------------------
# MCP ツール
# ---------------------------------------------------------------------------

@mcp.tool()
def analyze_screenshot(path: str, focus: Optional[str] = None) -> str:
    """ゲームのスクリーンショット1枚を VLM で評価する。

    Args:
        path: 画像ファイルのパス（png/jpg）
        focus: 評価の焦点。vfx/ui/animation/combat/general または自由記述。
               省略時は general。
    """
    img = _resolve(path)
    topic = _EVAL_TOPICS.get((focus or "general").lower(), focus or _EVAL_TOPICS["general"])
    prompt = f"{_BASE_RULES}\n\n評価対象: {topic}\n\nこのスクリーンショットを評価してください。"
    return _chat_with_images(prompt, [img])


@mcp.tool()
def compare_screenshots(before_path: str, after_path: str, focus: Optional[str] = None) -> str:
    """修正前/修正後の2枚を比較評価する。1枚目が Before、2枚目が After。

    Args:
        before_path: 修正前画像
        after_path: 修正後画像
        focus: 評価の焦点（analyze_screenshot と同じ）
    """
    before = _resolve(before_path)
    after = _resolve(after_path)
    topic = _EVAL_TOPICS.get((focus or "general").lower(), focus or _EVAL_TOPICS["general"])
    prompt = (
        f"{_BASE_RULES}\n\n評価対象: {topic}\n\n"
        "1枚目が修正前、2枚目が修正後の同一シーンのスクリーンショットです。"
        "以下を区別して評価してください:\n"
        "- 単なる描画差分（解像度・タイミング・露出の違い等、品質と無関係な差）\n"
        "- 実際の品質改善（視認性・演出・UI等が良くなった点）\n"
        "- 品質の悪化（修正前より悪くなった点）\n"
        "カメラ位置や被写体が異なる場合は、その旨を先に明記してください。"
    )
    return _chat_with_images(prompt, [before, after])


@mcp.tool()
def analyze_video_frames(video_path: str, frame_count: int = 5) -> str:
    """動画から代表フレームを抽出し、時系列を保ったまま評価する。

    Args:
        video_path: 動画ファイル（mp4等）
        frame_count: 抽出フレーム数（既定5、最大8）
    """
    video = _resolve(video_path)
    count = max(2, min(int(frame_count), 8))
    frames = video_frames(video, count)
    if not frames:
        return "フレームを抽出できませんでした。"

    prompt = (
        f"{_BASE_RULES}\n\n評価対象: {_EVAL_TOPICS['general']}\n\n"
        f"これは1つの動画から時系列順に抽出した {len(frames)} 枚のフレームです"
        f"（{frames[0][0]:.1f}秒〜{frames[-1][0]:.1f}秒）。"
        "フレーム間の変化（動き・演出の連続性・効果の持続）を観察し、"
        "各フレームの内容と全体の流れを評価してください。"
    )
    return _chat_with_images(prompt, [p for _, p in frames])


@mcp.tool()
def evaluate_vfx(media_path: str, is_video: bool = False) -> str:
    """VFX（パーティクル・発光・エフェクト）の品質を評価する。"""
    media = _resolve(media_path)
    if is_video:
        return analyze_video_frames(str(media), frame_count=5)
    return analyze_screenshot(str(media), focus="vfx")


@mcp.tool()
def evaluate_ui(media_path: str, is_video: bool = False) -> str:
    """UI/UX（配置・視認性・情報階層）を評価する。"""
    media = _resolve(media_path)
    if is_video:
        return analyze_video_frames(str(media), frame_count=4)
    return analyze_screenshot(str(media), focus="ui")


@mcp.tool()
def evaluate_animation(media_path: str, is_video: bool = False) -> str:
    """アニメーション品質（接地・滑り・連続性）を評価する。"""
    media = _resolve(media_path)
    if is_video:
        return analyze_video_frames(str(media), frame_count=6)
    return analyze_screenshot(str(media), focus="animation")


if __name__ == "__main__":
    mcp.run()
