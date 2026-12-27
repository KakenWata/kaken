# ドラゴンAI 監査レポート

> 調査日: 2026-12-25  
> 対象ブランチ: 現行 HEAD  
> 調査者: Kiro (AI アシスタント)

---

## 1. 調査対象ファイル一覧

| ファイル | 行数 | 役割 |
|---|---:|---|
| `src/gameplay/dragon.rs` | ~400 | 定数・型・DragonBehavior・DragonBehaviorProfile |
| `src/gameplay/dragon/behavior.rs` | ~400 | 状態機械・攻撃選択・怯み処理 |
| `src/gameplay/dragon/steering.rs` | ~380 | 移動計画・障害物回避・高度制御 |
| `src/gameplay/dragon/attack.rs` | ~1700 | 攻撃エンティティ生成・突進・急降下・予兆マーカー |
| `src/gameplay/dragon/animation.rs` | ~260 | AnimationGraph 構築・クリップ切り替え |
| `src/gameplay/dragon/presentation.rs` | ~400 | 向き補間・接地クリアランス・咆哮 |
| `src/gameplay/dragon/procedural_animation.rs` | ~1700 | GLB 未配置時のプロシージャル仮アニメーション |
| `src/menu/hud/dragon_debug.rs` | ~130 | デバッグ HUD |

---

## 2. アーキテクチャ全体図

```
update_dragon_behavior         ← 状態機械の進行・攻撃選択
  ↓ DragonBehaviorState 変化
spawn_dragon_attacks           ← Telegraph/Attack 開始時に攻撃実体生成
plan_dragon_steering           ← 移動方向・垂直移動量を DragonSteerPlan に書く（SpatialQuery 使用）
apply_dragon_steering          ← DragonSteerPlan を Transform/Position に適用
update_dragon_lunge            ← 突進中の位置制御（sin カーブ往復）
update_dragon_swoop            ← 急降下の 4 フェーズ位置・回転制御
update_dragon_attacks          ← 攻撃ゾーン移動・ダメージ判定・消滅
update_telegraph_markers       ← 予兆マーカーのパルス・色変化・消滅
update_dragon_facing           ← yaw の slerp 補間（DRAGON_FACING_TURN_SPEED = 3.0 rad/s）
dragon_animation               ← DragonBehaviorState → AnimationGraph ノード切り替え
update_placeholder_animator    ← GLB 未配置時のスケール脈動
ensure_dragon_procedural_rig   ← プロシージャルリグ構築（GLB 未配置時）
probe_dragon_skinned_mesh_clearance / apply_dragon_skinned_mesh_clearance
                               ← スキンメッシュが地面にめり込まないよう持ち上げ
update_dragon_stagger          ← 被弾時の怯み遷移
update_dragon_idle_roars       ← アイドル中の環境咆哮（7〜14 秒間隔）
```

---

## 3. 状態機械の実装詳細

### 状態

```
DragonBehaviorState::Idle
  → cooldown_timer ≤ 0 になると select_attack_pattern() を呼び
    Telegraph(act) へ遷移

DragonBehaviorState::Telegraph(act)
  → state_timer が 0 になると Attack(act) へ遷移

DragonBehaviorState::Attack(act)
  → state_timer が 0 になると Recover へ遷移
    cooldown_timer = pattern.cooldown × cooldown_scale(phase) / aggression

DragonBehaviorState::Recover
  → state_timer が 0 になると Idle へ遷移

DragonBehaviorState::Stagger
  → state_timer が 0 になると Idle へ遷移
```

### フェーズ

| HP | フェーズ | クールダウンスケール |
|---|---|---|
| >50% | 1 | ×1.0 |
| 25〜50% | 2 | ×0.85 |
| <25% | 3 | ×0.70 |

フェーズ 3 では Breath が 3 方向に拡散する。

---

## 4. 攻撃選択の実装詳細

`behavior.rs::attack_weights()` が重み配列 `[Breath, Charge, TailSweep, Bite, Swoop]` を返す。

### 重み調整の条件

| 条件 | 効果 |
|---|---|
| 近距離（≤ BITE_SELECT_RANGE = 8.0m） | TailSweep ×1.8、Bite 有効化、Charge ×0.6、Swoop ×0.8 |
| 遠距離（> BITE_SELECT_RANGE） | Charge ×2.2、TailSweep ×0.35、Breath ×0.55、Swoop ×1.8 |
| プレイヤーが高所（高度差 > 2.5m） | Breath ×1.4、Charge ×0.65、Swoop ×0.75 |
| ドラゴンが高所（高度差 < -2.5m） | Swoop ×1.5 |
| プレイヤー走行速度 ≥ 5.6 m/s | Breath ×0.75、Charge ×1.35、Swoop ×1.25 |
| 直近 1 技と同じ | 重み ×0.35 |
| 直近 2 技と同じ | 重み ×0.65 |

### 確認済み問題（テスト対象）

`behavior.rs` の単体テストにより以下が確認済み：
- 遠距離で Charge が選択される（5000 試行で 200 回以上）
- 密着で TailSweep が選択される（同）
- プレイヤー距離不明時は Bite が選ばれない（重み 0）

---

## 5. 移動システムの実装詳細

### 距離帯制御

| 状態 | 速度 |
|---|---|
| 距離 > 7.5m | approach_speed = 7.0 m/s で接近 |
| 4.0〜7.5m | orbit_speed = 2.6 m/s で接線移動 |
| 距離 < 4.0m | retreat_speed = 3.2 m/s で後退 |

### 軌道変化

- `orbit_turn_period = 6.0s` ごとに旋回方向反転
- `orbit_inward_bias = 0.25` で緩やかに距離を詰める
- `flight_height_bob = 0.8m` で上下に揺れる（位相は `origin.x * 0.7 + origin.z * 1.3`）
- `speed_var = 0.85 + 0.3 * sin()` で速度変動

### 障害物回避

- 前方 3 本のヒゲレイ（中央・左右 ±0.7 rad）+ 進行先の地面確認
- 塞がれた場合は ±1.6/2.6/3.6×0.7 rad の 6 候補を試す
- プレイヤー方向への dot product でソートし、最もプレイヤー寄りの候補を採用

### 高度制御

| 状態 | 目標高さ |
|---|---|
| Idle/Recover（grounded_timer ≤ 0） | preferred_flight_height + ボブ |
| Idle/Recover（grounded_timer > 0） | dragon_feet_offset（接地維持） |
| Telegraph/Attack（Breath） | preferred_flight_height |
| Telegraph/Attack（地上技） | dragon_feet_offset（接地） |
| Attack（Swoop） | DragonSwoop が直接制御 |
| Stagger | 変化なし |

ALTITUDE_SPEED = 5.0 m/s で緩やかに高度変化。

---

## 6. 向き補間の実装詳細

`presentation.rs::update_dragon_facing()`

```rust
const DRAGON_FACING_TURN_SPEED: f32 = 3.0; // rad/s
let t = (dt * 3.0 / angle_between(current, target)).clamp(0.0, 1.0);
rotation = rotation.slerp(target_rotation, t);
```

**向きの優先順位:**
1. DragonSwoop 中 → update_dragon_swoop が yaw+pitch を直接制御（ここをスキップ）
2. DragonLunge 中 → 突進方向
3. ステアリング移動中 → 移動方向
4. 停止中 → locked_target またはプレイヤー位置

---

## 7. アニメーションシステムの実装詳細

GLB アセット未配置のため、現在は `procedural_animation.rs` が動作。

### プロシージャルアニメーション

- `ensure_dragon_procedural_rig` が `AnimationTargetId` / `AnimationPlayer` / `AnimatedBy` を手動追加
- 14 種のクリップ（idle/telegraph×5/breath/charge/bite/swoop/tail_sweep/recover/stagger）をコードで生成
- ボーングループ（Body/Neck/Head/Wing/Tail/LegForeL/R/LegHindL/R）ごとに位相・振幅・波及順序を設定

### 実 GLB への切り替え

`assets/3d/dragon/animations/<name>.glb` を配置すると `has_any()` が true になり、プロシージャルリグは無効化される。

### トランジション

`AnimationTransitions::play()` に `Duration::from_millis(120)` を指定。
Idle/Telegraph はループ、それ以外は 1 回再生。

---

## 8. 既存デバッグ HUD の状態

`src/menu/hud/dragon_debug.rs` に `DragonDebugText` が存在。

**現在表示できる情報:**
- 状態名（Idle/Telegraph/Attack/Recover/Stagger）
- アクション名（Breath/Charge 等）
- state_timer / cooldown_timer
- フェーズ番号
- grounded_timer

**設定:** `GameSettings::show_dragon_debug` トグル（Settings の Dev タブ）

**表示できない情報（要追加）:**
- プレイヤーとの距離・方向
- 現在速度・旋回速度
- 攻撃履歴（recent_acts）
- stagger_cooldown
- 移動方向（desired vs actual）
- アニメーション名

---

## 9. 物理・システム順序

ドラゴンは `RigidBody::Static`。速度は avian に委ねず、Transform と Position を直接書く。

システム順序（`gameplay/mod.rs` または登録側で確認が必要）:
- `plan_dragon_steering` → `apply_dragon_steering` の 2 分割は B0001 回避のため意図的
- `update_dragon_lunge` / `update_dragon_swoop` は `apply_dragon_steering` と Transform 競合の可能性がある（Lunge/Swoop 中は steering 側が `plan.step = Vec3::ZERO` にして競合を回避している）

---

## 10. 確認済みテスト（179 件中ドラゴン関連）

| テスト | ファイル | 内容 |
|---|---|---|
| `dragon_steers_toward_player_over_flat_ground` | steering.rs | 平地での接近・飛行高度移行 |
| `desired_move_direction_respects_distance_bands` | steering.rs | 距離帯ごとの速度・方向 |
| `dragon_orbit_reverses_and_keeps_closing_pressure` | steering.rs | 軌道反転・接近バイアス |
| `dragon_faces_its_movement_direction_with_a_bounded_turn` | steering.rs | 旋回角度の上限 |
| `stagger_requires_real_damage_and_ready_cooldown` | behavior.rs | 怯み条件 |
| `distance_aware_weights_make_ground_attacks_selectable` | behavior.rs | 距離ごとの重み分布 |
| `animated_mesh_bounds_are_lifted_above_the_floor_and_never_lowered` | presentation.rs | 地面クリアランス |

---

## 11. 既知の制限・課題（コードから確認）

### 確認済みバグ・制限

1. **アニメーション 0 本（外部素材待ち）**  
   プロシージャルアニメーションは動作するが、実 GLB クリップが無い。動きの質はコード生成に依存。

2. **dragon_feet_offset = 0.05 m**  
   DRAGON_FEET_OFFSET が実質 0 に近い。ドラゴン原点が足元すれすれのため、地面との整合は `DragonGroundLift` と `DragonSkinnedBoundsReady` に依存している。

3. **approach_speed = 7.0 m/s だが grounded_timer 中は水平移動しない**  
   接地タイマー残存中は完全に静止するため、地上攻撃後は「浮いたまま静止」ではなく「地上で静止」になる。これは意図的設計。

4. **旋回速度 3.0 rad/s は固定値**  
   DragonBehaviorProfile に含まれていない。フェーズや状況で変えられない。

5. **orbit_turn_period は時計時間ベース**  
   ゲーム時間ではなく `time.elapsed_secs()` を使うため、ポーズ中でも位相が進む（ポーズメニュー対策あるが、ポーズ解除後の最初のフレームで旋回方向が突然変わる可能性）。

6. **breath の高さ補正**  
   頭ボーンが見つからない場合は `BREATH_HEAD_HEIGHT_FALLBACK = 7.0m` にフォールバック。プロシージャルリグ構築後はボーンが存在するはずだが、タイミングによっては見つからない可能性がある。

### 仮説（未確認）

- 広い闘技場で障害物なし・プレイヤーが静止していると、orbit_turn_period の 6 秒ごとの方向変化が目立ち、動きが機械的に見える可能性がある
- approach_speed 7.0 m/s で接近中に攻撃クールダウンが明けると、移動→停止→テレグラフの切り替えが急に見える可能性がある
- stagger_cooldown = 5.0s のため、素早い連続攻撃でも怯みが発生しない期間がある

---

## 12. まとめ

| 分類 | 状態 |
|---|---|
| 状態機械の基本動作 | ✅ 正常 |
| 攻撃選択の距離・状況応答 | ✅ 実装・テスト済み |
| 移動（接近・周回・後退） | ✅ 実装済み |
| 障害物回避 | ✅ 実装済み |
| 高度制御 | ✅ 実装済み |
| 向き補間（slerp） | ✅ 実装済み |
| アニメーション（実 GLB） | ❌ 素材待ち |
| アニメーション（プロシージャル） | ✅ 動作中 |
| デバッグ HUD | ⚠️ 基本情報のみ（拡張余地あり） |
| 旋回速度の状況依存変化 | ❌ 未実装 |
| ポーズとの整合（orbit_phase） | ⚠️ 軽微な問題 |
