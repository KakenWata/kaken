# Visual PDCA 2.0 — 設計書

## 目的

ローカル VLM（Qwen2.5-VL-3B + llama.cpp + kaken-vision MCP）を使い、
KAKEN の視覚的品質を「発見→原因調査→修正→再撮影→再評価→比較」の
自律 PDCA で継続改善する。最大3サイクル/セッション。

## 絶対条件（既存資産の維持）

- Qwen2.5-VL-3B-Instruct / llama.cpp Vulkan / llama-server localhost:8080
- `tools/vision_mcp/server.py` と6ツール（`analyze_screenshot` /
  `compare_screenshots` / `analyze_video_frames` / `evaluate_vfx` /
  `evaluate_ui` / `evaluate_animation`）は変更しない
- `.devin/mcp_config.local.json` は Git 管理外のまま維持
- 外部有料 API・モデル変更は行わない

## 評価フォーマット（信頼性向上）

3B モデルは総合点が 9〜10 に張り付くため、総合点評価を廃止し
以下の7項目構造を基本とする（server.py のプロンプトに実装済み）:

1. 観察できた事実（画像から直接読み取れる内容のみ）
2. 問題が存在する箇所
3. 期待される状態との差（判断不能なら「判断不能」）
4. 問題の深刻度（致命的 / 重大 / 軽微 / cosmetic）
5. 改善提案（最大3件・実装可能なもの）
6. 判定の確信度（高/中/低 + 理由）
7. 画像から判断できない事項

ルール:
- 画像から確認できない情報を推測で補完しない
- VLM のスコアだけで改善成功を決めない。観察事実を優先する
- 根拠のない評価は採用しない。判断できなければ「判定不能」
- VLM の誤認識は `FailedEvaluations.md` に記録する
- FPS/メモリ等の性能判断は実測値のみを使う

## シナリオ再現性の棚卸し（2026-12-30 時点）

| シナリオ | 再現手段 | 状態 |
|---|---|---|
| タイトル/バトル/ポーズ/設定 UI | `KAKEN_CAPTURE` → `captures/screens/*.png` | 可 |
| パーティクル各種 | `KAKEN_CAPTURE` → `captures/particles/*` | 可 |
| 移動（walk/run/jump/land） | `KAKEN_CAPTURE` → `captures/movement/*.mp4` | 可 |
| スキル発動 | `KAKEN_CAPTURE` → `captures/skill_*.mp4` | 可 |
| プレイヤー攻撃各種 | `KAKEN_ATTACK_CAPTURE` → `captures/attack/` | 可 |
| ドラゴン全5技 | `KAKEN_DRAGON_CAPTURE` → `captures/dragon_*.mp4` | 可 |
| パリィ成功（bite/tail_sweep） | `KAKEN_PARRY_CAPTURE` → `parry_*.mp4` | 可 |
| 回避（breath/charge/swoop） | `KAKEN_PARRY_CAPTURE` → `dodge_*.mp4` | 可（JUST は後述） |
| **JUST Dodge 成功** | `KAKEN_PARRY_CAPTURE` + `KAKEN_FORCE_JUST_DODGE=1` | **今回追加** |
| コンボチェイン（Phase2/3） | なし（乱数発火・再現困難） | 未整備 |
| Break / Execution | なし（機能自体が未実装） | 未整備 |
| ボス撃破 | なし（HP補完システムが撃破を防ぐ） | 未整備 |

### KAKEN_FORCE_JUST_DODGE（今回追加したデバッグ環境変数）

`src/gameplay/debug_flags.rs` に `force_just_dodge_enabled()` を追加し、
`damage.rs` の JUST 判定で「プレイヤーが回避中の攻撃ヒット」を
タイミング窓に関係なく JUST 回避として扱う。

- 目的: JUST 回避の**視覚演出**（"JUST DODGE!" ポップアップ・
  0.34s@0.22x スローモーション・リアクターゲージ）を決定論的に
  キャプチャするため。窓判定ロジック自体はユニットテスト済み
- 通常プレイでは絶対に設定しないこと（環境変数未設定時は無効）

## 比較評価の条件統一

before/after 比較では以下を揃える:

- 同一シナリオ・同一 env フラグ（`KAKEN_PARRY_CAPTURE` 等）
- 同一解像度・同一グラフィック設定（settings.ron 固定）
- 同一カメラワーク（キャプチャ側がカメラを直接制御するため自動的に一致）
- 動画は `analyze_video_frames` / `compare_screenshots` で
  代表フレームを抽出して比較。単なるフレーム差分と品質改善を区別する

## PDCA サイクル記録

各サイクルの詳細は `VisualPDCA_Results.md` と
`VisualEvaluationHistory.md` に記録する。
失敗・誤認識・判断不能は `FailedEvaluations.md` に記録する。
