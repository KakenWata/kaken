# Parry System Audit (Kaken)

作成日: 2026-04 (local audit)
対象: `c:\Rust\kaken`
監査方法: ソースコード静読 + `rg` による横断確認（実機プレイ/動画確認は未実施）
制約: **ゲームプレイコードは変更していない（調査・文書化のみ）**

## 1. 結論（先出し）

- **機能するパリィ実装は存在する。** 入力（RMBエッジ）→ パリィ窓開放 → 敵攻撃の当たり判定で成功/失敗を解決 → ダメージ無効化・反射・反撃窓・VFX/SE/HUD反映、までコード経路は繋がっている。
- ただし **「分かりやすい・Silver Palace相当の品質」には達していない。** 主因は、予兆が地面円マーカー中心で敵本体/攻撃アニメーションとの対応が弱いこと、成功/失敗/入力受付のフィードバックが分散していること、攻撃ごとのタイミング差が大きいこと。
- **視覚エフェクトだけの見せかけではない。** 実際に `Character::parry_window` / `pending_unparryable` / `damage_detection_total` が判定に使われ、成功時は被ダメージ0・反射ダメージ加算が行われる（`src/gameplay/character/damage.rs`）。

## 2. 実際の実行フロー（確認済み）

### 2.1 入力・窓開放
- 入力: `MouseButton::Right` の `just_pressed` のみ。長押し継続は不採用。
  - `src/gameplay/player/attack.rs:1749-1835` `handle_parry`
- 条件:
  - `pause_menu.open == false` かつ `capture_lock` でない
  - `parry_cooldown <= 0` かつ `parry_recovery <= 0`
  - `ENABLE_PARRY_CANCEL` 有効時は Idle 以外でも終盤キャンセル可（攻撃進行度 >= `ATTACK_PARRY_CANCEL_PROGRESS`、スキル経過 >= `SKILL_PARRY_CANCEL_SECS`）。通常は Idle。
  - `parry_stamina >= PARRY_STAMINA_COST`（不足時は `StaminaDepleted` 表示・スタミナフラッシュのみ、窓は開かない）
- 成立時:
  - スタミナ消費 (`PARRY_STAMINA_COST=28`)、回復遅延セット
  - `run_stats.record_parry_attempt()`
  - `parry_window = PARRY_WINDOW_SECS (0.22s)`
  - `parry_cooldown = PARRY_COOLDOWN_SECS (0.9s)`
  - ガードスパークVFX / ガードリングVFX を出す（入力成功のフィードバック。**パリィ成立フィードバックではない**）

### 2.2 予兆（Telegraph）生成
- ドラゴンAIが `Telegraph` 状態へ入ると攻撃種別ごとに地面マーカーを生成。
  - `src/gameplay/dragon/attack.rs:785-829` `spawn_telegraph_marker`
  - `src/gameplay/dragon/behavior.rs`（`spawn_dragon_attack` 呼び出し前に `telegraph_done` で1回生成）
- マーカー:
  - `Circle::new(1.0)` + `StandardMaterial`（unlit, alpha blend, 両面）
  - 地面に吸着 (`probe_ground_y` + `GROUND_SURFACE_LIFT`)
  - 色: Parryable=黄、Interruptible=青、Unparryable=赤（`telegraph_color`）
  - 種別: `Bite/TailSweep = Parryable`、`Breath/Charge = Interruptible`、`Swoop = Unparryable`（`DragonAct::telegraph_kind` / `DragonAttackKind::is_parryable`）
- 更新:
  - `src/gameplay/dragon/attack.rs:1528-1665` `update_telegraph_markers`
  - 進行に合わせて拡大/終盤収束（黄のみ）、脈動、終盤ほど明滅高速化
  - パリィ可能攻撃は `glint`（Hanabi）を残り時間しきい値で2段階発火（`parry_glint_lead_secs`, `PARRY_GLINT_FINAL_LEAD_SECS`）
  - HUD側も同じ `TelegraphMarker` を見て `R_CLICK + PARRY/PARRY!` を表示（`src/menu/hud/combat_gauges.rs:408-490`）

### 2.3 敵攻撃のヒット判定
- ゾーン攻撃は `apply_zone_damage` / `apply_zone_damage_with_source` で `damage_detection_total` を蓄積する。
  - `src/gameplay/character/damage.rs:145-280`（中心部）
  - 命中時:
    - 回避中 (`is_evading`) ならダメージ蓄積せず `Dodge/JustDodge` 記録
    - 敵→プレイヤー攻撃で `parryable == Some(false)` なら `character.pending_unparryable = true`
    - `last_hit_source` / `damage_detection_position` を記録
    - `damage_detection_total += damage`
- ドラゴン攻撃実体:
  - `src/gameplay/dragon/attack.rs` `update_dragon_attacks` / `update_dragon_swoop` / `update_dragon_fire_blasts`
  - `Bite`/`TailSweep` は `Some(true)`（パリィ可能）でゾーン適用
  - `Breath`/`Charge`/`Swoop` は `Some(false)`（パリィ不可/回避・割り込み向け）
- スケジュール順（Update, `src/gameplay/mod.rs`）:
  - `player::attack::handle_parry`（入力で窓開放）
  - `dragon::attack::update_dragon_*`（ダメージ蓄積）
  - `character::damage::damage_detection`（蓄積ダメージを解決）※ `after(handle_parry)` / `after(update_dragon_attacks/swoop/fire_blasts)`

### 2.4 成功/失敗の確定（damage_detection）
- `src/gameplay/character/damage.rs:470-860` `damage_detection`
- 無敵中は保留ダメージを破棄（持ち越し防止）。
- 解決条件:
  - `incoming_damage != 0` のときのみ判定が進む（= 実際に当たった時に解決）
  - `parry_window_active = (team==Player && parry_window > 0.0)`
  - `is_perfect_parry = parry_window_active && !pending_unparryable`
  - `parry_blocked_by_unparryable = parry_window_active && pending_unparryable`
- 成功時:
  - `parry_window = 0`、`parry_counter_timer = 2.5s`、`counter_strike_ready = true`
  - `parry_success_count++`、スタミナ一部返還、`reactor_gauge += PARRY_REACTOR_GAIN`
  - `reflect_source = last_hit_source` を保持
  - SE: `play_combat_parry`
  - 実ダメージ0（`calculate_damage` が 0 を返す）、反射ダメージを後段で敵へ加算
  - VFX: Parry複合エフェクト、Dust、Explosion、Ring、HitJuice(Parry)、ScreenPulse、`PARRY!` ポップアップ
  - ヒットストップ/シェイクもパリィ専用強度
- パリィ不可攻撃を窓中に受けた時:
  - `parry_window = 0` 即時クローズ（空振り二重ペナルティ防止）
  - `parry_fail_count++`、`dodge_fail_count++`、結果 `ParryBlocked`
  - ダメージは通常通り通る（パリィ不可なので）
- 窓が空振りで期限切れた時（ダメージ未着弾）:
  - `damage_detection` 内で `parry_window` が開いていた→閉じた遷移を検出
  - `parry_recovery = PARRY_WHIFF_RECOVERY_SECS (0.45)`、`ParryWhiff`、失敗カウント、`play_parry_whiff`
- 反射:
  - `reflect_source` があればその敵へ、なければ敵fallbackへ `damage_detection_total += reflected_damage`
  - ドラゴンなら `break_gauge += PARRY_BREAK_GAIN (34.0)`（source/fallback両経路）
  - 反射先に `parry_reflect_pending` を立て、ダメージ数字を `Parry` 種別で表示

## 3. 質問への直接回答（コード根拠付き）

1. **機能するパリィ実装は実際に存在するか？**
   - **Yes（確認済み）。** `handle_parry`（入力/窓） + `apply_zone_damage`（攻撃命中蓄積/不可フラグ） + `damage_detection`（成功判定/反射/結果） + guard shield / HUD / VFX が実装済み。

2. **パリィ窓は敵攻撃の衝突と正しく接続されているか？**
   - **主経路（ゾーン攻撃）は接続済み。** `apply_zone_damage` が `damage_detection_total` と `pending_unparryable` を設定し、`damage_detection` が `parry_window` と組み合わせて解決する。
   - **ただし物理コリジョン経路 `damage_detection_collision_start` は未接続/不完全。** `is_evading` のみ見ており、`parry_window` / `pending_unparryable` / `just_dodge` / `pause` への配慮が弱い（`src/gameplay/character/damage.rs:350-400` 付近）。現状ドラゴン主要攻撃はゾーン経路なので致命度は中だが、`DamageArea` 経路が使われると破綻しうる。

3. **ドラゴンの既存攻撃に対してパリィは成立しうるか？**
   - **Yes（コード上）。** `Bite` と `TailSweep` は `TelegraphKind::Parryable` かつ `apply_zone_damage(... Some(true) ...)`。パリィ窓0.22s内にこれらのダメージが解決されれば成功する。
   - `Breath/Charge/Swoop` は `Some(false)` で不可（意図通り）。`Swoop` は赤予兆。

4. **パリィ成功しても被弾する可能性はあるか？**
   - **理論上あり（条件付き）。**
   - (a) `parry_window` は0.22sと短く、攻撃ヒットが窓外なら通常被弾。 
   - (b) 同一解決フレームで「パリィ不可フラグが立つ攻撃」と混ざると `pending_unparryable` が優先され `ParryBlocked` で被弾（設計上の安全側）。
   - (c) `damage_detection_collision_start` 経路の攻撃はパリィ窓を見ないため、そこ経由だと被弾しうる。
   - (d) 無敵中は破棄されるので「無敵貫通被弾」は修正済み。通常ゾーン経路で `is_perfect_parry` が成立した場合の適用ダメージは0。

5. **パリィ失敗時にも成功演出が出る可能性はあるか？**
   - **「入力受付時の演出」は出る（設計上の紛らわしさ）。** `handle_parry` は窓開放時にガードスパーク/リングVFXを出す。これは成功ではなく試行演出だが、見た目が成功と誤認されうる。
   - **成功確定時の `PARRY!` ポップアップ/パリィ専用リング/スローパルス/強シェイク/反射数字は `is_perfect_parry` 成功時のみ。** 失敗時にこれら成功演出が出る経路は確認されない。
   - 失敗時は `ParryWhiff`（窓期限切れ）/ `ParryBlocked`（不可攻撃被弾）で別結果。Whiff SEはあるが視覚は弱い。

6. **1回の攻撃で複数回パリィ判定が起きうるか？**
   - **同一攻撃の多重ヒットは `AttackHits.targets` で抑制される。** `apply_zone_damage` が対象を1回だけ追加。
   - ただし **別攻撃エンティティ/別ヒットイベント** が短時間に来ると、成功後に窓は閉じるため同一窓で複数成功は起きにくい。窓再入力はクールダウン/スタミナで制限。
   - 反射は「直近ヒットソース優先 + fallback 1体」なので、複数敵同時ヒット時の反射対象は単一に寄る。

7. **Update / FixedUpdate のタイミング不整合はあるか？**
   - パリィ入力・窓減衰・ダメージ解決・ドラゴン攻撃更新は主に **Update** で、`damage_detection` に after 制約あり。大きな順序バグは見当たらない。
   - 物理移動/衝突は FixedUpdate 系が絡む。`damage_detection_collision_start` は衝突イベント依存のため、フレーム境界での体感ズレ余地はある（要実機確認）。
   - `hit_stop` は `Time<Virtual>` を触るが pause 未ガード（既知）。これはパリィ判定そのものではなく演出/時間系の不整合。

8. **パリィ/回避/ダッシュ/攻撃状態競合はあるか？**
   - 回避開始: `DodgeStaminaCost` と `parry_window <= 0` 等を条件にしており、パリィ窓中の即回避を抑制。
   - 攻撃開始: `parry_window > 0 && parry_counter_timer <= 0` 中は新規攻撃を抑制（counter窓中は可）。
   - パリィ入力: Idle優先だが `ENABLE_PARRY_CANCEL` で攻撃終盤/スキル終盤キャンセル可。Dodging中は不可。
   - ダッシュ（独立状態）は本作では明確な別CombatStateではなく、速度/移動処理側。攻撃開始時に速度リセットあり。
   - 競合リスク: キャンセル許可により「意図しないパリィ入力」が攻撃終盤で窓を開く可能性（スタミナ消費）。ただしこれは仕様寄り。

9. **本当に機能しているか、それとも部分実装か？**
   - **機能している（中核は実装済み）**。ただし品質面は部分的/改善余地大。
   - 実装済み: 窓、不可攻撃判別、反射、counter窓、reactor/break加算、音、HUD、複数VFX。
   - 未成熟/不足: 予兆の空間的分かりやすさ（敵本体基準のリング/位置）、失敗理由の視覚明確化、攻撃ごとのタイミング調律、collision経路のパリィ対応、デバッグ可視化の常設。

## 4. 主要な確認済み問題（要修正候補）

| 優先度 | 問題 | 根拠 | 影響 |
|---|---|---|---|
| P0 | 予兆が地面円のみで、Silver Palace的な「敵の攻撃に重なる読みやすい警告」に弱い | `spawn_telegraph_marker` が地面Circleのみ。敵頭上/攻撃軌道/UI追従なし | いつパリィすべきか分かりにくい |
| P0 | 入力時VFX（ガードリング/スパーク）と成功時VFXが視覚的に近く、誤認しやすい | `handle_parry` が入力時にSpark+Ring、成功時もRing/Explosion/Parry粒子 | 成功したか誤解する |
| P1 | パリィ成功/失敗のテキスト・音・色はあるが、失敗（Whiff/Blocked）の視覚が弱い | WhiffはSE+HUD結果のみ。Blockedはポップアップなし | 失敗理由が分からない |
| P1 | `damage_detection_collision_start` がパリィ不可/パリィ窓/回避i-frame詳細を考慮しない | `src/gameplay/character/damage.rs:350-400` | DamageArea経路で判定不整合の恐れ |
| P1 | タイミング表示が「予兆残り」と「実際のパリィ窓(0.22s)」で別物 | HUDはTelegraphMarker残りを見てPARRYプロンプト表示。実成功は damage着弾時の `parry_window` | 早押し/遅押しの学習が難しい |
| P1 | 予兆位置は地面ターゲット中心。カメラ/敵姿勢/高さで視認性が変わる | `telegraph_target` + `ground_disc_transform` | ドラゴンの大型モデルで見落とす |
| P2 | `Bite`/`TailSweep` のみパリィ可能で、プレイヤーが全攻撃に期待すると失敗する | `is_parryable` 対応 | 色学習が必須だがチュートリアル不足 |
| P2 | `Hurt` popup時に `dodge_fail_count` を加算する箇所がある（通常被弾） | `damage_detection` 末尾付近 | 統計/デバッグのノイズ |
| P2 | パリィ反射は source 1体優先・fallback単体 | `reflect_source` 処理 | 複数ヒット状況で説明しづらい（現状は稀） |
| P2 | 一部演出系がpause/設定ガード不足（hit_stop/shake等は既知） | design doc / コード確認 | 体感の一貫性低下 |

## 5. 「なぜ分かりにくいか」の実装的理由

- 予兆は **地面にある**（敵の身体や武器の振りに重ならない）。
- 黄色予兆は出るが、プレイヤーが押すべき瞬間は「グリント+点滅速度+HUDテキスト」に分散。Silver Palaceのような明確なリング収束/敵基準表示に比べ弱い。
- RMBを押した瞬間にガード演出が出るため、**押した=成功**と誤認しやすい。
- 成功は `PARRY!` と強VFXが出るが、**失敗は小さく**、何が悪かったか（早い/遅い/不可攻撃/スタミナ不足）が瞬時に読みにくい。
- パリィ窓が0.22sと短く、クールダウン0.9s・空振り硬直0.45sがある。学習前は失敗が連続しやすい。
