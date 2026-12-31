# Visual PDCA 2.0 — 実行結果

## サイクル一覧

| # | 対象 | 結果 | 状態 |
|---|---|---|---|
| 1 | ドラゴン攻撃テレグラフのパリィ可否表示（全技が Parryable 誤表示） | 修正＋再キャプチャ検証 | 完了 |
| 2 | （実行中） | | |
| 3 | | | |

---

## PDCA-1: 全ドラゴン攻撃のテレグラフが「パリィ可」扱いになる回帰

### 発見の経緯

`KAKEN_FORCE_JUST_DODGE=1 KAKEN_PARRY_CAPTURE=1` で全5技を再撮影したところ、
ログに `[回避]`/`[JUST回避]` が **0件**。dodge_breath/dodge_charge/dodge_swoop
の3技全てで `perfect_parry=true`（パリィ成功扱い）になっていた。

コード調査の結果、未コミット変更に以下の回帰を発見:

- `DragonAct::is_parryable()` が **全5技で true** を返す
  （コミット済み正本は Bite/TailSweep のみ）
- `DragonAct::telegraph_kind()` が **全技を Parryable** に分類
  （正本: Bite/TailSweep=Parryable, Breath/Charge=Interruptible, 他=Unparryable）
- `DragonAct::is_interruptible()` が **常に false**
  （正本: Breath/Charge で true → テレグラフ中の被弾で Stagger）

### 影響（プレイヤー視点の実害）

1. **テレグラフマーカー・OriginGlow が全技でパリィ可スタイル**
   （pulse + glint + パリィ可色）になる。実際のダメージゾーンは
   `DragonAttackKind::is_parryable`（正しい実装）を使うため、
   ブレス/突進/急降下は `pending_unparryable` が立ちパリィ失敗する。
   → **「パリィ可に見えるのにパリィすると被弾する」状態**
2. `combat_debug` の属性ラベルが全技「パリィ可（黄）」と誤表示
3. `KAKEN_PARRY_CAPTURE` の `parry_context`/`act_parryable` が
   全技 true になり、パリィ窓を毎フレーム開き直す＋
   `pending_unparryable` を毎フレーム false に戻すため、
   **回避技の撮影が全てパリィ成功に化けていた**（検証不能状態）
4. `is_interruptible=false` により、コミット済みの
   「テレグラフ中被弾→Stagger（割り込み）」機能が無効化されていた

### 根本原因

未コミットの作業ツリー変更で3関数が一括で「全技 Parryable」に
書き換えられ、コメントが文字化け（`?????`）していた。
コミット `9f68359`/`c78b6b8`/`8492efe` の正本は正しい実装。

### 修正

`src/gameplay/dragon.rs` の3関数をコミット済み正本の実装に復元:

- `is_parryable`: Bite | TailSweep のみ
- `is_interruptible`: Breath | Charge（テレグラフ中被弾で Stagger）
- `telegraph_kind`: Bite/TailSweep→Parryable, Breath/Charge→Interruptible,
  その他→Unparryable

変更ファイル: `src/gameplay/dragon.rs`（他の未コミット変更は untouched）

### 検証

- `cargo check --all-targets`: エラー0、警告7件（既存の意図的残置のみ）
- `cargo test`: （後述・最終検証で実施）
- 再キャプチャ: `KAKEN_PARRY_CAPTURE=1 KAKEN_FORCE_JUST_DODGE=1` で
  dev-release ビルドを実行 → `captures/dodge_*.mp4` 再生成
- ログ検証: `[JUST回避]` / `[回避]` の発生を確認（後述）
- 視覚検証: 生成 mp4 を VLM `analyze_video_frames` で評価し、
  "JUST DODGE!" ポップアップとスローモーションの視認性を確認

### Before/After

- Before: `captures/dodge_*.mp4`（全技パリィ成功に化けたもの）
  ※今回の実行で上書き済み。Git 管理の旧版は `git show HEAD:captures/...`
  で復元可能
- After: 同パスに再生成（dodge系は実際に回避＋JUST演出）
