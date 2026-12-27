# Parry Improvement Roadmap

## 0. 方針

- 既存の機能する判定（`handle_parry` / `apply_zone_damage` / `damage_detection`）は活かす。
- 先に「見える化・計測」を入れ、次に「タイミングと位置」を直し、最後に演出品質を上げる。
- 既存エフェクトを消すのではなく、**入力/予兆/成功/失敗/不可** を役割分離して整理する。
- 新規演出は `const bool` / `GameSettings` で切替可能にする（AGENTS.md方針）。

## Phase 1 (P0): 計測と可視化（挙動を変えずに真実を見る）

### 1-1. Combat debug拡張
- 対象: `src/menu/hud/combat_debug.rs`
- 表示:
  - parry_window残秒 / cooldown / recovery / stamina
  - 直近入力時刻（frame/time）
  - 直近攻撃名（Bite/TailSweep/...）/ parryable / pending_unparryable
  - 判定結果（Success/Whiff/Blocked/StaminaDepleted）と理由
  - damage_detection_total の有無
- 受け入れ: パリィ失敗時に「理由が1行で分かる」。

### 1-2. タイムラインログ/表示（開発時のみ）
- `handle_parry` 入力、`apply_zone_damage` 着弾、`damage_detection` 解決を同一タイム基準で記録。
- オプションでリングバッファを画面表示。
- 受け入れ: 1回の失敗をフレーム単位で追える。

## Phase 2 (P0): プレイヤーに「いつ押すか」を伝える

### 2-1. 予兆の2層化
- **地面層（現行）**: 危険範囲/着地点。維持。
- **タイミング層（新規）**: 敵攻撃基準のリング/弧。
  - 位置: 攻撃発生ボーン近傍（Bite=頭/顎、TailSweep=尾付け根〜軌道、Swoop=胴体前方）を基準にワールド空間配置。
  - 表示: カメラ向きビルボード。最小スクリーンサイズ clamp。
  - 動き: 収縮リングが「着弾タイミング」で閉じる。
  - 色: 黄=Parry、青=Interrupt、赤=Dodge。
- 注意: Silver Palaceの正確座標は未計測のため、Kakenドラゴンモデルで視認性検証して決める。

### 2-2. 着弾同期の修正
- Breathの「予兆終了→0.5s遅延→発射」をタイミング層に反映（マーカー寿命/収縮速度を実発射・実着弾基準へ）。
- 各攻撃に「判定有効開始/終了イベント」を明示（debug用）。

## Phase 3 (P1): 成功/失敗の識別

### 3-1. フィードバックの役割分離
- 入力受付: 小さなガードリング（現行流用可）だが色/規模を抑える。
- 成功: 大きな金白フラッシュ + `PARRY!` + 強SE + hitstop。
- 失敗(Whiff): 小さく曇った灰色/赤灰色 + `MISS`/`TOO EARLY`系（デバッグまたは設定時）+ whiff SE。
- 不可(Blocked): 赤×/紫赤フラッシュ + `UNPARRYABLE`/`DODGE!` 誘導 + 被弾反応。
- スタミナ不足: 既存のゲージ点滅 + 短いブザー/SE。

### 3-2. HUD
- 右クリックアイコンの近くに「入力受付」「成功」「不可」を色分け表示。
- 予兆が黄の時だけ `PARRY` を強調。青は `INTERRUPT`、赤は `DODGE` を表示。

## Phase 4 (P1): 判定の堅牢性

- `damage_detection_collision_start` をゾーン経路と同等のルールへ寄せる（pause/evade/just dodge/pending_unparryable/parry window考慮）。
- 反射対象の決定を攻撃ID単位で追跡（多段/複数体時の説明性向上）。
- `Hurt` 時の `dodge_fail_count` 加算条件を見直し（通常被弾と回避失敗を分離）。
- パリィ窓・クールダウン・空振り硬直の実機チューニング（値は定数化維持）。

## Phase 5 (P2): 演出品質（Silver Palace寄せ）

- 黄パリィ予兆: 金色リング + 収縮 + 終盤フラッシュ + 小ノイズ/グリント。
- 成功: カメラ微ズーム/FOVパンチ（既存juice活用）+ 明確な衝撃波。
- 成功後カウンター可能時: 武器/プレイヤー周辺に追撃チャンスの残光。
- すべて `GameSettings` / const bool で段階的にON/OFF。

## 実装アーキテクチャ（推奨）

```text
Dragon behavior/attack
  -> TelegraphSpawned { act, entity, anchor, expected_hit_at }
  -> TelegraphMarker (world) + TimingCue (world billboard)
  -> AttackHit { act, source, parryable, hit_time }
Player input
  -> ParryAttempted { time, stamina_ok }
  -> ParryWindowActive
Damage resolution
  -> ParryResolved { Success | Whiff | Blocked | TooEarly | TooLate }
UI/VFX/SFX
  -> subscribe to Resolved/Attempted/Telegraph
```

現行コードでも `TelegraphMarker` / `Character.last_defense_result` / VFX spawn があるため、まずは既存構造にイベント的フィールドを足す小改修が現実的。

## 必要アセット/VFX

- ワールド空間タイミングリング（mesh/material/shader or billboard sprite）
- 予兆アイコン（剣/盾/回避/割り込み）※UI用
- 失敗/不可用の小エフェクト（控えめ）
- 予兆用SE（任意、既存音のピッチ違いでも可）

## テスト戦略

1. ユニット/統合テスト
   - 窓内parryable着弾 => Success, damage 0, reflect発生
   - 窓外着弾 => Hurt
   - unparryable着弾 + 窓中 => Blocked, damage > 0, 窓クローズ
   - スタミナ不足 => 窓開かない
   - Whiff => recovery設定、Whiff結果
2. 実機シナリオ
   - Bite/TailSweepで各10回パリィ試行し成功/失敗理由を記録
   - Breath/Charge/Swoopで「パリィ不可が理解できるか」確認
   - 30/60/120fpsで窓体感確認
3. デバッグ
   - combat_debugで理由表示
   - capture (`parry_capture`) で回帰確認

## 優先順位（最短で分かりやすくする順）

1. Debug可視化（理由が見える）
2. 予兆タイミング層（敵基準の収縮リング）
3. 入力/成功/失敗の演出分離
4. Breath等の同期ズレ修正
5. collision経路の判定統一
6. 演出磨き込み

## 実装済み（2026-04 追補）

### 今回コードで反映したもの（検証済み: cargo check/test）
- src/gameplay/player/attack.rs
  - RMB入力時の Hero Core Ring（大きい衝撃波）を削除し、入力受付フィードバックを控えめ化（Guard spark + 既存GuardShield）。成功時の PARRY!/Explosion/Ring/ScreenPulse/HitStop とは役割分離。
- src/gameplay/dragon/attack.rs
  - パリィ可能（黄）予兆に収束リング（TelegraphTimingRing）を追加。外側(1.8x)→内側(0.95x)へ収束してタイミングを示す。
  - 黄予兆の色/脈動を終盤強調（白金寄り、収束）。
  - Breath予兆マーカー寿命に BREATH_FIRE_DELAY を加算し、予兆消失→発射までの空白を緩和。
  - update_telegraph_timing_rings システム追加。
- src/gameplay/mod.rs
  - update_telegraph_timing_rings をInGame更新へ登録。
- src/gameplay/character/damage.rs
  - damage_detection_collision_start で敵→プレイヤー衝突ダメージを「不可扱い（pending_unparryable=true）」にして誤パリィ成功を防止。無敵中の持ち越しも回避。
- src/menu/hud/combat_gauges.rs
  - 予兆種別に応じたプロンプト表示: 黄=Rクリック + PARRY/PARRY!、青=INTERRUPT、赤=DODGE/DODGE!（Rクリックアイコンは黄のみ）。

### 既存維持（今回変更していない）
- パリィ判定本体（parry_window / pending_unparryable / damage_detection の成功条件）
- 反射ダメージ・反撃窓・Reactor/Break加算
- 成功時VFX/SFX/HitStop/Shake/ScreenPulse
- ドラゴン攻撃分類（Bite/TailSweep=Parry可、Breath/Charge/Swoop=不可）

### 未実施/残課題
- 敵ボーン追従のワールド空間ビルボード（頭上固定リング）は未実装。現状は地面ターゲット位置の収束リング + 地面円。
- Too early / Too late の明示理由表示は未実装（debug結果は既存DefenseResultKindベース）。
- collision経路への「parryable属性」伝搬は未実装（安全側で不可扱い）。
- 実機での視認性・タイミング体感確認、スクリーンショット/動画取得はこの環境では未実施。
- Silver Palaceの正確な画面位置/サイズの実測比較は未実施（公開情報ベース）。
