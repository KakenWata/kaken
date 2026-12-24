# 段差・高さ遷移時の水平ジャンプ不能バグ修正

段差（ステップ・スロープ・段差降り）の上り下り中に、
移動しながらのジャンプが効かない問題の調査と修正の記録。

## 発見した根本原因

ソースコード調査（`player/movement.rs`、`player/step_up.rs`、
`player/ground_stick.rs`、`gameplay/mod.rs` のシステム登録順）
により、以下の3つの原因を特定した。

### 1. `PlayerStepClimb` がジャンプ速度を上書き・消去する（主因）

`step_up_small_obstacles`（FixedUpdate, 50Hz）が登り中、
毎ティック `velocity.y = (remaining / τ).clamp(0, 2.5)` を再設定する。

- ジャンプで `velocity.y = 6.0`（ダッシュジャンプは 9.0）を立てても、
  次の固定ティックで **2.5 に上書き**されてジャンプが弱いホップになる。
- さらに `remaining <= STEP_CLIMB_HEIGHT_TOLERANCE` のスナップ分岐が
  `position.y = target_y; velocity.y = 0` を実行するため、
  ジャンプで目標高を超えた瞬間に**段上へ引き戻されジャンプが物理的に消える**。
- 登り中は `velocity.y = 2.5 > 0` が持続するため、
  `player_move` 側の `velocity.y <= 0.0` ジャンプ条件も常に不成立。

### 2. 接地判定が単一レイで脆い

`player_is_grounded` はカプセル中心からの下向きレイ1本
（`PLAYER_GROUND_PROBE_DISTANCE = 0.4`、歩行可能面フィルタ、
法線 `y >= 0.5`）のみ。段の縁では側面を拾うか地面を外し、
`grounded = false` となりジャンプが拒否されていた。
コヨーテタイム・入力バッファは未実装で、段差降りの
1段ごとの短い非接地でも即座に拒否されていた。

### 3. 接地レイキャストの重複発行

`player_move` と `apply_network_input_with_delta` が
それぞれ同一の `player_is_grounded` レイを1フレームに2回飛ばしていた。

## 修正内容

### `src/gameplay/components.rs`

- `PlayerJumpState` コンポーネント追加
  （`coyote`: コヨーテ残り秒、`buffer`: 入力バッファ残り秒）。

### `src/gameplay/player/movement.rs`

- `PLAYER_JUMP_COYOTE_TIME = 0.12`、`PLAYER_JUMP_BUFFER_TIME = 0.12` 追加。
- `tick_jump_state()`: コヨーテ／バッファを毎フレーム更新する
  純粋関数（テスト可能）。
- `player_move`:
  - `jump_eligible = coyote_ok || step_climb.is_some()`
    （登り中は接地の一種としてジャンプ資格あり）。
  - `jump_allowed = buffer_ok && jump_eligible && (vy <= 0 || climbing)`。
  - ダッシュジャンプ・JUST回避（ジャンプ＋移動）の条件を
    `jump_allowed` ベースに変更。発火時はバッファを消費。
  - `apply_network_input_with_delta` に `grounded` と
    `jump_allowed` を引数で渡し、内部の重複レイキャストを削除
    （1フレーム1レイに削減）。
- MoveDebug（`debug_move_log` 設定 or `KAKEN_DEBUG_MOVE=1`）:
  - `jump rejected` ログに `coyote`/`buffer`/`eligible`/`allowed` を追加。
  - `jump fired` ログを追加（vy > 3.0 で判定。登り速度 2.5 と区別）。
  - `unexpected upward velocity` ログから登り中を除外
    （step_up が毎ティック掛ける既知の速度だったため）。

### `src/gameplay/player/step_up.rs`

- `should_abort_step_climb()`: `velocity.y > PLAYER_STEP_CLIMB_MAX_SPEED`
  （2.5）なら登りを中断。ジャンプ速度 6.0/9.0 とは明確に区別できる。
- `climbs` 分岐で、`give_up` の次・**スナップ分岐より先に**
  ジャンプ中断を判定。これによりジャンプで目標高を超えても
  段上へ引き戻されず、`PlayerStepClimb` が除去されて
  ジャンプ速度が保持される。

### `src/gameplay/scene.rs`

- プレイヤー生成時に `PlayerJumpState::default()` を付与。

## システム実行順序（確認済み）

- `player_move`（Update）: 入力→速度・ジャンプ判定
- `step_up_small_obstacles`（FixedUpdate, StepSimulation 後）:
  登り速度の付与／中断
- `player_move_and_slide`（FixedPostUpdate, StepSimulation 前）:
  `LinearVelocity` を move_and_slide で積分
- `stabilize_grounded_vertical_motion`（FixedUpdate）:
  登り中・`vy > 0.1` では接地スナップを行わない（既存仕様、問題なし）

## 検証

- `cargo check --all-targets`: エラーなし（既存 DragonAct 警告のみ）
- `cargo test gameplay::player`: 50件全パス
  - 新規: `jump_state_keeps_coyote_and_buffer_windows`
  - 新規: `jump_state_buffer_allows_late_grounded_jump`
  - 新規: `step_climb_aborts_only_for_jump_level_upward_velocity`
- 実機での段差昇降ジャンプ確認は要実施

## 残っている問題・調整余地

- コヨーテ 0.12s / バッファ 0.12s は一般的なアクションゲームの
  標準値。段差降りでまだジャンプできない場合は `PLAYER_JUMP_COYOTE_TIME`
  を 0.15〜0.2 に延ばす余地あり。
- 接地レイ自体の頑健性（単一レイ→複数レイ化）は未対応。
  コヨーテで実害はほぼ解消される想定だが、段の側面が多い地形で
  誤判定が続く場合は `player_is_grounded` のマルチポイント化を検討。
- `KAKEN_DEBUG_MOVE=1` または Dev 設定の Move Debug で
  `jump fired` / `jump rejected` ログを確認できる。
