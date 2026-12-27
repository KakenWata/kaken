# Dragon Attack Matrix (Parry Audit)

対象: `src/gameplay/dragon.rs`, `src/gameplay/dragon/attack.rs`, `src/gameplay/dragon/behavior.rs`, `src/gameplay/character/damage.rs`

## 1. 攻撃一覧

| Attack | 実装 | 予兆色/種別 | パリィ可否 | 予兆表示 | パリィ窓(プレイヤー側) | 成功時フィードバック | 失敗/不適合時 | 主な問題 |
|---|---|---|---|---|---:|---|---|---|
| Bite | `DragonAttackKind::Bite` / `DragonAct::Bite` | 黄 / `Parryable` | **可** | 地面円マーカー + 黄パルス + 2段グリント + HUD `PARRY` | 0.22s（RMB入力時） | HPダメージ0、反射、PARRY! popup、専用VFX/SE/画面パルス、反撃窓2.5s、Reactor/Break加算 | 窓外なら通常被弾。スタミナ不足で窓自体開かない | 予兆が地面のみで頭部/噛みつき動作と視覚的に結びつきにくい。短距離で猶予体感が短い |
| TailSweep | `DragonAttackKind::TailSweep` / `DragonAct::TailSweep` | 黄 / `Parryable` | **可** | 地面円マーカー + 黄パルス + 2段グリント + HUD `PARRY` | 0.22s | 同上 | 同上 | 尻尾の軌道に対して地面円だけだと「どこを合わせるか」が曖昧。横薙ぎの向きが読みづらい |
| Breath (Fire blast) | `DragonAttackKind::Breath` / `DragonAct::Breath` | 青 / `Interruptible` | **不可（回避/割り込み）** | 地面円マーカー（青） + 脈動 | -（パリィしても成立しない） | パリィ成功は起きない。割り込み成功時は別系統（スタッガ/INTERRUPTED演出） | パリィ窓中に当たると `ParryBlocked` + 被弾 | Telegraph 1.5s後に発射遅延0.5sがあり、マーカー消失と実弾発生がズレる。青=割り込みを学習していないと誤パリィしやすい |
| Charge | `DragonAttackKind::Charge` / `DragonAct::Charge` | 青 / `Interruptible` | **不可（回避/割り込み）** | 地面帯/円系マーカー（青） + 脈動 | - | 割り込み成立時はスタッガ系 | パリィ窓中被弾で `ParryBlocked` | 突進の移動に対し予兆の読みが粗い。青の意味（スキル/強攻撃で割り込み）をHUDが明示しない |
| Swoop | `DragonAttackKind::Swoop` / `DragonAct::Swoop` | 赤 / `Unparryable` | **不可（回避/JUST回避）** | 地面円マーカー（赤） + 脈動 | - | JUST回避なら DodgeCounter/スローモー/リアクター等 | パリィ窓中被弾で `ParryBlocked` | 赤=回避のみを明示するUI文言が弱い。着地点予兆の視認性はカメラ依存 |

## 2. 非攻撃/特殊状態

| 状態 | パリィ可否 | 予兆 | 備考 |
|---|---|---|---|
| Idle/Walk/Turn/Takeoff/Hover/Land/Recover/Stagger/Dead | なし | 通常なし | `telegraph_kind` は未表示系は `Unparryable` 扱いだが、実際には攻撃判定が出ない |
| クリスタル（DragonCrystal） | 攻撃対象ではない | 赤っぽい危険表現あり（別系統） | パリィ対象ではなく破壊対象 |

## 3. 判定の実装根拠

- パリィ可能分類: `src/gameplay/dragon.rs:138-157` `DragonAct::is_parryable/telegraph_kind`
- 攻撃種別分類: `src/gameplay/dragon/attack.rs:179-193` `DragonAttackKind::is_parryable/telegraph_kind`
- 予兆色: `src/gameplay/dragon/attack.rs:256-263` `telegraph_color`
- 成功条件: `src/gameplay/character/damage.rs` `is_perfect_parry = parry_window_active && !pending_unparryable`
- 不可攻撃: `apply_zone_damage*` が `parryable == Some(false)` で `pending_unparryable = true`
- 反射: `damage_detection` が `reflect_source` / fallback 敵へ `reflected_damage` を加算

## 4. 攻撃ごとの推奨対応（現仕様の読み）

| Attack | 推奨プレイヤー対応 | 現在の表示の十分性 |
|---|---|---|
| Bite | 黄予兆を見てRMBパリィ | △（色はあるが位置/タイミングが弱い） |
| TailSweep | 黄予兆を見てRMBパリィ | △ |
| Breath | 青予兆中に攻撃/スキルで割り込み、または回避 | △（青の意味がUIで弱い） |
| Charge | 青予兆中に割り込み、無理なら回避 | △ |
| Swoop | 赤予兆で回避/JUST回避 | △（赤の意味・着地点の危険が直感的でない） |

## 5. 網羅漏れチェック

- 現行 DragonAct/AttackKind に存在する攻撃は Bite / TailSweep / Breath / Charge / Swoop の5種。すべて監査対象に含めた。
- 連続攻撃チェーン（combo queue）はデータ構造として存在するが、実機での多段連携発生頻度は未確認。
- 将来攻撃追加時は `telegraph_kind` / `is_parryable` / `apply_zone_damage` の `parryable` 引数 / HUD説明 / captureケースを同時更新する必要がある。
