# Capture Manifest — KAKEN 自動キャプチャ成果物一覧

撮影環境: Windows / Bevy 0.19 dev プロファイル (`target/debug/kaken.exe`)
解析ツール: `tools/analyze_capture.py`（ffmpeg + PIL による輝度・色度・黒画素率・コマ間差分の定量抽出）

> 注記: 本セッションの実行環境では画像・動画をエージェントが直接視認できない
> （画像入力非対応）。そのため本マニフェストの評価は
> **定量メトリクス＋ソースコード照合**に基づく。目視が必要な項目は
> VisualQualityReport.md で「評価不能」と明記する。

## 1. 静止画キャプチャ（`KAKEN_CAPTURE=1`、2025-12-30 10:35 実行）

| ファイル | シーン | 解像度 | 主なメトリクス |
|---|---|---|---|
| `captures/screens/01_title.png` | タイトル | 1920x1080 | lum=174.8（明るい。意図的なネオン調） |
| `captures/screens/02_battle.png` | バトル中 | 1920x1080 | lum=126.2, sat=0.09%（彩度低め・要目視） |
| `captures/screens/03_pause.png` | ポーズ | 1920x1080 | lum=36.1, black=22.8%（暗転オーバーレイ。正常） |
| `captures/screens/04_settings.png` | 設定 | 1920x1080 | lum=27.8（暗いUI。正常範囲かは要目視） |

Before/ に PNG をコピー済み（`Artifacts/Before/`）。

## 2. パーティクル単体キャプチャ（`KAKEN_CAPTURE=1` → `captures/particles/`）

黒背景＋シーン非表示でエフェクトのみを撮影する診断モード。
輝度が低いのは「黒背景に小さな発光粒子」という撮影条件のためで、
ゲーム内での見え方とは異なる点に注意。

| ファイル | エフェクト | white_max | gold_max | 評価 |
|---|---|---|---|---|
| `hit_ice.mp4` / `01_hit_ice.png` | アイスヒット | 6160 | - | 十分な発光ピーク |
| `skill.mp4` / `03_skill.png` | スキル | 19909 | - | 最大級の発光 |
| `parry_ring.mp4` | パリィリング | 高（ring_burst） | - | 複合レイヤーで成立 |
| `breath.mp4` / `08_breath.png` | ドラゴンブレス | 9419 | 4424 | 金色が明確に検出 |
| `hit_player.mp4` | 被弾 | 中 | - | 要目視 |
| `guard.mp4` | ガード | ≤2206 | - | 控えめ（シアン薄粒。意図的か） |
| `landing_ring.mp4` | 着地リング | ≈0 | ≈0 | **Blend・低輝度の砂煙リング。黒背景ではほぼ不可視＝設計通りの可能性大** |
| `debris.mp4` | メッシュ破片 | ≈0 | - | 非発光メッシュ。黒背景では不可視＝正常 |
| `dust.mp4` | 砂埃 | ≈0 | - | 同上（煙系は暗色） |

## 3. 動作キャプチャ（`captures/movement/`）

| ファイル | 内容 | サイズ |
|---|---|---|
| `walk.mp4` | 歩行 | 18MB |
| `run.mp4` | 走行 | 9.7MB |
| `jump.mp4` | ジャンプ | 2.1MB |
| `land.mp4` | 着地 | 1.3MB |

フレーム抽出済み: `Artifacts/Reports/frames_20251230/`（skill_a/b, dragon_bite, parry_bite 各3-6コマ）。

## 4. ドラゴン戦キャプチャ（`KAKEN_DRAGON_CAPTURE=1`）

- 既存（Before相当）: `captures/parry_bite.mp4`, `parry_tail_sweep.mp4`, `dodge_*.mp4` 等 → `Artifacts/Before/` にコピー済み
- 修正後（After）: `KAKEN_CAPTURE_TAG=after_fix` で全5技を撮影・エンコード済み
  → `Artifacts/After/dragon_after_fix_{bite,breath,charge,swoop,tail_sweep}.mp4`
  （各0.9〜2.0MB。フレーム連番PNGはエンコード後に自動削除される仕様）

### After定量メトリクス（analyze_capture.py）

| ファイル | lum_avg | gold_max | gold_avg | white_max | black% |
|---|---|---|---|---|---|
| dragon_after_fix_bite.mp4 | 68.9 | 2015 | - | 256 | 40.8 |
| dragon_after_fix_breath.mp4 | 63.5 | 2176 | - | 155 | 40.8 |
| dragon_after_fix_charge.mp4 | 66.7 | 2842 | 1601 | 199 | 42.4 |
| dragon_after_fix_swoop.mp4 | 64.4 | 2274 | - | 197 | 52.5 |
| dragon_after_fix_tail_sweep.mp4 | 68.8 | 5603 | - | 249 | 41.2 |

- 全技で gold 成分を検出 → **OriginGlow が全5技で描画されている**ことを定量確認
- TailSweep が最大（gold_max=5603）— 尾先端グローの視認性が高い
- black≈40-52% は黒空診断モードのため正常

## 5. 評価不能項目（画像非対応環境のため）

以下は本環境では判定不可。ユーザーの目視確認が必要:

- VFXの「安っぽさ」「光の自然さ」（定量指標のみで判断）
- アニメーションの足滑り・接地・ブレンド品質
- UIの配置・統一感・情報過不足
- 戦闘の読みやすさ（パリィタイミングの視認性）
- ドラゴン行動の単調さ（動画の時間軸評価）

## 第2セッション追記（2026-12-30）

- `captures/dragon_{bite,breath,charge,swoop,tail_sweep}.mp4`
  をコンボチェイン実装＋B0004修正を含む新ビルドで再生成。
  ドラゴンキャプチャは各技を個別強制再現するため Phase1 のみ。
  コンボチェイン（Phase2/3限定）は selftest ログで発火確認済みだが
  動画化は未実施（専用シナリオが必要）。
- `KAKEN_FPS_LOG=1` により `target/dev-release` の性能ログを取得
  （PERFORMANCE_BASELINE.md 参照）。
