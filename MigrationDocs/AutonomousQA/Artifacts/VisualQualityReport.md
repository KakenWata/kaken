# Visual Quality Report — KAKEN

評価日: 2025-12-30 / 評価者: 自律QAエージェント
**重要**: 本環境は画像・動画を直接視認できない。以下の評価は
`tools/analyze_capture.py` の定量メトリクス（輝度・彩度・色度ヒストグラム・
黒画素率・コマ間差分）とソースコード照合に限定される。
「目視必須」の項目はスコアを付けず「評価不能」とする。

## スコアサマリ（100点満点・根拠ある項目のみ）

| 分野 | スコア | 根拠 |
|---|---|---|
| 技術品質（ログ・ビルド・テスト） | 92 | cargo check クリーン、244テスト全パス、panic 0件、警告17→8件 |
| VFX定量品質 | 78 | HDR発光ピークは十分（skill white_max=19909）。ただし guard/landing/dust/debris は黒背景でほぼ不可視（設計意図の範囲か要目視） |
| 戦闘品質（コードレベル） | 85 | JUST回避スローモーション未配線→修正済。Charge壁抜け→修正済。パリィ予測音+4dB済 |
| UI品質 | 評価不能 | 画面PNGは取得済みだが目視不可。メトリクス上は title/battle/pause/settings 全て正常レンジ |
| アニメーション品質 | 評価不能 | 動画は取得済みだがコマ評価不可 |
| ドラゴンAI品質 | 評価不能 | 行動ログは確認できるが「単調さ」は動画評価が必要 |

## 定量評価の詳細

### 1. パーティクル発光（黒背景診断キャプチャ）

- `skill.mp4`: white_max=19909 — Bloom閾値を大きく超えるピークあり。HDR_BOOST(1.45)＋Bloom ON（settings.ron修正後）で「光る」条件は満たす
- `breath.mp4`: gold_max=4424 — ドラゴンブレスの金色成分が明確に分離検出できる
- `hit_ice.mp4`: white_max=6160 — ヒット閃光は十分
- `guard.mp4`: white_max≤2206 — シアンの薄い上昇粒子。**意図的な控えめ設計の可能性**。ガードは「常時出ると邪魔」なので弱めは妥当。要目視
- `landing_ring.mp4`/`dust.mp4`/`debris.mp4`: 白画素ほぼ0 — これらは `AlphaMode::Blend` の暗色煙/破片で、発光系ではない。**黒背景診断では不可視になるのが正常**。ゲーム内（明るい闘技場）での見え方は評価不能

### 2. ドラゴンテレグラフ（parry_bite.mp4 コマ分析）

- フレーム9-10: gold≈22034（テレグラフ中のオリジングロー点灯を確認）
- フレーム14-15: white≈22127（パリィ/被弾のインパクト閃光）
- フレーム24-32: gold≈18000-20000持続（次のテレグラフ or 継続発光）
- → **OriginGlowが実際にフレームへ描画されていることを定量確認済み**

### 2b. 全技オリジングロー検証（dragon_after_fix_*.mp4）

修正後ビルドで全5技を再撮影。全動画で gold 成分を検出:
bite=2015 / breath=2176 / charge=2842 / swoop=2274 / tail_sweep=5603。
技ごとの発光部位（頭/頭/後肢/胸/尾先端）全てでグローが機能している。

### 3. 画面キャプチャ

- battle.png: lum=126.2 で適正露出。sat=0.09% は低いが、闘技場の石造り＋青空系の画面ではあり得る範囲。**彩度不足が「のっぺり」に見えるかは要目視**
- pause.png: black=22.8% — ポーズ暗転として正常

## 今セッションで実施した改善（修正→再検証）

| # | 問題 | 修正 | 検証 |
|---|---|---|---|
| 1 | `ENABLE_SLOWMO_ON_JUST_DODGE=true` なのに `trigger_slow_mo` が一度も呼ばれず、JUST回避が旧式の全停止(0.18s)のみだった（デッドコード化した設計意図） | `hit_stop.rs` に `trigger_just_dodge` 追加。`attack.rs` の2箇所（通常攻撃ゾーン/Swoop着地）を置換。スローモ有効時は 0.34s@0.22倍速 | ユニットテスト追加・パス。`cargo test` 244件全パス |
| 2 | `wall_safe_lunge_distance` が実装済みだが未呼出 → Charge突進が壁を貫通する可能性 | 新システム `clamp_dragon_lunge_distance` を追加し `update_dragon_lunge` 直前に登録（B0001回避のため分離）。初回ティックで距離をクランプ | ドラゴン戦統合テスト（`dragon_battle_on_flat_ground`）に組込み・パス。実機スモーク実行中 |
| 3 | コンパイラ警告17件（未使用import/変数/再export） | `character.rs`/`mod.rs` の未使用再export整理、`handle_parry` の未使用 `vfx_events` 除去 | 警告 17→8件。残り8件は全て「将来のアニメーション/ブレイク機能用に意図的に残置」の設計上のデッドコード |

## 未解決・評価不能

- **全ての見た目評価**: 画像非対応環境のため「実際に綺麗か」は未検証。After/ のキャプチャは取得済みなので、ユーザー環境で `Artifacts/After/` と `Before/` を見比べてほしい
- `ENABLE_DRAGON_COMBO_CHAINS` 未実装（Phase2/3の2連撃）。設計変更を伴うため今夜は見送り→バックログP2
- `DefenseResultKind::InterruptSuccess/BreakTriggered`、`HIT_STOP_ON_BREAK_SECS` 未使用 — ブレイク/EXECUTIONウィンドウ未実装に伴うもの。同上
- `PARRY_STAMINA_REGEN_*` エイリアス定数未使用 — パリィスタミナ自然回復が未実装か、COMBAT_STAMINA_REGENで代替済みか要確認（バックログP3）
