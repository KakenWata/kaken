# Parry Timing Analysis

## 1. 計測対象（コード定数・実装値）

| 項目 | 値 | 根拠 |
|---|---:|---|
| パリィ窓 | 0.22s | `src/gameplay/combat.rs` `PARRY_WINDOW_SECS = 0.22` |
| パリィ再入力クールダウン | 0.9s | `PARRY_COOLDOWN_SECS = 0.9` |
| 空振り硬直 | 0.45s | `PARRY_WHIFF_RECOVERY_SECS = 0.45` |
| パリィ反撃窓 | 2.5s | `PARRY_COUNTER_WINDOW_SECS = 2.5` |
| 反撃倍率（パリィ） | x1.6 | `PARRY_COUNTER_DAMAGE_MULTIPLIER = 1.6` |
| スタミナ消費/最大/返還 | 28 / 100 / 14 | `PARRY_STAMINA_COST/MAX/REFUND` |
| スタミナ回復 | 28/s, 遅延0.8s | `COMBAT_STAMINA_REGEN_PER_SEC/DELAY` |
| 回避 i-frame | 0.42s（ロール前半） | `DODGE_IFRAME_SECS` + `is_evading` |
| JUST回避窓 | 0.24s（ロール開始直後） | `JUST_DODGE_WINDOW_SECS` |

## 2. 実際のタイムライン（コード上）

### パリィ試行
1. `RMB just_pressed`（Update, `handle_parry`）
2. 条件OKなら即 `parry_window = 0.22` を設定（同フレーム）
3. 毎フレーム `damage_detection` が `parry_window -= dt`（先に減衰）
4. 同システム内で `incoming_damage != 0` なら成功/不成立を評価
5. `parry_window` が 0 を跨いだフレームで、ダメージ未着弾なら Whiff 確定

※ 窓は「押した瞬間から0.22s」。敵攻撃の着弾がこの間に `damage_detection_total` として解決される必要がある。

### 敵攻撃（共通）
1. AIが `Telegraph` へ遷移（`dragon/behavior.rs`）
2. Telegraph開始時に地面マーカー生成（1回）
3. `telegraph_duration` 経過で `Attack` へ
4. 攻撃実体がゾーン/投射/突進で `apply_zone_damage*` を呼ぶ
5. `damage_detection` がダメージを消費して被弾/パリィ/回避を確定

## 3. 攻撃別タイミング（確認済み値）

| Attack | Telegraph | Windup/Delay | Active/Duration | Hit判定の出方 | パリィ可否 | 観測上の注意 |
|---|---:|---:|---:|---|---|---|
| Bite | 0.55s | なし（Telegraph後即Attack） | 0.30s | 近接ゾーン1回（Attack中） | 可（黄） | 短い。予兆視認→入力が遅れやすい |
| TailSweep | 0.8s | なし | 0.60s | 近接ゾーン1回 | 可（黄） | 比較的合わせやすいが地面円のみ |
| Breath | 1.5s | 発射遅延 +0.5s (`BREATH_FIRE_DELAY`) | 0.80s弾/攻撃窓 | 飛翔弾が着弾時にダメージ | 不可（青）=割り込み向け | **予兆マーカーがTelegraph終了で消え、発射まで0.5s空白がありうる**（design doc指摘） |
| Charge | 1.0s | 突進開始までTelegraph | 2.0s | 突進中接触 | 不可（青）=割り込み向け | 移動する攻撃。予兆位置と実際の接触タイミングの理解が必要 |
| Swoop | 0.9s | 上昇/降下モーション | 1.2s | 着地点ゾーン | 不可（赤）=回避 | 赤だが静止寄りで分かりにくかった履歴あり（現コードは脈動あり） |

根拠: `src/gameplay/dragon.rs` 定数、`src/gameplay/dragon/attack.rs` 実装、`docs/maintenance/silver-palace-combat-redesign.md`。

## 4. 同期評価

### 良い点（確認済み）
- `damage_detection` は `handle_parry` / dragon attack更新の後に実行される順序指定がある。
- 無敵中ダメージ破棄、ParryBlocked時の窓即クローズ、Whiff時の回復/SEは実装済み。
- ゾーン攻撃は `AttackHits` で同一対象への多重ヒットを抑制。

### 問題/リスク
- **プレイヤーの押下タイミング指標が二重化**: HUDは「予兆マーカー残り時間」を見て PARRY 表示、実際の成功は「窓0.22sに着弾」。両者は近いが同一ではない。
- **Breathの空白**: 予兆1.5s終了→発射0.5s待ち→弾飛行。視覚予兆と脅威発生がズレる。
- **短窓**: 0.22sは反応猶予として短め。予兆視認遅れ・入力癖・フレーム変動で失敗しやすい。
- **collision_start経路**: 物理衝突イベント由来で、ゾーン経路と異なるタイミング/情報量になる可能性。
- **FixedUpdate由来の移動/接触とUpdate由来の判定表示**: 実機でフレームレート変動時の体感確認が必要（未確認）。

## 5. 「遅い/早い/不安定」の切り分け

| 症状 | 想定原因 | 確認方法 |
|---|---|---|
| 早押しで失敗 | 窓0.22sが着弾前に切れる | `combat_debug` の parry_window 残量と hit 時刻を同フレーム記録 |
| 遅押しで失敗 | Telegraph終盤を見て押しても着弾がその後 | 攻撃種別ごとの Telegraph→Hit 実測 |
| 押したのに成功演出だけ出た気がする | 入力時VFXが出るが実際は未着弾 | 入力時VFXと成功VFXを別形状/別色強度へ |
| パリィ不可攻撃で混乱 | 青/赤をパリィしようとしてBlocked+被弾 | 攻撃種別UI表示、不可時の明確な「不可」演出 |
| Breathでタイミングが読めない | marker消失後に発射 | marker寿命を attack発射/着弾相当まで延長（要実装検討） |

## 6. 実機で追加計測すべき項目（未実施）

- 各攻撃の「予兆開始→実ダメージ発生」実時間（FPS別）
- `handle_parry` 入力フレームと `damage_detection` 成功フレームの差
- 60/30/120fps での窓体感差
- カメラ距離/敵高さで地面マーカーの視認率
- 成功/失敗時にプレイヤーが理由を言語化できるか（UXテスト）
