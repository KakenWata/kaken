# 作業完了報告書 — コード調査・バグ修正・UI改善・構造整理

対象: COLD COLOSSEUM (kaken) / Rust + Bevy 0.19
実施日: 本スレッドの全作業（項目2〜11）

---

## 1. 実施内容

| 項目 | 内容 | 状態 |
|---|---|---|
| 2 | 剣の装備位置バグ修正 | 完了 |
| 3 | クエストUI改善（折り返し・視認性） | 完了 |
| 4 | 闘技場/エレベーター目的地マーカーとクエスト連動 | 完了 |
| 5 | スキルUIクールダウン円形表示 | 完了 |
| 6 | ポーズ/タイトル状態遷移（Home→タイトル） | 完了 |
| 7 | 設定画面の日本語統一・構成確認 | 完了 |
| 8 | ゲーム内カラーとBlender表示の差異調査→AgX適用 | 完了（要目視確認） |
| 9 | エフェクト・アニメーション整理（調査） | 調査済み・問題なし |
| 10 | ディレクトリ構造（調査） | 現状維持が妥当と判断 |
| 11 | パフォーマンス（調査） | 調査済み・顕著な問題なし |

---

## 2. 原因分析

### 項目2: 剣がキャラの尻に刺さる

- **根本原因**: `src/gameplay/player/weapon.rs` の `sword_model_rotation()` が `Quat::IDENTITY` を返していた。剣GLBのブレード軸と `Hand_R` ボーンのローカル軸が一致しておらず、剣の長手方向が骨の向きとずれて身体後方へ突き出ていた。
- **根拠**: `tmp_anim/` の解析スクリプトで `panime.glb`＋アニメーションGLBから `Hand_R` のグローバル行列を全フレーム評価し、ブレード方向ベクトルとの角度を計測。校正済みクォータニオンを `sword_model_rotation()` に設定し、回帰テスト `sword_rotation_is_calibrated_for_the_hand_bone_axes` を追加。
- Transformの親子構造自体は正常（`HeldSword` → `ChildOf(Hand_R)`）で、二重更新システムも存在しなかった。

### 項目3: クエストUIはみ出し

- `src/menu/hud/quest.rs` でテキストノードに `TextLayout`/`LineBreak`/`max_width` が未設定だったため、長い日本語ラベルがパネル外へはみ出す可能性があった。
- 折り返し・最大幅・「現在の目標/次の目標」の視覚的区別（`QuestCurrentText`/`QuestNextText`/`QuestStepLabel`）を整備。

### 項目4: 目的地マーカー

- 既存の `elevator/guide.rs`（A*経路＋誘導モート）と `menu/hud/objective.rs`（画面端矢印＋距離）を再利用し、クエストステップ連動の目的地ターゲット `quest_objective_target()` を追加。エレベーター未到着時は乗り場、到着済みは闘技場（ドラゴン出現地点直下）を指す。到着判定は水平距離＋高さ（`QUEST_DRAGON_ARRIVE_HEIGHT`）の両方で行い、別フロア通過を誤判定しない。マーカー生成は `objective.rs` に一元化し、二重スポーンなし。

### 項目5: スキルクールダウン円形表示

- `menu/hud/skill.rs` に `SkillCooldownSweep` を追加。32×32pxセルを横に32枚並べたスプライトシート（`cooldown_sweep_image()`）を手続き生成し、`ImageNode::rect` で残量セルを切替。残量 = `cooldown/max_cooldown`（残り時間ベース＝使用直後が全面暗転、回復で空へ）。スキル別色: Guard=青、MagicA=紫、MagicB=橙。基本攻撃は対象外。既存の `skill_cooltimes_sec` をそのまま参照し、UI専用の重複管理は作っていない。

### 項目6: Home→タイトル

- 従来 `PauseHomeButton` は Resume と同一動作だった。`pause/select_home.png`（Orbitron白文字「HOME」、既存ボタンと同高47px）を新規生成し、4ボタン構成（Resume/Settings/Home/Quit）に変更。
- Home は `NextState<AppState>::set(StartMenu)` のみ。ゲームプレイEntity削除・クエスト/エレベーター/物理時間リセット・カーソル復元は既存の `OnExit(InGame)`（`cleanup_gameplay`/`reset_elevator`/`cursor_show`）が担うため、アプリ終了もEntity重複も起きない。BGMはStartup開始のループでタイトルでも継続（既存仕様）。

### 項目7: 設定画面

- 構造は既に Video/Audio/Keybind/Developer/Credit の5タブ＋RON永続化（`settings.ron`、バージョン管理・ホットリロード・保存/リセットボタン）で健全。
- 表示言語が英語混在だったため日本語へ統一: タブ名（映像/音声/キー設定/開発/クレジット）、全行ラベル、On/Off→オン/オフ、品質→低/中/高、"Press key..."→"キー入力待ち…"等。保存フォーマット・適用ロジックは無変更。

### 項目8: カラー差異（Blender vs Bevy）

- **特定した主因**: カメラのトーンマッピング。Bevy既定は `TonyMcMapface`、Blender 4.x既定View Transformは **AgX**。両者は表示変換が異なり、特に明部の彩度・コントラストがずれる。
- `tonemapping_luts` feature は `bevy/3d` 経由で有効済み（cargo treeで確認）なので `Tonemapping::AgX` が利用可能。
- 対応: `constants::BLENDER_AGX_TONEMAPPING`（const bool、既定true）を新設し、TPSカメラとタイトル3Dカメラへ `Tonemapping::AgX` を適用。`false` で従来の TonyMcMapface に戻る。Blender側が Filmic の場合は `Tonemapping::BlenderFilmic` への切替が代替案。
- **未着手の副次要因**（今回は変更せず、目視確認後に判断）:
  - `GlobalAmbientLight` 色 `(0.6,0.7,1.0)` の青みと brightness（High=4000）は色かぶりの原因になり得る
  - `DirectionalLight illuminance=10000`、Bloom NATURAL、`ColorGrading post_saturation=color_strength`、Vignette/色収差などのポスト処理ON/OFF
  - 空のHDRパノラマ（`DayInTheClouds4k.hdr`）はUnlitだがトーンマップを通る
  - カメラ `Exposure` は既定値のまま

### 項目9-11: 整理・構造・性能（調査結果）

- アニメーション系: `dragon_animation`（AnimationGraph切替）/`update_placeholder_animator`（テレグラフ脈動）/`procedural_animation`（プロシージャルボーン）は責務が別で重複なし。`DRAGON_PROCEDURAL_ANIMATION` トグル済み。
- エンティティ残留: 誘導モートはリパス時に世代管理（`spawn_serial`）で一括despawn/respawn。問題となるリークは確認されず。
- 構造: `player/` `dragon/` `elevator/` `map/` `fx/` `sound/` `menu/{hud,settings}` と要求された分類に概ね合致。`menu/result.rs` は GameClear/GameOver共用の妥当なヘルパー。大規模移動は不要と判断。
- 性能: 主要システムは `run_if(in_state(InGame))`＋`pause_menu.open` 早期returnで適切。`decrease_cooltimes` のみ無条件だがPlayer不在時は空クエリで実害なし（テスト互換のため現状維持）。既存のPerfOverlayで計測可能。

---

## 3. ファイル変更一覧（本項目分）

- `src/gameplay/player/weapon.rs` — 剣回転の校正クォータニオン＋テスト
- `src/menu/hud/quest.rs` — 折り返し/最大幅/次目標表示
- `src/gameplay/quest.rs` — 目的地ステップ定数・到着判定（高さ込み）
- `src/menu/hud/objective.rs` — `quest_objective_target` 連携・距離ラベル
- `src/menu/hud/skill.rs` — `SkillCooldownSweep`・スプライトシート生成・更新
- `src/gameplay/pause.rs` — Home ボタン分離・`NextState<StartMenu>`・テスト追加
- `assets/pause/select_home.png` — 新規（HOMEボタン画像）
- `src/menu/settings/{components.rs,handlers/labels.rs,panel/{mod,tabs,widgets,readme}.rs,persistence.rs}` — 日本語統一
- `src/gameplay/constants.rs` — `BLENDER_AGX_TONEMAPPING` 追加
- `src/gameplay/camera.rs`, `src/menu/start.rs` — AgXトーンマッピング適用
- `src/gameplay/elevator/mod.rs` — `ElevatorGuideParticle`/`Ghost` の再エクスポート（キャプチャ用、前段作業）

※ ドラゴンプロシージャルアニメーション再構成・パーティクル追加・誘導モート改善は前段スレッドの成果物（`dragon/*`, `fx/particles.rs`, `elevator/{guide,state}.rs`, `auto_capture.rs` 等）。

## 4. アーキテクチャ（変更後）

```
src/
  main.rs                  # AppState(Boot/StartMenu/Loading/InGame/GameClear/GameOver)
  gameplay/
    constants.rs           # 定数・機能トグル（BLENDER_AGX_TONEMAPPING 等）
    mod.rs                 # GameplayPlugin・システム登録の中枢
    pause.rs               # ポーズメニュー（Resume/Settings/Home/Quit）
    quest.rs               # クエスト進行・目的地ステップ
    camera.rs              # TPSカメラ（AgXトーンマップ）
    player/  dragon/  elevator/  map/  fx/  sound/  ik.rs  scene.rs ...
  menu/
    start.rs settings/ hud/ game_over.rs game_clear.rs result.rs loading.rs
```

ポーズ→タイトル遷移は `NextState<AppState>` 駆動で、`OnExit(InGame)` のクリーンアップ群が副作用を一元処理する既存設計を維持。

## 5. テスト結果

| コマンド | 結果 |
|---|---|
| `cargo check` / `--all-targets` | 成功（警告4件・全て既存: MENU_SELECT_BAR_TEXTURE, DragonAct variants, MenuUnderline, spawn_menu_underline） |
| `cargo test` | **168件全パス**（新規: `pause_home_button_returns_to_title_without_exiting`, `sword_rotation_is_calibrated_for_the_hand_bone_axes`） |
| `cargo check --no-default-features` | 成功（同上の警告のみ） |
| `cargo fmt --check` | **失敗（既存）** — リポジトリ全体で333ファイルがrustfmt非準拠（build.rs等、今回未着手ファイルも含む）。今回追加したコードはrustfmt準拠に手修正済み。全面formatは無関係な巨大diffになるため未実施 |
| `cargo build --profile dev-release` | 成功（2m32s、警告は上記4件のみ） |

## 6. パフォーマンス

- 実測値なし（推測での記載はしない）。
- コード上の確認: 新規システムは全て `in_state(InGame)` ゲートまたは空クエリで早期return。スキルスイープは32枚セルの単一Imageを共有し、フレームごとのテクスチャ生成なし。目的地マーカーは既存indicatorの再利用で追加スポーンなし。
- `PerfOverlay`/`ShowPerfOverlay` で実行時計測が可能。

## 7. 残課題

- **項目8の目視確認**: AgX適用後の実際の色味を確認し、必要なら `Tonemapping::BlenderFilmic`・`Exposure`・`GlobalAmbientLight` 色/brightness・Bloom強度を個別に調整。設定画面の「色の強さ」（post_saturation）でも微調整可能。
- `cargo fmt` 全面適用は別タスクとして検討（現状333ファイル差分）。
- `MENU_SELECT_BAR_TEXTURE`/`MenuUnderline`/`spawn_menu_underline`/`DragonAct`未使用variantのデッドコード整理（`docs/maintenance/unused-code.md` の判断基準に従う）。
- HOMEボタン画像はOrbitron生成の簡易版。既存ボタンと書体が異なる可能性があるため、正式素材があれば差替え推奨。
- 実機での動作確認項目: ポーズHome→タイトル復帰、スキル円形クールダウンの見え方、クエストマーカー表示、AgX後の発色。
