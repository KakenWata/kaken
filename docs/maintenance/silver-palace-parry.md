# 白銀の城式パリィシステム（タイミング勝負ディフェンス）

ドラゴン戦の被弾防御を「ガードのチャージ＝完全防御」から
「白銀の城（Sword of the Stranger 系）式のタイミング勝負」へ再設計した記録。

## 旧仕様（問題点）

- 右クリック長押し 2.0 秒で `GuardLevel::Level3` に到達。
- Level3 は**あらゆる攻撃を 100% 軽減＋全ダメージ反射**。
- 結果として「RMB をずっと押しっぱなしにする」のが最適解になり、
  パリィのタイミング要素が存在しなかった。

## 新仕様（白銀の城のコアループを本作へ適合）

| 要素 | 白銀の城 | kaken での実装 |
|---|---|---|
| 黄色攻撃＝パリィ可能 | 通常技の予兆が黄色 | `DragonAct::is_parryable()`：**Bite / TailSweep のみ true**。テレグラフ・攻撃ゾーンを金色に |
| 赤攻撃＝パリィ不可 | 掴み・範囲技は赤 | **Breath / Charge / Swoop**。テレグラフ・ゾーンを赤系に |
| 被弾直前にパリィ入力 | 専用パリィボタン | 右クリック**タップ**で `parry_window = 0.22s` を開く。長押しは従来どおりガードチャージ（タップと長押しを時間で分離） |
| パリィ成功 | 無効化＋反撃ゲージ | ダメージ無効化＋`PARRY_DAMAGE_MULTIPLIER` で反射＋**反撃窓 2.5 秒**（近接ダメージ ×1.5）＋既存の ParryRing/ヒットストップ/揺れ |
| パリィ失敗 | 被弾 | 窓が閉じる前にパリィ可能攻撃が来なければただの空振り。赤攻撃は窓中でも防げない |
| JUST 回避 | 赤技の完全回避→スローモーション | 既存の `is_just_dodge` に加え、回避成功で `HIT_STOP_ON_DODGE_SECS = 0.18s` のヒットストップ（`fx_hitstop_enabled` 設定に従う） |
| ガード | （本家に無し） | チャージ式軽減は残すが **Level3 を 100%→80% 軽減**に弱体化。赤攻撃への抑止力を残し、パリィの価値を確保 |

## 実装の要点

### パリィ可否の伝播

`apply_zone_damage` に `parryable: Option<bool>` を追加。
敵→プレイヤーの命中時に `Some(false)`（赤）なら被弾者の
`pending_unparryable` を立てる。`damage_detection` で
`parry_window > 0 && !pending_unparryable` の時だけパリィ成功。
パリィ可・不可が同一フレームに混在した場合は安全側（失敗）に倒す。

### タップ/長押しの分離（`handle_guard`）

- `just_pressed(Right)` → `parry_window` を開く（クールダウン 0.9 秒）。
- 押下中かつ `parry_window > 0` → ガードを構えない（窓を優先）。
- 窓が閉じても押し続けていれば → その時点からガードチャージ開始。
- 離した場合は窓だけが残り、最大 0.22 秒間パリィ判定が有効。

### 反撃窓

パリィ成功時に `parry_counter_timer = 2.5s`。
`handle_normal_attack` で `SwordAttack.damage` 生成時に
`PARRY_COUNTER_DAMAGE_MULTIPLIER = 1.5` を乗算。

### 観測手段

- コンバットデバッグ HUD（開発者設定）に
  パリィ窓・クールダウン・反撃窓・保留ダメージの行を追加。
- `RunStats::parry_count` はタイミングパリィ成功のみを数える
  （スコアのパリィボーナスが「ガード置きっぱなし」では稼げなくなった）。

## 変更ファイル

- `combat.rs` — パリィ定数群、`GUARD_LEVEL3_REDUCTION` 1.0→0.8
- `character.rs` — `parry_window` / `parry_cooldown` / `parry_counter_timer` / `pending_unparryable`
- `character/damage.rs` — `apply_zone_damage` の `parryable` 引数、`damage_detection` のパリィ判定・タイマー減算
- `dragon.rs` — `DragonAct::is_parryable()`
- `dragon/attack.rs` — テレグラフ/ゾーンの色分け、パリィ可否伝播、JUST回避ヒットストップ
- `player/attack.rs` — `handle_guard` のタップ/長押し分離、反撃窓ダメージ、ホーミング剣の弱体化
- `fx/hit_stop.rs` — `HIT_STOP_ON_DODGE_SECS`
- `menu/hud/tutorial.rs` — 操作説明を「タップ:パリィ / 長押し:ガード」に更新
- `menu/hud/combat_debug.rs` — パリィ状態のデバッグ行

## 視認性・手触りの強化（第2弾）

「ただのガードに見える」「見た目が地味」というフィードバックを受け、
パリィをガードと明確に区別する演出を追加した。

- **押下時の即時フィードバック**（`handle_guard`）：パリィ窓が開いた瞬間に
  武器を構える風切り音（`play_combat_wind_cut`）＋小さな火花
  （`FxKind::Guard`、`fx_parry_effect_enabled` で制御）。
  「押した」ことが音と粒子で即座に分かる。
- **成功時の「PARRY!」ポップアップ**（`character/damage.rs`）：
  `Text2d` でキャラクター頭上に金色の文字を出し、ポップ→上昇→
  フェードアウト（0.9秒）。`fx_parry_effect_enabled` で制御。
  リングパーティクル・ヒットストップ・画面シェイクと合わせて
  「受け流し成功」が一目で分かる。
- **テレグラフの明滅**（`dragon/attack.rs`）：`TelegraphMarker` に
  `parryable` フラグを追加し、パリィ可能な予兆（金）はアルファを
  周期的に明滅させる。パリィ不可（赤）は静止のまま。
  「光る＝パリィ可／静止＝回避のみ」の色＋動きの二重符号化。

## 残課題（100%再現との差分）

- **青攻撃（強攻撃での割り込み）**：本作に「強攻撃」概念が無いため未実装。
- **パリィ用の専用モーション**：現在は既存のガード構えを流用。
  白銀の城の「鍔迫り合い」的な専用アニメーションは素材待ち。
- **ブレイクゲージ／怯みゲージ**：パリィ・回避で削れる敵の体勢ゲージは
  未実装（ドラゴンの既存 `Stagger` とは別系統）。今後の拡張余地。
