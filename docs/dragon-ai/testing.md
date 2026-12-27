# ドラゴンAI テスト仕様書

> 作成日: 2026-12-25

---

## 1. 自動テスト（cargo test）

`cargo test` で実行できるドラゴン関連のテスト一覧。

### steering.rs

| テスト名 | 検証内容 |
|---|---|
| `dragon_steers_toward_player_over_flat_ground` | 平地でプレイヤーへ近づく・飛行高度へ移行する（回帰テスト: 全方向「縁」判定で動かなかった不具合） |
| `desired_move_direction_respects_distance_bands` | 遠距離→接近・近距離→後退・適正距離→周回の速度と方向 |
| `dragon_orbit_reverses_and_keeps_closing_pressure` | 軌道方向が反転する・常に X 正方向（プレイヤー側）成分を持つ |
| `dragon_faces_its_movement_direction_with_a_bounded_turn` | 旋回角度が DRAGON_TURN_TEST_MAX_ANGLE (0.31 rad ≈ 18°/frame) を超えない |

### behavior.rs

| テスト名 | 検証内容 |
|---|---|
| `stagger_requires_real_damage_and_ready_cooldown` | 怯み条件の全組み合わせ（被弾なし/クールダウン中/Stagger中/確率） |
| `distance_aware_weights_make_ground_attacks_selectable` | 密着で TailSweep・遠距離で Charge が選ばれる（5000 試行）。高度・速度・フェーズ・バイアス・履歴の影響も確認 |

### presentation.rs

| テスト名 | 検証内容 |
|---|---|
| `animated_mesh_bounds_are_lifted_above_the_floor_and_never_lowered` | 地面クリアランスが維持される・一度確保した値は下がらない |

---

## 2. 手動テストシナリオ

以下は `.\dev.ps1 -DragonTest` または `.\dev.ps1 -Dev` で実行する。
`GameSettings::show_dragon_debug` を ON にして観察すること。

### S-1. プレイヤー静止

**手順:** プレイヤーを動かさずにドラゴンを観察する

**確認ポイント:**
- Idle 中に周回移動しているか
- orbit_turn_period (6s) ごとに旋回方向が変わるか
- cooldown_timer が 0 になると Telegraph に遷移するか
- テレグラフ→攻撃→回復→Idle の一連の流れが完結するか

**合格基準:**
- 10 秒以内に最初の攻撃が出る
- 同じ攻撃が 3 回連続することはほぼない（35% 程度でも)

---

### S-2. プレイヤーが走り回る

**手順:** ドラゴンの周囲を走り続ける（走行速度 ≥ 5.6 m/s）

**確認ポイント:**
- Charge/Swoop の選択比率が上がるか
- Breath の比率が下がるか
- ドラゴンが追いかけてくるか（approach_speed での接近）

---

### S-3. プレイヤーが近距離に留まる

**手順:** ドラゴンに 5m 以内に近づき続ける

**確認ポイント:**
- TailSweep/Bite が選ばれやすくなるか
- Charge/Swoop が抑制されるか
- 後退移動（retreat_speed = 3.2 m/s）が発動するか

---

### S-4. プレイヤーが遠距離を維持する

**手順:** ドラゴンから 15m 以上を維持し続ける

**確認ポイント:**
- Charge/Swoop の比率が高いか
- Breath が抑制されているか
- approach_speed (7.0 m/s) でドラゴンが接近してくるか
- 壁や縁で障害物回避が動くか

---

### S-5. アリーナ端への誘導

**手順:** ドラゴンをアリーナの端に追い詰める

**確認ポイント:**
- ヒゲレイが縁を検出して別方向へ転換するか
- 縁から落下しないか
- 完全に動けなくなる（スタック）しないか

---

### S-6. 地上技→接地タイマー確認

**手順:** ドラゴンが Charge/TailSweep/Bite を出すのを待つ

**確認ポイント:**
- テレグラフ中から接地が始まるか
- 攻撃後、grounded_dwell (2.5s) + recover_duration まで接地を維持するか
- Idle に戻った後も grounded_timer が残っている間は接地か
- grounded_timer が 0 になると飛行を再開するか

---

### S-7. 怯み（Stagger）確認

**手順:** ドラゴンに連続してダメージを与える

**確認ポイント:**
- stagger_cooldown (5s) が明けると STAGGER_CHANCE (35%) でランダム怯みが発生するか
- テレグラフ中（Breath/Charge）に攻撃を当てると即怯みするか
- Stagger 中に DragonLunge/DragonSwoop が除去されるか

---

### S-8. 急降下（Swoop）確認

**手順:** ドラゴンが Swoop を出すのを待つ

**確認ポイント:**
- 上昇→ピッチアウト→急降下→着地の 4 フェーズが見えるか
- ピッチ角が自然か（頭を下げて突っ込む形になっているか）
- 着地時に範囲ダメージが発生するか
- 着地後 DragonSwoop が除去され、Recover に遷移するか

---

### S-9. フェーズ移行確認

**手順:** ドラゴンの HP を 50%・25% 以下にする

**確認ポイント:**
- phase 2 (HP50%以下): クールダウンが短くなる（攻撃頻度増加）
- phase 3 (HP25%以下): Breath が 3 方向に拡散する（±0.25 rad の 2 本追加）

---

### S-10. ポーズ→再開確認

**手順:** 戦闘中にポーズ→数秒後に再開

**確認ポイント:**
- ポーズ中にドラゴンが一切動かないか
- 再開後に旋回方向が突然変わらないか（M-2 で修正後に確認）

---

## 3. 観察・記録すべき異常

テスト中に以下を観察したら記録する（`docs/dragon-ai/audit.md` §11 に追記）：

| 異常 | 確認方法 |
|---|---|
| 予期しない状態遷移 | デバッグ HUD の状態名 |
| 同じ攻撃の 3 連続以上 | デバッグ HUD の recent_acts（要追加） |
| 旋回の突然の跳ね | ゲーム画面の目視 |
| アニメーションの切れ | ゲーム画面の目視（プロシージャルリグの場合） |
| AI デッドロック（Idle のまま長時間） | デバッグ HUD の cooldown_timer |
| 物理競合（ドラゴンが飛び散る） | ゲーム画面の目視 |

---

## 4. パフォーマンス計測

ドラゴン AI に関連する負荷は以下で確認できる（`GameSettings::show_perf` または FPS 表示）：

- `plan_dragon_steering`: SpatialQuery 最大 7 本（3 本水平 + 1 本地面 + 回避 6 候補 max）
- `probe_dragon_skinned_mesh_clearance`: スキンメッシュボーン×9 サンプル点のレイキャスト
- `dragon_animation`: AnimationPlayer のスキャン（起動後にキャッシュされる）

通常の 60fps 動作では上記の負荷は許容範囲内と推定されるが、
パフォーマンス計測が必要な場合は `docs/maintenance/performance.md` の手順を参照。

---

## 5. テスト環境変数

攻撃の見た目調整に使える環境変数（開発専用）：

| 変数 | 効果 |
|---|---|
| `KAKEN_BREATH_SCALE=2.0` | 炎球のビジュアル倍率（判定には影響しない） |
| `KAKEN_BREATH_SPEED=0.5` | 炎球の飛翔速度倍率 |
| `KAKEN_DRAGON_FEET_OFFSET=0.3` | ドラゴン原点から足元までの距離を上書き |
