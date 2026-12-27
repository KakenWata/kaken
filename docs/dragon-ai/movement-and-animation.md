# ドラゴンAI 移動・アニメーション仕様書

> 作成日: 2026-12-25

---

## 1. 移動システム全体像

移動は 2 段階に分かれている（B0001 回避のためシステムを分割）。

```
plan_dragon_steering
  入力: SpatialQuery（読み取りのみ）
  出力: DragonSteerPlan { step: Vec3, vertical_step: f32 }

apply_dragon_steering
  入力: DragonSteerPlan
  出力: Transform.translation, Position （書き込み）
```

### 移動が無効になる条件

以下の場合、`plan.step = Vec3::ZERO` になる：

- DragonSpawnIntro コンポーネントが付いている（出現シーケンス中）
- PauseMenuState.open == true
- 状態が Telegraph/Attack/Recover/Stagger（非 Idle/Recover のとき。正確には Idle/Recover 以外は step をゼロにする）
- grounded_timer > 0（接地タイマー残存中）
- 距離がほぼ 0（sqrt(step) < 0.001）

---

## 2. 速度設計

| パラメータ | 既定値 | 説明 |
|---|---:|---|
| approach_speed | 7.0 m/s | 距離 > preferred_max_distance での接近速度 |
| orbit_speed | 2.6 m/s | 適正距離内での横移動速度 |
| retreat_speed | 3.2 m/s | 距離 < preferred_min_distance での後退速度 |
| ALTITUDE_SPEED | 5.0 m/s | 高度変化の最大速度（固定値・コード内定数） |

加えて `speed_var = 0.85 + 0.3 * sin(elapsed * 0.8 + phase)` で ±15% 変動する（surge and glide）。

---

## 3. 旋回システム

`presentation.rs::update_dragon_facing()`

```
target_yaw  = atan2(to_target.x, to_target.z)
angle_diff  = current_rotation.angle_between(target_rotation)
t           = (dt * DRAGON_FACING_TURN_SPEED / angle_diff).clamp(0.0, 1.0)
rotation    = slerp(rotation, target_rotation, t)
```

`DRAGON_FACING_TURN_SPEED = 3.0 rad/s`（固定）。

### 旋回ターゲットの優先順位

1. `DragonSwoop` が付いている → このシステムをスキップ（swoop が直接制御）
2. `DragonLunge` が付いている → 突進方向（lunge.direction）
3. ステアリング移動方向が存在する → 移動方向
4. `locked_target` が設定されている → テレグラフ固定地点
5. プレイヤー位置

### 旋回の問題点（確認済み）

- **旋回速度 3.0 rad/s が全状況固定。** 以下の状況で不自然さが出る可能性：
  - 急に方向転換する場合（突進から移動に切り替わる瞬間）
  - 遠距離で approach_speed = 7.0 m/s で高速接近中は旋回が追いつかない可能性
- slerp の t 計算は `angle_diff > 0` を前提にしているが、`angle_diff == 0` のとき `0/0` が発生しないよう `clamp(0, 1)` で保護されている

---

## 4. 急降下（Swoop）の位置・回転制御

`attack.rs::update_dragon_swoop()` が 4 フェーズで制御する。

| フェーズ | progress 範囲 | 動き |
|---|---|---|
| 上昇 | 0.0 → SWOOP_CLIMB_END (0.22) | cos イーズで SWOOP_CLIMB_HEIGHT (6m) 上昇 |
| ピッチアウト | SWOOP_CLIMB_END → SWOOP_PITCH_END (0.38) | 頂点で静止・ピッチを立てる |
| 急降下 | SWOOP_PITCH_END → SWOOP_LAND_END (0.85) | apex から land へ等速降下 |
| 着地後 | SWOOP_LAND_END → 1.0 | land 位置に留まりピッチを戻す |

ピッチ角は `atan(drop / run)` で計算（最大 1.4 rad ≈ 80°）。
yaw は着地点方向に `diff * min(dt * 8.0, 1.0)` で追従。

ダメージは `progress >= SWOOP_SLAM_PROGRESS (= SWOOP_LAND_END = 0.85)` になった時点で 1 度だけ発生。

---

## 5. 突進（Lunge）の位置制御

`attack.rs::update_dragon_lunge()`

```
offset = direction * CHARGE_LUNGE_DISTANCE (10m) * sin(π * elapsed/duration)
position = origin + offset
```

sin カーブを使うため、必ず `origin` に戻ってくる（位置ずれが構造的に発生しない）。
duration は `behavior_attack_duration(behavior, Charge, 1.5s)`。

---

## 6. 高度制御の詳細

`steering.rs::altitude_target_offset()` が目標高さを決定。

```
目標: 地面から dragon_feet_offset (0.05m)   → 接地
目標: 地面から preferred_flight_height (5m) → 飛行
None                                         → 高さを変えない
```

`altitude_step()` が目標高さとの差を `ALTITUDE_SPEED * dt` でクランプして適用。

地面は真下へのレイキャスト（最大 ALTITUDE_RAY_DEPTH = 80m）で検出。
法線 y < MIN_GROUND_NORMAL_Y の急斜面は地面と見なさない。

飛行中のボブは:
```rust
let phase = origin.x * 0.7 + origin.z * 1.3;
let bob = (elapsed * 0.6 + phase).sin() * flight_height_bob;
```
水平位置を位相シードにすることで、同じ高さをループしない。

---

## 7. アニメーションシステム

### 現在の状態

実 GLB クリップ: **0 本**（`assets/3d/dragon/animations/` にファイルなし）  
代替: `procedural_animation.rs` が動作中（`DRAGON_PROCEDURAL_ANIMATION = true`）

### プロシージャルアニメーション

14 種のクリップをコードで生成（以下が定義済み）：

| クリップ | 状態 | ループ |
|---|---|---|
| idle | Idle | ◯ |
| telegraph | Telegraph（汎用） | ◯ |
| telegraph_breath | Telegraph(Breath) | ◯ |
| telegraph_charge | Telegraph(Charge) | ◯ |
| telegraph_bite | Telegraph(Bite) | ◯ |
| telegraph_swoop | Telegraph(Swoop) | ◯ |
| telegraph_tail | Telegraph(TailSweep) | ◯ |
| breath | Attack(Breath) | ✗ |
| charge | Attack(Charge) | ✗ |
| bite | Attack(Bite) | ✗ |
| swoop | Attack(Swoop) | ✗ |
| tail_sweep | Attack(TailSweep) | ✗ |
| recover | Recover | ✗ |
| stagger | Stagger | ✗ |

### トランジション

`AnimationTransitions::play(node, Duration::from_millis(120))`

120ms のブレンドで切り替える。

### 実 GLB への切り替え方法

`assets/3d/dragon/animations/<name>.glb` を配置すると：
1. `build_dragon_animations()` がノードに追加
2. `has_any()` が true を返す
3. `ensure_dragon_procedural_rig` がリグ構築をスキップ
4. 実 GLB が自動的に優先される

注意: `dragon.glb` 本体にも最低 1 本のアニメーションが必要（glTF ローダが AnimationPlayer を付与する条件）。

---

## 8. 接地クリアランス

`presentation.rs::probe_dragon_skinned_mesh_clearance()` / `apply_dragon_skinned_mesh_clearance()`

スキンメッシュのボーン AABB から地面への距離を計算し、`DragonGroundLift` に持ち上げ量を積む。
持ち上げは一方向のみ（下げない）。

条件: `DragonSkinnedBoundsReady` が付いているスキンメッシュのみ対象。

---

## 9. 移動・アニメーション上の問題点整理

### 確認済みの問題

| 問題 | 根拠 | 状況 |
|---|---|---|
| 旋回速度が固定 | DRAGON_FACING_TURN_SPEED = 3.0 は定数 | 低優先度・動作はする |
| 歩行アニメなし（接地中） | GLB 素材なし | 外部素材待ち |
| walk/sprint クリップと実速度の乖離 | AGENTS.md 既知の問題 | 外部素材待ち |

### 仮説（未確認）

| 仮説 | 確認方法 |
|---|---|
| 高速接近中（7 m/s）に rotatioが追いつかない | ゲーム内で遠距離から観察 |
| Swoop 着地後のピッチ戻しが急 | ゲーム内観察 or 動画 |
| orbit_phase がポーズ後に突然変わる | ポーズ→解除を繰り返して観察 |
