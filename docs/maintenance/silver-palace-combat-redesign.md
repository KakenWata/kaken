# Kaken 戦闘システム全面改修：白銀の城（Silver Palace）準拠 監査・設計書

作成日: 2026-12-25  
対象: `c:\Rust\kaken`（Bevy 0.19 / Avian3D 0.7 / bevy_kira_audio 0.26 / bevy_hanabi 0.19）

---

## 1. 既存実装の全面監査（コード上の事実）

### 1.1 プレイヤー側・共有戦闘システム

#### 右クリック・パリィ（`src/gameplay/combat.rs`, `src/gameplay/player/attack.rs`, `src/gameplay/player/guard_shield.rs`）
- **現状**: 旧「長押し段階ガード（`GuardLevel`）」は**完全に廃止済み**（`AGENTS.md` および `docs/maintenance/silver-palace-parry.md` と実コードが乖離）。
  - `combat.rs:22-24`: 右クリックは `just_pressed` エッジトリガのパリィ専用。長押し2フレーム目以降は無反応。
  - `character/damage.rs:43-51` (`calculate_damage`): パリィ成功時は被弾 `0` / 反射 `1.0` 倍、それ以外は `100%` 素通し。
  - `guard_shield.rs:19-257`: `parry_window > 0.0` の間のみ半透明の金色ヒーターシールド＋暗鋼リムをパルス表示。
- **定数 (`combat.rs`)**:
  - `PARRY_WINDOW_SECS = 0.22`、`PARRY_COOLDOWN_SECS = 0.9`
  - `PARRY_COUNTER_WINDOW_SECS = 2.5`、`PARRY_COUNTER_DAMAGE_MULTIPLIER = 1.5`
  - `PARRY_DAMAGE_MULTIPLIER = 1.0`、`PARRY_WHIFF_RECOVERY_SECS = 0.45`
  - `PARRY_REACTOR_GAIN = 20.0`、`REACTOR_SKILL_COST = 30.0`、`REACTOR_COOLDOWN_MULTIPLIER = 0.5`
  - `BREAK_GAUGE_MAX = 100.0`、`PARRY_BREAK_GAIN = 34.0`、`BREAK_GAUGE_DECAY_PER_SEC = 3.0`
- **入力 (`player/attack.rs:1691-1763`)**:
  - `combat_state == Idle && parry_cooldown <= 0.0 && parry_recovery <= 0.0 && just_pressed(Right) && parry_stamina >= 30.0`
  - スタミナ不足時は無反応（SE/VFX/通知なし）。
- **判定 (`character/damage.rs:404-864`)**:
  - `team == Player && parry_window > 0.0 && !pending_unparryable` で成功。
  - 成功時: `parry_window = 0.0`, `parry_counter_timer = 2.5`, `reactor_gauge += 20.0`（上限なし）, 反射ダメージ適用＋ドラゴンに `break_gauge += 34.0`。
  - 空振り時: `parry_window` が自然終了した瞬間 `parry_recovery = 0.45`, `last_defense_result = ParryWhiff`, `play_parry_whiff`。

#### 回避・JUST DODGE（`src/gameplay/combat.rs`, `src/gameplay/player/movement.rs`, `src/gameplay/player/animation.rs`）
- **現状**: **JUST DODGE 判定自体は実装済み**だが、カウンター連携・スローモーション・独立回避の整理が未完成。
  - 入力: 独立回避キーはなく「移動しながら `Space`（`jump_allowed` 時のみ）」。
  - `DODGE_ACTIVE_SECS = 1.15`、`JUST_DODGE_WINDOW_SECS = 0.4`（`dodge_timer > 0.75`）。
  - `is_evading` はロール全体（`combat_state == Dodging`）が無敵。
  - 復帰は `animation.rs:748-756` の `roll_node.is_finished()` 依存。`dodge_cooldown = 1.0` が `DODGE_ACTIVE_SECS (1.15)` より短い。
  - JUST 回避成功時: `HIT_STOP_ON_DODGE_SECS = 0.18` だが、実装は **`Time<Virtual>` 速度 `0.0` の完全停止**でありスローモーションではない。
  - **カウンター連携なし**（ダメージ倍率・リアクター獲得・派生攻撃なし）。

#### スタミナシステム（`src/gameplay/combat.rs`, `src/gameplay/character.rs`, `src/gameplay/character/damage.rs`）
- 汎用スタミナではなく「パリィ専用」の `parry_stamina`（最大 `100.0`, 消費 `30.0`, 回復開始遅延 `0.9s`, 回復速度 `25.0/s`）。
- 消費するのは `handle_parry` のみ。通常移動・ダッシュ・通常攻撃・回避ロール・スキル Q/E はすべて非消費。
- 敵（ドラゴン）にも同フィールドが存在し毎フレーム回復計算が回っている。
- スタミナ不足時は無言スキップで通知 SE/UI が弱い。
- 左下HUDからスタミナゲージは撤去されており、右下パリィアイコンの暗幕表示のみ。

#### 通常攻撃・カウンター・スキル（`src/gameplay/player/attack.rs`, `src/gameplay/player/skill.rs`）
- 通常攻撃: `AttackClip` 9種、コンボ上限20、ヒット時のみ `combo_step` 加算、`combo_attack_damage` 15→18→22(+2/段, 上限50)。
- パリィカウンター: `parry_counter_timer > 0.0`（2.5s）の間、通常攻撃の生成ダメージが `×1.5`（タイマー未消費）。**専用派生・SE・カメラ・VFXなし**。
- JUST 回避カウンター: **未実装**。
- スキル Q（ホーミング氷剣3本, CD `3.0s`）/ E（氷の波, CD `5.0s`）: **完全クールダウン制・スタミナ非消費**。リアクター `>= 30.0` で `30.0` 消費し CD を `0.5` 倍に短縮。
- 競合: 攻撃中/詠唱中/回避中は**パリィ・回避によるキャンセルが一切不可**。一方 `CombatState` に `Parrying` が無いため、パリィ窓を開いたまま攻撃/回避/スキルを開始可能。

### 1.2 ドラゴンAI・攻撃予告・リアクション

#### ドラゴン攻撃・AI（`src/gameplay/dragon.rs`, `src/gameplay/dragon/behavior.rs`, `src/gameplay/dragon/attack.rs`）
- 全5技（`TelegraphKind` は 3色対応済み）:
  - **黄色 `Parryable`**: `Bite`（予兆 `0.55s`）, `TailSweep`（予兆 `0.8s`）
  - **青 `Interruptible`**: `Breath`（予兆 `1.5s`, 発射遅延 `+0.5s`）, `Charge`（予兆 `1.0s`）
  - **赤 `Unparryable`**: `Swoop`（予兆 `0.9s`, `_` フォールスルー）
- AI状態機械: 常に単発 `Idle -> Telegraph -> Attack -> Recover -> Idle`。**連続攻撃・派生技・フェーズ固有連携なし**。
- 予兆マーカー: 地面の `Circle::new(1.0)`（`StandardMaterial`, `unlit: true`）。`Breath` は予兆終了後に `0.5s` 発射遅延があるためマーカー消失後に空白が生まれる。`Swoop`（赤）は点滅もグリントもない。
- 怯み・ブレイクゲージ: `break_gauge`（最大 `100.0`, パリィ反射 `+34.0`, 減衰 `3.0/s`）。ただし `behavior.rs:206-210` で **RNG 35% 怯みや青割り込み怯みでも `break_gauge = 0.0` にリセットされてしまう**。また通常怯みとブレイク怯みの持続が一律 `0.9s` で差がない。
- アニメーション: 実GLBは0本。`procedural_animation.rs` の14本のコード生成クリップで稼働中。

### 1.3 VFX・カメラ・サウンド・HUD・デバッグ・ネットワーク

- **VFX (`src/vfx/`, `src/gameplay/fx/`, `assets/shaders/`)**:
  - 3層構造（Hero Core WGSL + Hanabi装飾 + Juice）が既に存在し再利用可能。
  - `stylized_impact_flare.wgsl:73`: 極座標 `in.uv` を直交座標として `cross_mask` 計算しているバグあり。
  - `src/vfx/materials.rs`: 全シェーダーが `.ice()` パレットのみ（白銀〜黄金のパリィ色や青銅/深紅/氷蒼の区別なし）。
  - `fx/trail.rs:84`: `Dash` トレイルにもオレンジの `emissive` が付いている。
- **カメラ・ヒットストップ (`src/gameplay/camera.rs`, `src/vfx/juice.rs`, `src/gameplay/fx/hit_stop.rs`, `src/gameplay/fx/screen_pulse.rs`)**:
  - `juice.rs:94-110` が `fx_hitstop_enabled` / `fx_screen_shake_enabled` を無視している。
  - `apply_camera_fov` と `JuiceFovPunch` が競合し、設定変更時に古い `base_fov` を使う。
  - `PlaceholderAnimator` と `HitFlash` がドラゴンの `Transform.scale` を奪い合う。
  - `apply_hit_stop`, `apply_screen_shake`, `update_damage_numbers`, `update_hit_flashes`, `despawn_expired_effects`, `update_player_hurt_flash` が `PauseMenuState.open` を参照していない。
- **サウンド (`src/gameplay/sound/`)**:
  - `bevy_kira_audio` で 43 本ロード済み。**`combat_guard_1.wav` / `combat_guard_2.wav` がディスクにあるが未ロード**。
  - グローバルな多重再生抑制なし。`combat_sword_hit_1.wav` が通常命中・木箱・クリスタル・被弾・パリィ直前に鳴りすぎる。
  - ジャスト回避成功・カウンター発動・ブレイク発動・予兆グリント同期・パリィ失敗（被弾/空振り）の専用再生分離が未整備。
- **HUD・デバッグ (`src/menu/hud/`, `src/menu/settings/`)**:
  - `combat_gauges.rs`: REACT / BREAK / COUNTER ×1.5 / TIMING バーが存在（スタミナゲージは撤去済み）。
  - `combat_debug.rs`: ASCIIタイムライン付きで非常に充実しており拡張しやすい。
  - `perf.rs`: 左上固定で `quest.rs` と位置が重なる。
  - `show_cooldown_debug`: 保存・UIはあるが未接続のデッドトグル。
- **ネットワーク同期**: `src/` 内にマルチプレイ・リアルタイム同期コードは**存在しない**（オンラインランキングの HTTP 通信のみ）。したがって戦闘システム改修によるネット同期破壊リスクはなし。

### 1.4 確認された重大不具合まとめ

1. **`damage.rs:519-556` / `462-468`**: パリィ不可攻撃被弾時に `parry_window` を 0 にクリアせず、後から空振り硬直（0.45s）＋`ParryWhiff` 上書き＋空振りSEが誤発火。
2. **`damage.rs:498-506`**: 無敵時間中のダメージが破棄されず持ち越され、無敵終了直後に被弾する。
3. **`gameplay/mod.rs`**: `damage_detection` と `handle_parry` / `update_dragon_attacks` / `player_move` / `act_player_skill` の実行順序が未固定。
4. **`damage.rs:350-399`**: 物理コリジョン経路 `damage_detection_collision_start` がポーズ・回避・JUST回避・パリィ不可を無視。
5. **`dragon/behavior.rs:206-210`**: ランダム怯みや青割り込みでも `break_gauge` が 0 に消滅。
6. **`dragon/attack.rs:413-423` vs `1628`**: `Breath` 予兆マーカーが発射 `0.5s` 前に消失。
7. **`vfx/juice.rs:94-110`**: `fx_hitstop_enabled` / `fx_screen_shake_enabled` 設定を無視。
8. **`assets/shaders/stylized_impact_flare.wgsl:73`**: 極座標UVを直交座標としてクロスフレア計算。
9. **`damage.rs:508`**: パリィ成功時にも `play_combat_sword_hit` が同時再生。
10. **ポーズ未対応システム**: `hit_stop.rs`, `camera.rs::apply_screen_shake`, `damage.rs`, `fx/particles.rs`, `hud/hp.rs`。
11. **`movement.rs:201-206`**: ダッシュジャンプのみ `parry_recovery` チェック漏れ。
12. **`apply.rs:43` vs `vfx/juice.rs:152-158`**: FOV設定変更と `JuiceFovPunch` の `base_fov` 競合。
13. **`dragon/presentation.rs:50` vs `damage.rs:1153`**: ドラゴンスケールの競合。
14. **`damage.rs:840-863`**: パリィ反射先が「最初の敵1体」固定（攻撃元IDを保持していない）。

---

## 2. 白銀の城（Silver Palace）戦闘仕様調査

Web検索で確認できた公式・攻略情報（game8 / elementagames / prydwen / kaiden / topuplive / sosyage-meister / kamigame）を**確認済み事実**と**未確認事項**に分離して記録する。

### 確認済みの本家仕様
| 項目 | 本家仕様（確認済み） |
|---|---|
| **黄色予兆** | パリィ可能攻撃。命中直前にパリィ入力（スタミナ消費）でダメージ軽減・無効化、敵のブレイク（気絶/Stun）ゲージ増加、アルティメット/リアクター系エネルギー蓄積。直後の通常攻撃で**パリィ反撃（Parry Counter）**へ移行。 |
| **赤色予兆** | パリィ不可攻撃。必ず回避で対処（スタミナ消費）。命中直前の回避で**ジャスト回避（Perfect Dodge）**になり、回避後の攻撃入力で**回避反撃（Dodge Counter）**へ移行。 |
| **青色予兆** | 大技・構え攻撃。防御・回避ではなく、**強力な攻撃やスキルを当てて行動を中断（Interrupt）**させる。 |
| **スタミナ** | **パリィと回避の両方がスタミナを消費**する。乱打・過剰回避するとスタミナが枯渇し防御不能になる。 |
| **ブレイク / 処刑** | 攻撃・パリィで敵の気絶/ブレイクゲージが蓄積し、MAX で一定時間ブレイク（気絶・行動不能・弱体化）。ブレイク中に高火力の致命攻撃（Execution）が可能。 |
| **リアクター / 銀雫** | 戦闘行動・反撃でエネルギー（銀雫 / Reactor Energy）が蓄積し、満タンで強化アクション（奇襲・連携）へ繋げる。 |
| **演出・音・カメラ** | パリィ/ジャスト回避成功時のスロー演出、動的カメラ/FOV変化、金属的なパリィSE、予兆色と同期した明確な視覚・音響手がかり。 |
| **攻撃キャンセル** | パリィは進行中の行動を割り込んで発動可能（被弾直前に反応できる操作感）。 |

### 未確認事項（推測で確定しないもの）
- 本家の厳密なフレーム単位のパリィ受付時間・無敵時間・スタミナ数値（最大値、1回消費量、回復開始遅延、毎秒回復量）。
- 本家における通常攻撃・通常移動の正確なスタミナ消費有無（攻略資料では「パリィと回避が消費」と明記されているが、通常移動・通常攻撃は消費しない前提で Kaken に適合する）。
- 本家におけるパリィ成功時のスタミナ返還量の正確な数値（コミュニティ言及はあるが公式数値は未確認。**Kaken では過剰にならない範囲で定数化し、調整可能にする**）。
- 本家のパリィ失敗（空振り/赤被弾）時の硬直秒数の厳密値。

---

## 3. 現状（Kaken）と本家（白銀の城）の差分表

| 要素 | 白銀の城（本家） | Kaken 現状 | ギャップ・改修方針 |
|---|---|---|---|
| **黄色予兆（パリィ）** | 命中直前にパリィ→無効化＋反撃＋ブレイク蓄積 | `Bite`/`TailSweep` が黄・明滅・2段グリント | 予兆リング・発光を強化。発射/判定タイミングと完全同期。 |
| **赤予兆（回避）** | パリィ不可→回避/ジャスト回避→回避反撃 | `Swoop` のみ赤・静止・グリントなし | 赤予兆にも脈動・空間警告・回避グリントを追加。`DragonAttackKind::Swoop` を明示化。 |
| **青予兆（中断）** | 強攻撃/スキルで中断 | `Breath`/`Charge` が青（どんなダメージでも確定中断、`Breath` は0.5s空白あり） | マーカーを弾発射まで維持。中断時に専用「INTERRUPTED!」＋青破砕VFX＋怯み強化。 |
| **スタミナ** | パリィ・回避が共通スタミナ消費 | `parry_stamina` のみ（回避は非消費）、不足通知なし、左下HUDなし | **共通戦闘スタミナに統合**（通常移動・通常攻撃・スキルQ/Eは非消費！）。パリィ・回避で消費、不足時にSE＋ゲージ点滅＋フィードバック。 |
| **パリィ入力・キャンセル** | 行動中にも割り込みやすい反応性 | `Idle` 時のみ、窓中も攻撃/回避/スキル可能、被弾後二重ペナルティ | **不具合修正**（`ParryBlocked` で窓クリア、無敵中ダメージ破棄）、`CombatState` 整合、攻撃硬直終盤/詠唱終盤からの防御キャンセル許容。 |
| **パリィ成功後** | パリィ反撃（専用演出・高火力） | 2.5s間通常攻撃 ×1.5 のみ（未消費・演出差なし） | **1発強化の重厚カウンター（または窓内強化）＋専用VFX/SE/カメラ/踏み込み**。 |
| **JUST回避・回避反撃** | スロー演出＋回避反撃 | 完全停止0.18s＋ポップアップのみ。反撃なし | **本物の時間減速（スローモーション 0.22x）**＋空間歪み/青銀VFX＋専用SE＋**Dodge Counter 窓**＋リアクター少量獲得。 |
| **ブレイク / 致命** | ゲージ満タンで長時間行動不能＋高火力致命 | RNG怯みでゲージ消失。Stagger 0.9s 一律 | **ブレイクゲージ保護**（ブレイク発動時のみ消費）。ブレイク中は **3.5s 行動不能＋被ダメージ ×1.5（Execution/弱体ボーナス）**＋専用VFX/SE/カメラ。 |
| **ドラゴン連撃・AI** | 連続攻撃・緩急・対応の読み合い | 単発ループのみ（`Idle->Telegraph->Attack->Recover`） | **フェーズ2/3で連続攻撃（例: Bite→TailSweep、Charge→Swoop）**を既存状態機械の上で安全に追加。 |
| **VFX・Shader** | 白銀・黄金・重厚・幻想的・HDR | `.ice()` 単色のみ、`impact_flare` 極座標バグ、`Dash` トレイル色不整合 | バグ修正＋`parry_gold` / `perfect_dodge` / `break_nova` / `interrupt_blue` マテリアル＆メッシュ＋ポストプロセス演出。 |
| **サウンド** | 金属的パリィ・回避・カウンター・ブレイク分離 | `combat_sword_hit` 過剰流用、`combat_guard_{1,2}` 未ロード、多重抑制なし | `combat_guard_{1,2}` 活用＋イベント別音程/音量分離＋最小再生間隔（スパム防止）。 |
| **HUD / デバッグ** | スタミナ・予兆・反撃・ブレイクが直感的 | スタミナ非表示、`perf.rs` 重なり、`show_cooldown_debug` 死蔵 | 左下/中央に自然なスタミナ・反撃状態・ブレイク強化、`combat_debug.rs` 全面拡張、`show_cooldown_debug` 接続、`perf.rs` 重なり解消。 |

---

## 4. 改修設計書（段階的実装計画）

### 原則
- **既存システムを再利用**し、重複機構を作らない（`Character`, `combat.rs`, `damage.rs`, `dragon/behavior.rs`, `vfx/`, `screen_pulse.rs`, `combat_gauges.rs`, `combat_debug.rs`）。
- **スキル Q / E はクールダウン制のまま維持**し、スタミナを一切消費させない。
- **新機能・新演出は `constants.rs` の `const bool` と `GameSettings` で切替可能**にする。
- **Bevy 0.19 準拠・依存クレート追加なし**。
- **全システムで `PauseMenuState.open` を尊重**する。

### フェーズ5：スタミナ・パリィ・回避・ダメージ統合
- `combat.rs`:
  - 共通戦闘スタミナ定数（`COMBAT_STAMINA_MAX = 100.0`, `PARRY_STAMINA_COST = 28.0`, `DODGE_STAMINA_COST = 25.0`, `PARRY_STAMINA_REFUND = 14.0`（パリィ成功時のみ一部返還して連撃を捌きやすくする）, `COMBAT_STAMINA_REGEN_PER_SEC = 28.0`, `COMBAT_STAMINA_REGEN_DELAY = 0.8`）。
  - 既存シンボル `PARRY_STAMINA_*` はエイリアス/整理で互換維持。
  - 機能トグル `const bool`: `SILVER_PALACE_COMBAT_REWORK = true`, `ENABLE_DODGE_COUNTER = true`, `ENABLE_SLOWMO_ON_JUST_DODGE = true`, `ENABLE_DRAGON_COMBO_CHAINS = true`, `ENABLE_PARRY_CANCEL = true`, `ENABLE_EXECUTION_BONUS = true`。
  - `DefenseResultKind` に `StaminaDepleted`, `InterruptSuccess`, `BreakTriggered`, `CounterHit` を整理追加（HUD/デバッグで明確に区別）。
- `character.rs`:
  - 既存フィールドを活用しつつ、`dodge_counter_timer`, `just_dodge_slowmo`, `last_hit_source: Option<Entity>`, `stamina_flash_timer`, `counter_strike_ready: bool`, `dragon_broken_timer: f32` 等を最小追加。
  - 既存 `parry_stamina` を共通戦闘スタミナとして Player でのみ消費・回復（敵では無駄な回復計算をしない）。
- `character/damage.rs`:
  - **バグ修正1**: `ParryBlocked` 時に `parry_window = 0.0` を即クリア（二重ペナルティ解消）。
  - **バグ修正2**: 無敵中（`invincibility_remaining > 0.0`）は `damage_detection_total = 0`, `damage_detection_position = None`, `pending_unparryable = false` で完全破棄。
  - **バグ修正3**: `damage_detection_collision_start` に `pause_menu.open` / `is_evading` / `is_just_dodge` / `pending_unparryable` を統合。
  - **バグ修正4**: パリィ反射先を `last_hit_source`（攻撃元 `Entity`）優先にし、未設定時のみ既存フォールバック。
  - **バグ修正5**: `is_perfect_parry` 成功時に `play_combat_sword_hit` を鳴らさない。
  - **実行順序固定 (`gameplay/mod.rs`)**: `player_move` / `handle_normal_attack` / `handle_parry` / `act_player_skill` → `update_dragon_attacks` / `update_dragon_swoop` / `update_dragon_fire_blasts` → `damage_detection` の明示順序化。
  - **パリィ/回避キャンセル**: 通常攻撃の指定キャンセル区間以降（`progress >= 0.35`）およびスキル終盤から右クリックパリィ / 回避を許可。ただしパリィ窓中は攻撃/回避への誤上書きを防ぐか、カウンター移行時のみ即許可。
  - **ダッシュジャンプ** (`movement.rs`): `parry_recovery <= 0.0` チェック追加。回避ロールは `dodge_timer <= 0.0` でも安全に `Idle` 復帰できるよう二重ガードし、`dodge_cooldown` と `DODGE_ACTIVE_SECS` の整合を取る（`DODGE_COOLDOWN_SECS = 0.55`、`DODGE_ACTIVE_SECS` と `JUST_DODGE_WINDOW_SECS` を明確に分離して過剰無敵を防ぐ: **ロール全体の無敵ではなく回避前半の妥当な i-frame `DODGE_IFRAME_SECS = 0.42` + `JUST_DODGE_WINDOW_SECS = 0.24`**）。
  - **ポーズ修正**: `hit_stop.rs`, `camera.rs::apply_screen_shake`, `damage.rs`, `fx/particles.rs`, `hud/hp.rs` に `PauseMenuState.open` ガード追加。

### フェーズ6：ドラゴンAI・連続攻撃・攻撃予告同期
- `dragon.rs`: `DragonAttackKind::Swoop` を明示化し `_` フォールスルー撤廃。`DragonBehavior` に `combo_queue: VecDeque<DragonAct>` / `broken_timer: f32` を追加。
- `dragon/behavior.rs`:
  - **バグ修正**: `break_gauge = 0.0` リセットを `break_ready` 時のみに限定（RNG怯み・青割り込みでゲージを消さない！）。
  - **ブレイク状態**: `break_ready` で `STAGGER_DURATION_BREAK = 3.5s`（通常怯みは `0.9s`、青中断怯みは `1.8s`）。ブレイク中は被ダメージ `×1.5`（致命/Execution ボーナス）。
  - **連続攻撃（連撃チェーン）**: Phase 2/3 で低確率〜中確率の安全な2段連携（例: `Bite -> TailSweep`, `TailSweep -> Bite`, `Charge -> Swoop`, `Breath -> Charge`）。1段目の `Recover` を短縮して次段 `Telegraph` へ自然遷移（予兆は必ず表示）。
  - **青予兆中断**: `Breath`/`Charge` の予兆中に通常攻撃/スキルで実ダメージが当たれば確定中断＋`"INTERRUPTED!"`＋青破砕VFX＋ブレイクゲージ少量加算（`+15.0`）。
- `dragon/attack.rs`:
  - **`Breath` マーカー同期**: マーカー寿命を `telegraph_duration + BREATH_FIRE_DELAY` まで延長し、発射瞬間の空白を解消。
  - **赤予兆（`Swoop`）視認性**: 静止円ではなく緩やかな脈動＋直前警告リング＋赤グリントを追加。
  - **予兆リング形状強化**: 地面マーカーに内側収縮リング（タイミングが直感的に分かる収縮インジケータ）を追加し、色＋動きの二重符号化を全3色で徹底。

### フェーズ7：カウンター・敵リアクション
- **パリィカウンター (`Parry Counter`)**:
  - パリィ成功で `parry_counter_timer = 2.5s` ＆ `counter_strike_ready = true`。
  - 窓内の通常攻撃で `×1.5`（ブレイク中ならさらに致命補正）＋強踏み込み＋専用白銀黄金斬撃VFX＋金属カウンターSE＋カメラFOVパンチ。
  - 1発撃ち終わったら `counter_strike_ready = false`（強化の爽快感を明確化しつつ、窓中は追撃にも `+20%` の余韻または1発 `×1.6` 消費型で明快にする → `PARRY_COUNTER_DAMAGE_MULTIPLIER = 1.6`, 消費後に残り窓あり）。
- **JUST回避カウンター (`Dodge Counter`)**:
  - JUST回避成功で `dodge_counter_timer = 2.0s`＋リアクター `+12.0`＋`just_dodge_slowmo`（`Time<Virtual>` を `0.22x` で `0.32s` 減速、`HIT_STOP_ON_DODGE_SECS` の完全停止を本物のスローモーションへ進化！）。
  - 窓内の通常攻撃で `×1.4`＋氷蒼白銀の閃光斬撃VFX＋専用SE。
- **敵リアクション**:
  - `PlaceholderAnimator` と `HitFlash` の `Transform.scale` 競合を解消（オフセット乗算方式へ）。
  - パリィ成功・ブレイク発動・青中断のそれぞれで異なる硬直・フラッシュ・衝撃波・カメラ揺れを発生。

### フェーズ8：VFX・サウンド・カメラ
- **Shader バグ修正**: `assets/shaders/stylized_impact_flare.wgsl` の直交座標クロスフレアを `vec2(cos(theta), sin(theta)) * r` から正しく計算。
- **Material パレット拡張 (`src/vfx/materials.rs`)**:
  - `SlashMaterial::silver_gold()` / `SlashMaterial::dodge_azure()`
  - `ShockwaveMaterial::parry_gold()` / `ShockwaveMaterial::dodge_silver()` / `ShockwaveMaterial::break_gold()` / `ShockwaveMaterial::interrupt_blue()`
  - `ImpactFlareMaterial::parry_gold()` / `ImpactFlareMaterial::dodge_silver()`
- **パリィ成功時演出**: 白銀〜黄金の大型衝撃波ドーム＋鋭い4点クロスフレア＋金属火花（Hanabi）＋白銀フラッシュ＋短時間ヒットストップ＋FOVパンチ＋彩度低下ビネットパルス。
- **Perfect Dodge 演出**: 空間歪み感のある氷蒼〜白銀のリング＋スローモーション（`0.22x`、`0.32s`）＋画面パルス（クールブルー系ビネット/彩度抑え）。
- **ブレイク発動演出**: 黄金〜白銀の大型ノヴァドーム＋放射スパイク＋強いヒットストップ＋シェイク＋カメラFOVパンチ。
- **トレイル修正 (`fx/trail.rs`)**: `Dash` トレイルのオレンジ emissive を氷蒼・白銀へ修正。
- **Juice 設定尊重 (`vfx/juice.rs`)**: `fx_hitstop_enabled` / `fx_screen_shake_enabled` を確実にチェックし、`apply_camera_fov` と `base_fov` を同期（毎フレーム設定値をベースとして参照）。
- **サウンド (`src/gameplay/sound/`)**:
  - 未ロードの `combat_guard_1.wav` / `combat_guard_2.wav` をロードしてパリィ構え/スタミナ不足/失敗時に使い分け。
  - イベント別の再生ヘルパー（`play_parry_success`, `play_parry_fail`, `play_perfect_dodge`, `play_counter_strike`, `play_dragon_break`, `play_dragon_interrupt`, `play_telegraph_glint`, `play_stamina_depleted`）と **最小再生間隔（クールダウン抑制）** を導入し、既存 wav のピッチ（`playback_rate`）・音量調整で多重再生や聴感の被りを防ぐ。

### フェーズ9：UI / UX・Developer デバッグ
- **`combat_gauges.rs`**:
  - スタミナゲージ（白銀〜金、消費直後は残像バー/遅延表現、不足時は赤くフラッシュ）を自然に統合。
  - `COUNTER ×1.6`（パリィ後・金）と `DODGE COUNTER ×1.4`（回避後・氷蒼）、`BROKEN ×1.5`（ドラゴンブレイク中・黄金点滅）を明確に区別表示。
  - パリィ成功・失敗・JUST回避・中断・ブレイクを明確に視覚表示（既存 `spawn_defense_popup` と統一）。
  - `TIMING` バーの `DODGE` 表示を実際の i-frame 基準に同期。
- **`combat_debug.rs` / `hud/`**:
  - スタミナ現在値/最大値・消費/回復・不足回数
  - パリィ受付時間・成功/失敗・連続攻撃状態
  - JUST DODGE 成功/失敗・スローモ残時間
  - ドラゴン攻撃予告種別・実判定タイミング・ブレイクゲージ・ブレイク残時間・連撃キュー
  - カウンター受付状態（Parry / Dodge / Break）
  - 未接続だった `show_cooldown_debug` を接続し、`perf.rs` を `quest.rs` と重ならない位置（左下上段または右下上段）へ調整。

### フェーズ10：テスト・実機検証
- ユニット＋統合テスト追加（`combat.rs`, `damage.rs`, `dragon/behavior.rs`, `fx/hit_stop.rs`, `vfx/`）:
  - パリィ成功/失敗/空振り/`ParryBlocked` 二重ペナルティ非発生
  - 無敵中ダメージの完全破棄
  - 連続攻撃チェーン遷移と予兆
  - JUST回避成功/通常回避/カウンター移行
  - スタミナ消費・回復・パリィ成功返還・不足時拒否
  - スキル Q / E のクールダウン独立・スタミナ非消費
  - RNG怯み/青割り込みで `break_gauge` が消えないこと、ブレイク満タン時のみ消費＋3.5s行動不能
  - ポーズ中のヒットストップ/シェイク停止
- `cargo check --all-targets` / `cargo test` 全件成功。
- 実機・キャプチャ手順で演出とFPSへの影響を確認し、検証結果を日本語ドキュメントに記録。

### フェーズ11：ドキュメント更新
- 本設計書に実装結果・テスト結果・実測性能を記録。
- `AGENTS.md` / `docs/maintenance/silver-palace-parry.md` / `docs/maintenance/known-issues.md` を最新実装に同期。
