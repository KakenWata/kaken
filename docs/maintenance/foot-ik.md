# 足 IK（Two-Bone IK + Foot Planting）改善

歩行・走行時の足の滑りと不自然な足運びを改善するため、
`src/gameplay/ik.rs` に本物の足部 IK を実装した。

## 発見した根本原因

従来の「Foot IK」は実質 IK ではなかった。

- `ik.rs` の足関連処理は (1) `show_ik_debug` 時のみの足レイ診断ログ、
  (2) 両足が同量浮いた時だけ視覚ルートを上下させる共有補正
  （`apply_shared_foot_grounding`）の2つだけ。
- Two-Bone IK ソルバーはコードベース内に存在しなかった。
- 足が滑らないための対策は、トレッドミル走行アニメ
  （`USE_TREADMILL_RUN`）の再生速度を `速度 / WALK_CLIP_REFERENCE_SPEED`
  等で同期する仕組みのみ。加減速・旋回・段差・停止では必ず滑る。
- 足レイは `show_ik_debug` ON の時しか飛ばず、通常プレイでは
  接地情報を一切計算していなかった。

実行順序自体は問題なかった（PostUpdate で `AnimationSystems` の後・
`TransformSystems::Propagate` の前に骨 Transform を書ける）。

## 実装内容

### `FootBone` の拡張

`Foot_L`/`Foot_R` から `ChildOf` をたどり、親が `LowerLeg_L/R`、
その親が `UpperLeg_L/R` であることを**名前で検証**してから
`upper_leg`/`lower_leg` を保持する。チェーンが想定と違うリグでは
IK を諦める（誤ったボーンを曲げないための安全弁）。

### `FootIkState`（足ごとの状態）

`Foot_L`/`Foot_R` ボーンに付与。左右独立に以下を管理する。

- `planted`: スタンス中に固定した足首のワールド座標
  （XZ は固定、Y のみ接地面へ追従）
- `ankle_height`: 接地面→足首関節の高さ（接地開始時に実測）
- `weight`: IK 適用量。指数平滑で 0→1 に追従し、切替時のポーズ飛びを防ぐ
- `debug_phase` / `debug_delta`: IK Debug ログ用
- `pending`: ソルブ結果を `update_foot_ik` → `apply_foot_ik` 間で受け渡す

### プランティング状態機械

1. **接地開始**: アニメーション上の足首の真下へのレイで地面までの
   クリアランスが `FOOT_IK_PLANT_ENTER_HEIGHT` (0.10) 未満なら、
   その位置を `planted` として記録し足首高さを実測。
2. **接地中**: `planted` の真下へ毎フレームレイを飛ばし、
   地面高さの変化（段差・斜面）に Y 座標だけ指数減衰で追従。
   XZ は完全固定なので足が滑らない。
3. **遊脚への遷移（ヒステリシス）**: クリアランスが
   `FOOT_IK_PLANT_EXIT_HEIGHT` (0.17) を超えるか、アニメーション足首との
   水平距離が `FOOT_IK_MAX_PLANT_DRIFT` (0.55) を超えたら解除。
   閾値を分けることで接地判定のちらつきを防ぐ。
4. **遊脚中**: XZ はアニメーションに追従させ、Y のみ地面+足首高さへ
   `FOOT_IK_SWING_WEIGHT` (0.5) の重みで補正。空中の足先を不自然に
   下げないよう `FOOT_IK_SWING_HEIGHT` (0.35) より高い足は対象外。

### Two-Bone IK ソルバー

`solve_two_bone`（解析解）+ `solve_leg_ik`（回転合成）:

- 股関節→膝→足首の各ボーンの**ワールド方向**から目標方向への
  最短弧回転 `rotation_between` を計算し、上腿の補正 C1・下腿の
  追加補正 C2 を合成。ボーンのローカル軸規約に依存しない。
- 膝位置は余弦定理 + pole vector（プレイヤー進行方向 `rotation * -Z`）
  で決定。脚が伸び切らないよう `FOOT_IK_REACH_MARGIN` でクランプ。
- 足首は接地中のみ、つま先方向を地面法線に垂直な面へ射影した方向へ
  寝かせる追加回転を適用（斜面・段差対応）。遊脚中は祖先回転に追従。
- IK ターゲットがアニメーション足首から `FOOT_IK_MAX_TARGET_OFFSET`
  (0.45) 以上離れる場合は制限（補正量の上限）。

### 適用の2システム分割

`update_foot_ik`（PostUpdate、AnimationSystems 後）で接地判定・
ソルブを行い `FootIkState.pending` に結果を格納、
`apply_foot_ik` が `Query<&mut Transform>` で各ボーンのローカル回転へ
`slerp(pose, weight)` で適用する。`TransformHelper`（Transform 読み取り）
と `&mut Transform` の ParamSet 競合を避けるための分割。
`slerp` によりウェイト 0 の間はアニメーションのポーズがそのまま残る。

### 適用条件（`foot_ik_allowed`）

以下のいずれかで IK を完全にフェードアウト（weight→0、planted 解除）:

- `PLAYER_FOOT_IK = false`（constants ではなく ik.rs 内の const bool）
- ポーズメニュー中
- `IkState.grounded == false`（空中・ジャンプ・落下）
- `CombatState` が `Attacking` / `Dodging` / `CastingSkillA` / `CastingSkillB`
- `PlayerHurtReaction` あり / `PlayerDeathReaction` あり

戦闘・回避・被弾ではアニメーションの表現を優先する。

### デバッグ情報

既存の `show_ik_debug`（IK Debug 設定）を拡張。1秒ごとの
`[IK debug]` ログに各足の `ik=Swing|Planted` と `ik_delta`（IK補正量）
を追加した。足レイ自体は `ray_debug::cast_ray_predicate` 経由なので
Raycast Debug の ON/OFF にそのまま従う。

## パフォーマンス

- IK 計算は `Foot_L`/`Foot_R` の2エンティティのみ。プレイヤー1人で
  最大4レイ/フレーム（接地中の各足2本、遊脚中1本）。
- `allowed == false` の間はレイキャストを一切発行しない。
- Entity の毎フレーム生成なし（状態はコンポーネントに保持）。
- ワールド行列計算は `TransformHelper`（Propagate 前のローカル
  Transform から直接計算）を使用。

## 残っている問題・今後の調整余地

- 実機での見た目（膝の曲がり方向、段差での足首の寝かせ具合）は
  定数（`FOOT_IK_*`）で微調整が必要な可能性がある。
- `FOOT_IK_PLANT_ENTER_HEIGHT` / `EXIT_HEIGHT` のヒステリシス幅は
  歩行アニメの足首高さプロファイル依存。ちらつく場合は EXIT を上げる。
- 攻撃モーション中は IK を完全 OFF にしているため、攻撃中の
  足滑りは従来通りアニメーション任せ（意図的な仕様）。
- `PLAYER_FOOT_IK` を `false` にすると従来動作（トレッドミル速度同期のみ）。

---

# 第2段階：足の動作速度・接地精度・足首角度の重点改善

実機確認で報告された3問題（足の動きが異常に速い／足がわずかに浮く／
足の甲が傾く）への対応。IK Debug ログと `KAKEN_WALK_BOB_TEST=1` の
実測値で原因を特定した。

## 発見した根本原因（追加分）

### 1. ドリフト解除→即再プラントのワープ（足が異常に速く見える主因）

`FOOT_IK_MAX_PLANT_DRIFT` 超過でプラントを解除した直後、
アニメーション上の足首がまだ地面近くにあるため**同じフレームで
即座に別位置へ再プラント**されていた。これが周期的に繰り返され、
足がワープするように見えていた。

**修正**: `FootIkState.awaiting_liftoff` を追加。ドリフト解除時は
足が実際に遊脚域（`FOOT_IK_PLANT_EXIT_HEIGHT` 超）まで持ち上がるまで
再プラントをブロックする。リフトによる通常の解除は即再プラント可能。

### 2. アニメーション再生速度の過剰な同期

`anim_speed = horizontal_speed / 3.7` の線形同期により、
MOVE_SPEED=8m/s で約2.2倍、DASH=12m/s で約3.2倍の再生速度になり、
足の刻みが異常に速く見えていた。

**修正**: `LOCOMOTION_CLIP_SPEED_EXPONENT = 0.75` のべき乗カーブを導入
（`animation.rs`）。8m/s で約1.8倍、12m/s で約2.4倍に緩和。
距離の厳密一致を捨てる代わりに、接地中の残りの滑りは足IKの
プランティングが吸収する。距離一致より自然な歩調を優先する仕様。

### 3. 足首高さの推定誤差（浮き・めり込みの両方を起こしていた）

初版は接地時のクリアランス（足首-地面距離）を `ankle_height` に
採用していたが、これはアニメーションの浮き・めり込みをそのまま
保存してしまう。最小値追跡に変えても、めり込みポーズやレイの
外れ値を拾うと足首を下げすぎて足が地面にめり込んだ
（実測 `max_foot_penetration=0.015m`）。

IK Debug ログの実測値: アニメーションの足首クリアランスは
0.11〜0.13m あるのに対し、リグ形状からの真の足首高さは約0.085m
（足首→つま先 0.06 + つま先→足裏 0.025）。**アニメ自体が
3〜4cm 足を浮かせていた**ことが判明。

**修正**: `ankle_height` をリグ形状から算出
`(ankle.y - toe.y) + FOOT_IK_TOE_SOLE_GAP(0.025)` とし、
接地ごとに 0.6 の係数で EMA 追従。足裏接触面を正確に補正する。

### 4. 足首の寝かせ補正が強すぎた（足の甲の傾き）

接地中の足首回転を地面へ完全に寝かせていたため、
アニメーション本来の足首角度が失われ足の甲が不自然に傾いて見えた。

**修正**: `FOOT_IK_ALIGN_STRENGTH = 0.6`（部分補正）+
`FOOT_IK_MAX_ALIGN_ANGLE = 0.5rad`（大きすぎる補正は不適用）を追加。

### 5. walking_bob_test が現在のマップで計測不能だった

床判定に `map::is_floor` を使っていたが、現在のスポーンエリアの
コライダー名（`stone_shared_mesh.004.stone_old.001`）は
`is_floor` の対象外でレイが常にミスし `samples=0` になっていた。

**修正**: テスト計測専用の判定を `is_player_walkable_surface` に変更
（歩行可能面全般を対象）。これにより石畳エリアでも
つま先クリアランス等の実測が可能になった。

## 検証結果（数値）

`KAKEN_WALK_BOB_TEST=1`（1.5m/s 前進歩行、テスト計測は IK 適用後の
ポーズを対象）:

| 指標 | 修正前 | 修正後 |
|---|---|---|
| max_foot_penetration | 0.015m（FAIL） | **0.004m**（基準0.01以内） |
| min_foot_clearance | -0.015m | -0.004m（ほぼ接地） |

残りの FAIL 項目（`floor_variation`/`ground_clearance_range`/
`max_velocity_y`）は、テスト経路が約5cmの床段差を横断するために
発生するもので、IK・歩行ボブとは無関係の環境要因。

## 変更ファイル（第2段階）

- `src/gameplay/ik.rs`: `awaiting_liftoff` 追加、ドリフト解除の
  ワープ修正、`ankle_height` をリグ形状ベースの EMA に変更、
  足首寝かせを部分補正＋角度制限に変更、`FOOT_IK_TOE_SOLE_GAP`/
  `FOOT_IK_ALIGN_STRENGTH`/`FOOT_IK_MAX_ALIGN_ANGLE` 追加
- `src/gameplay/player/animation.rs`: `LOCOMOTION_CLIP_SPEED_EXPONENT`
  による再生速度のべき乗緩和、テスト更新
- `src/gameplay/player/walking_bob_test.rs`: 床判定を
  `is_player_walkable_surface` に変更（計測可能化）

## 残っている問題・調整余地（第2段階）

- `LOCOMOTION_CLIP_SPEED_EXPONENT = 0.75` は見た目優先の初期値。
  速すぎ/遅すぎの場合はこの定数を調整（1.0=従来の完全同期）。
- `FOOT_IK_TOE_SOLE_GAP = 0.025` はリグ実測ベースの推定値。
  足裏がわずかに浮く/めり込む場合はこの値を増減。
- 攻撃・回避・詠唱・被弾・空中では従来通り IK OFF。
- 実機での歩行・走行・ダッシュ・段差の見た目確認は要実施。

---

# 第3段階：段差での浮き・ワープ修正

実機で「段差を上ったり下ったりすると足が浮いたままになる／
とぶことがある」と報告された問題への対応。

## 発見した根本原因

### 1. ステップ登り中に IK がプラントを維持していた

`PlayerStepClimb`（段差登り、`step_up.rs`）の間、体だけが
0.15 秒時定数で上昇するのに対し、プラント中の足は下の段に
固定されたままだった。脚が伸び切ってターゲットへ届かなくなり、
クランプされた足首が宙に浮いて見えた。解除→上の段への
再プラントで足が「とぶ」ように見えた。

**修正**: `foot_ik_allowed` に `climbing: bool` を追加し、
`PlayerStepClimb` 付きの間は IK をフェードアウト
（weight→0）。登り中はアニメーションに任せ、着地後に
新しい接地面へプラントし直す。

### 2. `awaiting_liftoff` が永久に解除されない経路

ドリフト超過で解除した後、再プラントには足首クリアランスが
`FOOT_IK_PLANT_EXIT_HEIGHT` (0.17) を超える必要があるが、
低い歩行アニメや段差上ではこの値を超えないことがあった。
その場合 IK ウェイトが 0 へ減衰したまま戻らず、
アニメーション本来の浮き（実測 3〜4cm）が残り続けた
＝「浮いたまま」の直接原因。

**修正**: `FootIkState.awaiting_liftoff_timer` を追加し、
`FOOT_IK_LIFTWAIT_TIMEOUT` (0.5秒) で強制的に再プラント判定を
再開する。

### 3. 足首レイが段差の側面を拾って MISS になる

段差の降り際、足首の真下の垂直レイが段の**側面**
（`normal.y < MIN_GROUND_NORMAL_Y`）を先に拾い、歩行可能面
フィルタで捨てられて `ground_a = None` になっていた。
この場合遊脚の高さ補正ターゲットが作れず IK が効かず、
足がアニメーションの高さに浮いたままだった。

**修正**: 足首レイが外れた/歩行面でない場合、**つま先の真下**へ
フォールバックレイを飛ばす（`ground_ray` ヘルパー化）。
つま先は足首より前にあり、段差を越えた側の地面を拾える。

### 4. 補正量上限が段差高さを下回っていた

`FOOT_IK_MAX_TARGET_OFFSET = 0.45` では、最大 0.6m の段差を
乗り越える際に必要な補正がクランプされ、段差ぶん足が浮いた。

**修正**: `0.65` に引き上げ（ステップアップ最大高 0.6m をカバー）。

## 検証

- `cargo check --all-targets`: エラーなし
- `cargo test gameplay::ik`: 13件全パス（`foot_ik_allowed` の
  climbing 引数追加に伴うテスト更新含む）
- 実機での段差昇降の見た目確認は要実施

## 追加修正（ログ解析後）

IK Debug ログで `ik=Planted ik_delta=0.439`（プラント位置が足首から
0.44m 離れ IK がクランプされて足が宙に浮く）と、段差降り中の
`grounded=false` 連続を確認し、さらに2点修正した。

### 5. 脚のリーチ超過での早期プラント解除

段差を上がった後、体だけが先に上がりプラント位置へ脚が
届かなくなると、`solve_two_bone` がターゲットをクランプするため
足首が宙に浮いたままになった。

**修正**: プラント位置までの距離が `(l1 + l2) - FOOT_IK_REACH_MARGIN`
（ソルバが実際にクランプする境界と同じ）を超えたらドリフト扱いで
解除する。

### 6. `awaiting_liftoff` 中も遊脚の高さ補正を適用

解除待ちの間はターゲット自体が無く IK ウェイトが 0 へ減衰し、
アニメーション本来の浮きが残っていた。

**修正**: `awaiting_liftoff` がブロックするのは接地位置の記録のみとし、
遊脚（Y のみ接地面へ補正、重み 0.5）は解除待ち中も適用する。

### 7. 非接地グレース期間

段差の降り際は1段ごとに短時間だけ `IkState.grounded=false` になり、
その間 IK が完全に外れて足が浮いたり着地時に飛んだりした。

**修正**: `IkState.airborne_secs` を追加し、接地を外れてから
`FOOT_IK_AIRBORNE_GRACE` (0.25秒) 以内は `grounded` 扱いで IK を維持。
ジャンプの頂点など長い空中では従来通り IK OFF。

## 残っている問題・調整余地（第3段階）

- `FOOT_IK_LIFTWAIT_TIMEOUT = 0.5` は歩行アニメ依存の初期値。
  タイムアウト後の再プラントで小さなワープが見える場合は
  値を調整。
- つま先フォールバックレイは段差脇を歩く際に下の地面を拾うため、
  足が縁へ向かって下がりすぎる見え方になる可能性がある。
  気になる場合はフォールバックを遊脚時のみに限定する等を検討。
