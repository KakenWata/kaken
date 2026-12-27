# ドラゴンAI 改善ロードマップ

> 作成日: 2026-12-25

---

## 優先度分類

| ラベル | 意味 |
|---|---|
| 🔴 Critical | ゲームとして機能しない / 重大なバグ |
| 🟠 Major | 行動品質に直接影響・早期着手推奨 |
| 🟡 Minor | 改善余地あり・着手は状況次第 |
| 🔵 Polish | 外部素材待ちまたは後回し可 |

---

## 🔴 Critical バグ（現時点なし）

調査の結果、ゲームとして機能しなくなる重大バグは発見されなかった。

---

## 🟠 Major 行動問題

### M-1. 旋回速度が全状況固定

**根拠:** `DRAGON_FACING_TURN_SPEED = 3.0 rad/s` はコード内定数。`DragonBehaviorProfile` に含まれていない。

**問題:** 高速接近中（7 m/s）や大きな角度変化が必要な場面で、旋回が追いつかない可能性がある。逆に近距離では 3.0 rad/s が速すぎてスナップに見える可能性がある。

**推奨解決策:**
```rust
// DragonBehaviorProfile に追加
pub turn_speed: f32,          // 通常時 rad/s（例: 2.5）
pub turn_speed_combat: f32,   // 攻撃中 rad/s（例: 4.0）
```
状態（Idle/Telegraph/Attack）によって使い分ける。

**実装コスト:** 低  
**回帰リスク:** 低（旋回が遅くなるケースに注意）  
**ファイル:** `src/gameplay/dragon/presentation.rs`, `src/gameplay/dragon.rs`

---

### M-2. ポーズ中に orbit_phase が進む

**根拠:** `steering.rs::plan_dragon_steering()` が `time.elapsed_secs()` を `orbit_time` に使用。ポーズ中は `PauseMenuState.open` チェックで早期リターンするため移動は起きないが、次フレームの `orbit_time` はポーズ中も進んでいる。

**問題:** ポーズ解除直後に旋回方向が突然変わる可能性がある。

**推奨解決策:**
```rust
// Time<Virtual> を使う（ポーズで止まる）
// または orbit_phase をコンポーネントに持ち、ポーズ中は進めない
```

**実装コスト:** 低  
**回帰リスク:** 低  
**ファイル:** `src/gameplay/dragon/steering.rs`

---

### M-3. デバッグ HUD の情報不足

**根拠:** `dragon_debug.rs` の現在の表示項目は状態・タイマー・フェーズ・接地タイマーのみ。

**問題:** AIが「なぜその攻撃を選んだか」「なぜその方向を向いているか」が分からない。

**推奨追加項目:**
- プレイヤーとの水平距離
- 移動方向（desired vs actual）
- 旋回速度・角度差
- recent_acts（直近 2 技）
- stagger_cooldown
- 現在の攻撃重み（Breath/Charge/TailSweep/Bite/Swoop の比率）

**実装コスト:** 低  
**ファイル:** `src/menu/hud/dragon_debug.rs`, `src/gameplay/dragon/behavior.rs`

---

## 🟡 Minor 行動問題

### m-1. 接地タイマー中の「完全静止」が不自然

**根拠:** `steering.rs` で `grounded_timer > 0` なら `plan.step = Vec3::ZERO`。

**問題:** 地上攻撃後に何秒か完全に静止するため、テレグラフから攻撃・回復・余韻まで 1 フレームも水平移動しない。これは「脚アニメなし」との兼ね合いで意図的だが、実 GLB が揃ったら見直す必要がある。

**推奨解決策:**  
実 GLB 配置後に `grounded_dwell` の値を調整し、小さなステップ移動（例: 0.5 m/s のゆっくりした接地移動）を検討する。現状では手を加えない。

**実装コスト:** 中（GLB 揃えてから）  
**ファイル:** `src/gameplay/dragon/steering.rs`

---

### m-2. orbit_turn_period (6s) が短すぎる可能性

**根拠:** 周回方向が 6 秒ごとに変わる。短い戦闘では 1 度も反転しない可能性もあるが、長い戦闘では毎分 10 回反転する。

**問題:** プレイヤーから見ると「急に方向転換した」と感じる。

**推奨解決策:**  
`orbit_turn_period` を 10〜15 秒に延ばし、`orbit_inward_variation` のサイン波で自然な変化を出す。現在の値は `DragonBehaviorProfile` にあるので調整のみ。

**実装コスト:** 極低（定数調整）  
**ファイル:** `src/gameplay/dragon.rs`

---

### m-3. approach_speed (7.0 m/s) が fast すぎる可能性

**根拠:** 遠距離でドラゴンが 7 m/s で突進するように接近する。

**問題:** 距離が一気に縮まることでテレグラフとの距離感が合わない場合がある。

**推奨解決策:**  
5.0〜6.0 m/s に下げるか、距離に応じてゆっくり変化させるランプを追加する。

**実装コスト:** 極低（定数調整）  
**ファイル:** `src/gameplay/dragon.rs`

---

## 🔵 Polish（外部素材待ち・後回し）

### p-1. 実 GLB アニメーション整備

**状態:** 外部素材待ち（AGENTS.md 既知の問題）  
**詳細:** `idle/telegraph/breath/charge/tail_sweep/recover/stagger` の 7 本 + 攻撃バリエーション。  
**注意:** `dragon.glb` 本体にも最低 1 本必要。

---

### p-2. アニメーション速度と実速度の整合

**状態:** GLB 素材が揃ってから検討  
**詳細:** `SYNC_ANIMATION_SPEED_TO_MOVEMENT` フラグあり。GLB の walk クリップのステップ長に合わせて、移動速度かアニメーション再生速度を調整する。

---

### p-3. walk → run → idle のブレンドツリー

**状態:** Bevy 0.19 の AnimationGraph では可能だが GLB 素材依存  
**詳細:** 速度ブレンドによる移動品質向上。現状プロシージャルアニメーションは速度応答なし。

---

### p-4. ユーティリティベース行動選択の検討

**状態:** 将来検討  
**詳細:** 現行の重み付きランダム + コンテキスト補正は十分機能しているため、今すぐ BehaviorTree や Utility AI へ切り替える必要はない。
技が増えたり（タックル・範囲叫び等）、状況判断が複雑になったら検討する。

---

## 実装順序の推奨

```
1. M-3: デバッグ HUD 拡張（調査のための視認性確保が最優先）
2. M-2: ポーズとの整合（バグ修正・リスク低）
3. M-1: 旋回速度の状況別設定（Profile に追加・実装低コスト）
4. m-2: orbit_turn_period の調整（定数変更のみ）
5. m-3: approach_speed の調整（定数変更のみ）
6. p-1 ～ p-4: GLB 素材が揃ってから
```

---

## 変更不可能な設計（今後も維持）

AGENTS.md の原則および `original_dragon_behavior_profile.md` §「変えない性格上の約束」より：

1. 攻撃の前に読める予兆がある
2. テレグラフ後の回避を追尾で無効にしない（locked_target は固定）
3. 飛行は戦術であり、長距離安全砲台にしない
4. 攻撃性が上がっても回復・反撃窓をなくさない
5. 新演出は ON/OFF 可能にする（`constants.rs` の const bool パターン）
