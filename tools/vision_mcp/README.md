# kaken-vision — KAKEN 視覚評価 MCP サーバー

Devin Local (Devin CLI) に登録された MCP サーバー。
KAKEN のスクリーンショット・動画フレームを**ローカル VLM**
（llama.cpp `llama-server` + Qwen2.5-VL-3B）に送り、
構造化された日本語の評価結果を返す。**外部 API には一切送信しない。**

## 構成

```
tools/
  vision/
    llama.cpp/          # llama.cpp b13810 Vulkan ビルド (GitHub Releases)
    models/
      qwen2.5-vl-3b-q4km.gguf          # ~1.9GB
      qwen2.5-vl-3b-mmproj-f16.gguf    # ~1.3GB
  vision_mcp/
    server.py           # MCP サーバー本体 (Python + mcp<2)
    test_frames/        # PoC で使った評価対象フレーム
```

## MCP 登録

`.devin/mcp_config.local.json`（Git 管理外）に登録済み:

```json
{
  "mcpServers": {
    "kaken-vision": {
      "command": "python",
      "args": ["C:\\Rust\\kaken\\tools\\vision_mcp\\server.py"],
      "transport": "stdio"
    }
  }
}
```

手動登録: `devin mcp add kaken-vision -- python C:\Rust\kaken\tools\vision_mcp\server.py`

## ツール一覧

| ツール | 機能 |
|---|---|
| `analyze_screenshot` | 画像1枚を評価。`focus` = vfx/ui/animation/combat/general |
| `compare_screenshots` | Before/After 2枚を比較評価 |
| `analyze_video_frames` | mp4 から等間隔フレーム抽出（最大8枚）して時系列評価 |
| `evaluate_vfx` / `evaluate_ui` / `evaluate_animation` | 上記のプリセット |

全ての評価は「観察事実 / 評価(10点) / 問題点 / 改善提案」の
日本語構造化フォーマットで返る。画像に無いものは評価しないよう
プロンプトで指示済み。

## llama-server の起動

**自動起動対応済み**: ツール呼び出し時に `/health` が落ちていれば
`server.py` が `llama-server.exe` を裏で起動し、health を最大120秒待つ。

手動起動する場合:

```powershell
cd C:\Rust\kaken\tools\vision\llama.cpp
.\llama-server.exe -m ..\models\qwen2.5-vl-3b-q4km.gguf `
  --mmproj ..\models\qwen2.5-vl-3b-mmproj-f16.gguf `
  --host 127.0.0.1 --port 8080 -ngl 99 --ctx-size 16384
```

## 環境変数

| 変数 | 既定 | 説明 |
|---|---|---|
| `KAKEN_VISION_LLM_URL` | `http://127.0.0.1:8080/v1` | OpenAI 互換エンドポイント |
| `KAKEN_VISION_MODEL` | `local-vlm` | リクエストの model 名 |
| `KAKEN_VISION_FFMPEG` | `ffmpeg` | ffmpeg パス |
| `KAKEN_VISION_TMPDIR` | `%TEMP%/kaken_vision` | 抽出フレーム置き場 |
| `KAKEN_VISION_PORT` | `8080` | llama-server ポート |

## 動作確認済み（2026-12-30）

- `analyze_screenshot` (tail_sweep.png / charge.png): ドラゴン・
  テレグラフ円・UI の存在を正しく言及
- `analyze_video_frames` (dragon_after_fix_tail_sweep.mp4, 4枚):
  フレーム間のドラゴンの動きを認識
- RTX 3060 Ti (8GB) で Vulkan offload、応答 ~20-25秒/枚
  （初回はプロンプト処理で更に時間がかかる）

## 既知の限界

- **3B モデルのため評価は粗い**: 大まかなシーン把握と
  明確な視覚要素の検出はできるが、細かい美的批評・
  ハルシネーション（プロンプト語の鸚鵡返し）が混じる。
  スコアは参考値として扱い、最終判断は人間が行うこと。
- 高精度化するなら `Qwen2.5-VL-7B-Instruct` Q4_K_M
  （~5.6GB、8GB VRAM では部分オフロードで低速になる見込み）
  や外部 API（Gemini 無料枠等、要ユーザーの API キー）への
  切替を検討。`KAKEN_VISION_LLM_URL` を変えるだけで差し替え可能。
- llama-server はローカルのみで待ち受け。APIキー不要・課金なし。
