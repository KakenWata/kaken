# ドラゴンAI 行動設計書

> 作成日: 2026-12-25

---

## 1. コンセプト

このドラゴンは「炎で距離を支配し、相手が離れれば踏み込んで狩場を取り戻す」闘技場の捕食者。
長距離から安全に攻撃し続ける砲台でも、予兆なしに連続で飛び込む敵でもない。

詳細は [`docs/dragon_ai/research/original_dragon_behavior_profile.md`](../dragon_ai/research/original_dragon_behavior_profile.md) を参照。

---

## 2. 現在の行動選択ロジック（確認済み）

`behavior.rs::attack_weights()` が重み付きランダム選択を行う。入力は以下の通り。

### 入力と効果

```
入力: phase (1/2/3), distance_to_player, player_height_delta, player_speed, recent_acts[2], profile
出力: [Breath, Charge, TailSweep, Bite, Swoop] の重み配列
```

選択の具体的な調整については [`audit.md`](audit.md) §4 を参照。

### 設計の制約（意図的に外した機能）

以下は意図的に実装しない：

- **攻撃中のホーミング**: テレグラフで対象を固定し、回避可能性を保証する
- **NavMesh**: 既存のヒゲレイ回避で十分。複雑な経路探索は過剰
- **複数体の生態**: 現状 1 体のボス戦を前提とする

---

## 3. 行動の流れ（Telegraph-Attack-Recover サイクル）

```
Idle
  ↓ cooldown_timer ≤ 0 になると
  → select_attack_pattern() で重み付き抽選
  ↓ 選択
Telegraph(act)
  ↓ 予兆マーカー生成・SE 再生（spawn_dragon_attacks が1回だけ実行）
  ↓ state_timer 秒経過
Attack(act)
  ↓ 攻撃実体生成（spawn_dragon_attacks が1回だけ実行）
  ↓ state_timer 秒経過
Recover
  ↓ state_timer 秒経過（この間 grounded_timer が残っていれば接地維持）
Idle
  ↓ cooldown_timer 秒待機後、次の攻撃へ
```

Stagger はどの状態からでも割り込む（`update_dragon_stagger`）。

---

## 4. ボスフェーズと攻撃性

| HP | フェーズ | クールダウン倍率 | 特殊挙動 |
|---|---|---|---|
| >50% | 1 | ×1.0 | なし |
| 25〜50% | 2 | ×0.85 | なし |
| <25% | 3 | ×0.70 | Breath が 3 方向に拡散（±0.25 rad） |

`phase_aggression = [1.0, 1.15, 1.3]` を cooldown_scale に掛けることで、フェーズが上がるほどクールダウンが短くなる。

---

## 5. 怯み（Stagger）システム

`update_dragon_stagger` が毎フレーム監視。

### 怯み発生条件

通常怯み（確率あり）:
- HP が前フレームより減少した
- stagger_cooldown ≤ 0
- 現在 Stagger 中でない
- 乱数 < STAGGER_CHANCE (0.35)

**ブレイクゲージ怯み（確定）:**
- `character.break_gauge >= BREAK_GAUGE_MAX` を満たした場合に確定怯み

**割り込み怯み（確定・テレグラフ限定）:**
- Breath または Charge のテレグラフ中（青予兆）に被弾した場合、確率なしで即怯み

### 怯み中の処理

- DragonLunge・DragonSwoop コンポーネントを即時除去（攻撃を中断）
- telegraph_done/attack_done をリセット
- stagger_cooldown = 5.0s で再発動を抑制

---

## 6. 接地管理

地上攻撃（Charge/TailSweep/Bite/Swoop）のテレグラフ開始時:

```
grounded_timer = telegraph_duration + attack_duration + recover_duration + grounded_dwell (2.5s)
```

この間、ステアリングシステムが高度目標を `dragon_feet_offset`（接地）に設定する。
Idle/Recover 状態でも `grounded_timer > 0` なら接地を維持する。

Breath はこのタイマーを設定しない（飛行しながら攻撃）。

---

## 7. 設計参照

本 AI の設計原則は以下のリサーチドキュメントから導かれた：

- 距離・状況適応: [`combat_design_comparison.md`](../dragon_ai/research/combat_design_comparison.md)
- 適用した原則: [`applicable_design_principles.md`](../dragon_ai/research/applicable_design_principles.md)
- キャラクタープロファイル: [`original_dragon_behavior_profile.md`](../dragon_ai/research/original_dragon_behavior_profile.md)

外部参照資料:
- Craig Reynolds "Steering Behaviors For Autonomous Characters" (GDC 1999): ステアリング挙動の 3 層モデル（行動選択→ステアリング→ローコモーション）はこの論文で整理された概念に対応。本実装は steering 層と行動選択層を別システムに分けている。
- Lorenzo Grasso "DragonBoss" (UE5 C++): データ駆動の攻撃選択、地上/空中の状態分離の参考。UE5 固有の実装（BehaviorTree ノード/AI Perception）はそのまま採用せず、概念のみ参照。

---

## 8. 改善ロードマップへの接続

詳細は [`improvement-roadmap.md`](improvement-roadmap.md) を参照。

現時点で確認された最大の行動品質の問題は：

1. 旋回速度が固定 3.0 rad/s で状況非依存
2. 接地タイマー中の「完全静止」が自然に見えない（歩行アニメなし）
3. アニメーション 0 本のため、動きの意図はプロシージャルクリップに依存

これらはアニメーション素材が揃ってから着手するものと、コードだけで改善できるものを [`improvement-roadmap.md`](improvement-roadmap.md) で分類する。
