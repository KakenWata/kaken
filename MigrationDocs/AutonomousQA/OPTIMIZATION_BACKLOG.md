# OPTIMIZATION_BACKLOG — パフォーマンス最適化バックログ

## 実施済み

- [x] `KAKEN_FPS_LOG` を `show_perf_overlay=false` でも有効化し、
      frame_ms/cpu/proc_mem/gpu_alloc をログ出力（`menu/hud/perf.rs`）
      → 計測パイプラインの確立。オーバーレイOFF時のコストはゼロのまま
- [x] `probe_dragon_skinned_mesh_clearance` 60Hz→10Hz 間引き
      （`dragon/presentation.rs`）— 全ジョイント×8コーナーの
      グローバルトランスフォーム計算＋9レイを削減
- [x] `ensure_dragon_skinned_mesh_bounds` に `is_empty()` 早期return
      — 初期化後の毎フレーム階層走査をスキップ
- [x] `update_telegraph_markers` 等の残りの小さな毎フレームVec確保は
      規模が小さいため意図的に未着手（ミッションの
      「小さな最適化を乱発しない」方針）

## 計測結果（dev build, ドラゴン戦セルフテスト, no-vsync）

| | Before | After |
|---|---|---|
| FPS avg | 101.9 | 103.2 |
| FPS p5 | 75.9 | 78.0 |
| CPU avg | 268.6% | 268.4% |
| proc_mem | ~1186MiB | ~1219MiB（リークなし） |

→ 有意なボトルネックは確認されず。60fps目標に十分な余裕。

## 未着手・今後の候補

- [ ] **リリースビルドでの再計測**: dev(opt-level=1)の数値は
      リリースより保守的。`cargo build --release`（約7分）後に
      同一シナリオで計測し、絶対値を記録する価値あり
- [ ] **1% low / フレーム時間スパイクの分析**: min 9.1fps は
      ロード時ヒッチ。ゲームプレイ中のスパイク分布を
      frame_ms ログから解析する余地あり
- [ ] **draw call / entity count の計測**: Bevyの
      `RenderDiagnosticPlugin`/`info` 系で未計測。
      GPU側（overdraw・透明パーティクル）が支配的なら
      VFX LOD の検討へ
- [ ] **長時間メモリ監視**: 2分計測ではリークなし。
      30分+の連続プレイでの proc_mem 推移は未検証
- [ ] **アセットサイズ監査**: GLB/テクスチャ/音声の容量棚卸しは未実施
      （`assets_quarantine/` の整理状況を含む）
- [ ] **ビルド時間**: dev差分 1m40s-2m25s、release差分 約7分。
      sccache 設定済み。大幅短縮の余地は薄い
