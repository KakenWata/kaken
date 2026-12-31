# 改善バックログ（優先度付き）

## P0（進行・基本操作を妨げる）
- なし（現時点で未解決のP0は確認されず）

## P1（戦闘体験・視認性に大きな影響）
- [x] パリィ予測音の可聴性 → `PARRY_CUE_EXTRA_GAIN_DB` で対応。
      **要ユーザー実機確認**: それでも聞こえなければ別原因を再調査
- [ ] OriginGlow / パーティクルの見た目微調整 → 実機目視が必須。
      `origin_glow.rs` の `ring_scale()`/`PointLight` 強度、
      `FX_HDR_BOOST`(particles.rs) が調整ノブ

## P2（品質・演出・構造）
- [ ] B0004 警告の根本原因調査（entity 再利用/dangling ChildOf の
      可能性）。`debug` feature で entity 名を出して発生源を特定する
      のが第一歩。子リークが実在すれば長時間プレイで劣化する
- [ ] 樽破壊の実機確認（GLTF 経路はテスト未カバー。
      実際に木箱を6個壊すプレイで panic/見た目を確認）
- [ ] ポジショナルオーディオ（known-issues: 音量系再設計が前提）
- [ ] ドラゴンGLBアニメーション素材（外部待ち）

## P3（最適化・細部）
- [ ] `update_telegraph_markers` の per-frame Vec 確保を SmallVec/配列化
- [ ] CPU プロファイル（cargo flamegraph）未実施
- [ ] 長時間プレイのメモリリーク監視

## 追加分（視覚PDCAセッション 2026-12-30 深夜）

### 完了
- [x] JUST回避スローモーション未配線 → `trigger_just_dodge` 実装（PDCA-5）
- [x] Charge突進の壁貫通 → `clamp_dragon_lunge_distance` 実装（PDCA-6）
- [x] コンパイラ警告整理 17→8件（PDCA-7）

### 新規発見
- [ ] P2: `ENABLE_DRAGON_COMBO_CHAINS` 未実装 — Phase2/3の2連撃チェーン。
      ボス戦の単調さ解消に直結するが行動パターン設計を伴う大きめの変更。
      `DragonAct` の未使用バリアント（Idle/Telegraph/Stagger/Recover）と
      合わせて GLB アニメ導入時に設計するのが安全
- [ ] P2: ブレイク/EXECUTIONウィンドウ未実装 —
      `DefenseResultKind::InterruptSuccess/BreakTriggered`、
      `HIT_STOP_ON_BREAK_SECS`、`INTERRUPT_BREAK_GAIN` が全て未使用。
      パリィ連携の中核機能なので優先度は高いが設計変更を伴う
- [ ] P3: `PARRY_STAMINA_REGEN_PER_SEC/DELAY` エイリアス定数が未使用。
      パリィスタミナの自然回復が `COMBAT_STAMINA_REGEN_*` で
      代替済みなら定数自体を整理、未実装なら回復処理の確認が必要
- [ ] P3: `TelegraphTimingRing.kind` フィールドが未読
      （現状 Parryable のみでスポーンするため実害なし。将来
      Interruptible/Unparryable でもリングを出す場合に活用）

## 第2セッション完了分
- [x] `ENABLE_DRAGON_COMBO_CHAINS` → Phase2/3コンボチェイン実装・実機検証済み
- [x] B0004警告 → 根本原因特定（InheritedVisibility継承断絶）・修正・0件確認
- [x] パフォーマンス計測基盤（KAKEN_FPS_LOG）＋probe間引き等の最適化
- [x] JUST回避スローモーション → `trigger_just_dodge` 配線済み（前セッション）
  ＋ 発火ログ追加で実機検証可能に

## 残バックログ（更新）
- [ ] P2: ブレイク/EXECUTIONウィンドウ未実装（設計変更を伴う大物）
- [ ] P2: 樽破壊・コンボチェイン・JUST回避の実機目視/体感確認
- [ ] P3: JUST回避を自動再現するキャプチャ経路
      （parry_capture に「着弾直前回避」シナリオ追加）
- [ ] P3: `PARRY_STAMINA_REGEN_*` エイリアス定数の整理判断
- [ ] P3: `update_telegraph_markers` の per-frame Vec 確保（小規模）
- [ ] P3: 長時間プレイのメモリ監視（30分+）
- [ ] P3: リリース(maxperf)プロファイルでの最終性能計測
