# UI / VFX リデザイン設計仕様書

対象: GEAR OF AGES: COLD COLOSSEUM (Kaken) — Bevy 0.19 / Rust
世界観: 古代機械式時計・歯車 / 白銀の氷の闘技場

## 1. タイトル画面 RANKING ボタン

### 絶対制約
- START / CONFIG / QUIT の形状・枠線・フォント・サイズ・色・間隔・座標・
  ホバー/選択演出・操作仕様は一切変更しない。
- 変更は RANKING のみ。QUIT の下へ独立コンポーネントとして移動。

### レイアウト
- 順序: START(0) → CONFIG(1) → QUIT(2) → RANKING(3)
- 既存ボタン列の row_gap=6px は維持。RANKING はボタン列の外・下に
  `RankingMenuButton` として独立 spawn。上マージン 30px で「別グループ」化。
- 難易度ブロックとの間隔: 既存の親 row_gap(20px) + 難易度側 margin-top を
  10px → 18px に広げ、窮屈さを解消（難易度ブロック自体の見た目は不変）。

### RANKING 独立デザイン
- 横長プレート型: 幅 320px × 高さ 58px（メインボタン 260×64 より横長で低い）。
- 構造: 外枠プレート（細い銀縁 + 半透明ダーク背景）→ 内部 Row。
  - 左: メダル装飾（直径 20px のリング + 中央ドット。BorderRadius 50%）。
  - 中央: "RANKING" テキスト（Orbitron 系 24px、銀白）。
  - 右: 時計文字盤モチーフ（14px の円輪郭 + 短い十字バー=針の暗示）。
- 配色: 銀・白・グレー中心（銀 `#c9ced8` 系）。金色アクセントは廃止。
- 状態:
  - Idle: 枠 0.35α、文字 `#9aa2ae` 系、装飾は同色で控えめ。
  - Hover: 枠 0.6α、文字明度 +、背景わずかに明るく。
  - Selected: 枠 白銀 0.9α、背景に薄い銀テクスチャ感（srgba 0.5,0.55,0.65,0.10）、
    文字ほぼ白、装飾も明色。メインボタンの黒プレートは使わない。
- 時計の針（hand）は index→角度テーブルが位置順なので配列は不変
  （[31.5, 59.0, 88.0, 117.0] がそのまま新しい並びに対応）。
- 入力: `MainMenuButton{index:3}` を併記して既存 `menu_input` の
  ホバー/クリック/キー選択をそのまま利用。専用視覚は
  `update_ranking_menu_button` が担当。

## 2. ランキング画面（タイムアタック専用）

### データ仕様（変更禁止事項の確認）
- 表示項目は **RANK / PLAYER / CLEAR TIME の3項目のみ**。SCORE 列は削除。
- データ構造 `LeaderboardEntry { name, score, clear_time_secs }` と
  Supabase API・`leaderboard.ron` は変更しない（score はタイブレークと
  API 互換のため残すが非表示）。
- ソート: `clear_time_secs` 昇順を主キー、同タイムは既存の
  `score` 降順タイブレークを維持。
- TOP10 のみ。プレイヤー名最大12文字（既存 sanitize を維持）。
- 時間表示: `MM:SS.cc`（分2桁ゼロ埋め、例 `00:58.42`）。
  既存 `format_time` は他画面でも使用中のため、ランキング専用の
  `format_clear_time` を新設して2桁分にする。

### 画面構成
- コンセプト: 「時間を記録する古代の機械式ランキング装置」。
- パネル: 画面中央、幅 760px、角丸は控えめ（4px）。
  - 背景: 濃紺ガラス調 `#0a0f1c α0.95`、縁取りは銀白の細線
    （金色 `PANEL_BORDER` は銀系へ変更）。
  - ヘッダー: "RANKING" 大見出し + サブタイトル "TIME ATTACK — COLISEUM RECORDS"
    + 下に機械的な装飾ライン（細い銀線 + 中央小ダイヤ）。
- セクション: `LOCAL TOP 10` と `GLOBAL TOP 10` の2セクション構成は維持
  （オンライン未設定時は従来通りステータス行）。

### TOP3（表彰台）
- 通常行と別の「記録プレート」として3枚を横並びで配置
  （順位そのものが主役。肖像画なし）。
  - 1位: 最も大きい中央プレート。外周に二重の銀リング装飾
    （外側 BorderRadius 50% の細リング + 内側プレート）。
  - 2位: 左の一段低いプレート。細い銀縁 + 上部に短い「柱」装飾。
  - 3位: 右の一段低いプレート。氷晶を思わせる斜め区切り風の
    内部ライン装飾（UI で可能な範囲: 細い明線の組合せ）。
- 各プレート内容: 大きな順位数字（1ST/2ND/3RD ではなく「01」「02」「03」
  の機械的数字表記も検討 → ローマ数字 I/II/III を採用）+
  プレイヤー名 + クリアタイム（等幅・大きめ）。
- 色だけでなくサイズ・枠・装飾で差別化。金/銀/銅の順位色は控えめに併用。

### 4位〜10位
- コンパクトな一覧行。列: RANK(48px) / PLAYER(可変) / CLEAR TIME(右揃え)。
- 行高 34px、行間 2px、下端に 1px の微細な区切り線。
- タイムは右揃え・等幅フォント・`#dfe6f2` で最も読みやすく。
- 順位は `04`〜`10` のゼロ埋め数字。

### 自分の記録
- 現在のプレイヤー名（`name_entry::load_player_name`）と一致する行に
  「YOU」マーカー（小さな銀タグ）を右端に表示し、行背景を薄く強調。
- TOP10 圏外の自分の順位は API が提供しないため表示しない
  （架空の順位は出さない）。ローカル記録がある場合のみ
  「MY BEST」セクションで自分のベストタイムを別枠表示
  （entries から自分の最速を抽出。圏外でもローカル履歴があれば表示可能）。

### その他
- Back ボタン・Esc 閉じ・`LeaderboardOpenButton`（GameOver/GameClear からの
  起動）は既存機構を維持。行コンポーネントは refresh で再生成されるため
  新レイアウトも `spawn_local_entry_rows`/`spawn_online_entry_rows` 内に閉じる。

## 3. 設定画面（2カラム全面改修）

### レイアウト
- 横並びタブ廃止。パネルは画面の約 78%×82%（Percent 指定、最小 880×560px 相当）。
- 左ナビ（幅 ~200px / パネルの 24%）:
  - 縦並びカテゴリ: VIDEO / AUDIO / KEYBIND / DEV(条件付) / CREDIT。
  - 大きめセリフ体（Orbitron 26-30px）。選択中のみ左端に小さな
    矢印インジケーター（3px 幅・18px 高の明色バー）+ 明色文字。
  - 非選択は灰色で控えめ。ナビ背景は半透明ダーク。
- 右コンテンツ（残り全幅）:
  - 選択カテゴリの `SettingsTabContent` を表示（既存の visibility 切替を流用）。
  - 行は高さ 52px・間隔 10px・半透明ダーク行背景・角丸なし〜微細。
  - 右パネルのみ縦スクロール（既存 `SettingsScrollArea` + wheel scroll 維持）。
- 左上: `ESC BACK` ボタン（`SettingsBackButton` マーカー流用、
  画面左上またはパネル左上に小さく）。
- 右下: RESET / SAVE（既存 `SettingsResetButton`/`SettingsSaveButton` 流用、
  「戻る」は下段から除去）。

### DEV 表示切替
- `pub const ENABLE_DEV_SETTINGS: bool = true;`（`settings.rs` or `components.rs`）。
- false で DeveloperTab ナビ項目と Developer コンテンツを spawn しない。
- 既存 `SettingsTab` enum・`SettingsTabContent`・各ハンドラは不変。

### 設定項目分類
- 通常: フルスクリーン / 視野角 / マウス感度 / 垂直同期 / 画質 /
  ブルーム / SSAO / ビネット / 色収差 / モーションブラー / 被写界深度 /
  ダメージ数値 / 移動中の背中収納 / 音声5項目 / キー8項目 / クレジット。
- DEV へ移動: ヒットストップ / 画面シェイク / ヒットフラッシュ /
  ヒットパーティクル / パリィエフェクト / 着地エフェクト /
  メッシュパーティクル（いずれも `KAKEN_FX_*` 環境変数で検証用に
  上書きされる QA/検証トグルのため DEV に分類）。
  既存 Developer タブ項目はそのまま DEV に残す。
- 保存データ構造・`GameSettings` フィールド・各ハンドラは一切変更しない。

### ウィジェット刷新（見た目のみ）
- `setting_row`/`toggle_row`/`generic_toggle_row`/`volume_slider_row`/
  `stepper_row`/`keybind_row`: 高さ 36→52px、行背景を一段明るい
  半透明ダーク、ラベル 20→18px、値は右揃え。
- ステッパー ± ボタンとキーバインドボタンは枠線を細く・落ち着いた配色。
- タブボタンはナビ項目に置き換え（`tab_button` は廃止または未使用化）。

## 4. パリィオーラ刷新

### 根本原因（現状の問題）
`src/gameplay/player/parry_glow.rs` の `update_player_parry_body_glow` が
パリィ中、プレイヤー配下の**全メッシュのマテリアルを unlit オレンジに
差し替える**（`ParryGlowOriginalMaterial` で退避→終了時復元）。
これが「キャラクター本体がオレンジに染まる」原因。

### 新アーキテクチャ
- **スキンド殻方式**: プレイヤーの各 `SkinnedMesh` エンティティを複製し、
  同じ `Mesh3d` ハンドル・`SkinnedMesh`（joints/inverse_bindposes を clone）・
  同一 Transform で、専用 `ParryAuraMaterial`（カスタム WGSL）を割り当てる。
  Bevy のスキニングは joint のワールド行列から頂点を変形するため、
  殻メッシュは骨格アニメーションに完全追従する。メッシュエンティティ自身の
  Transform はスキン頂点に影響しない（`skin_model` が world_from_local を
  完全に置き換える）ため、複製は安全。
- 頂点シェーダでバインドポーズ空間の法線方向へ膨張量を加え、
  キャラ表面から浮いた「外殻」にする（Z-fighting 回避）。
- フラグメント: Fresnel リム + FBM ノイズの流動パターン + HDR オレンジ/金。
  `alpha_mode: Add`（加算合成）で Bloom に自然に乗る。depth_write 無効・
  両面カリングなし（`specialize_transparent_fx` 共通化）。
- 状態: `params.x`=強度(0..1+), `params.y`=時間, `params.z`=ノイズスケール,
  色は uniform。システムが毎フレーム強度を更新。

### 状態遷移
- `ParryActive`: parry_cooldown/window/recovery/counter_timer > 0
  （既存と同じ判定。`fx_parry_effect_enabled` も尊重）。
- `ParrySuccess`: `last_defense_result == ParrySuccess` を検出して
  強度スパイク + 既存 `ParryImpactEvent` リングに加え、
  プレイヤー中心にオレンジの `ShockwaveMaterial` ドームを1枚生成
  （色 uniform をオレンジ系にした複製）。Hanabi の既存
  parry_sparks/parry_ring はそのまま活用（二重発火させない）。
- `ParryFailed`(空振り/被弾): 強度を即減衰させフェード。
  成功バーストは出さない。
- `ParryEnding`: parry 終了後 ~0.4s で強度を指数減衰。
- ポーズ中は更新停止（既存パターン踏襲）。

### 削除/置換
- `parry_glow.rs` のマテリアル差し替えロジックは**廃止**し、
  殻スポーン管理システムに置き換える（ファイルは `player/parry_aura.rs`
  として再構成するか、同ファイル内で実装差し替え）。
- `ParryGlowOriginalMaterial` コンポーネントは不要になるため削除
  （呼び出し経路を grep 確認済み: このファイル内のみ）。

### パフォーマンス
- 殻はプレイヤーのスキンドメッシュ数分のみ（数枚）。
- パーティクルは既存 Hanabi 資産を再利用、新規パーティクルは増やさない。
- Bloom は既存設定のまま（強度は控えめ: HDR 1.5〜2.5 程度）。

## 5. 検証
- `cargo check --all-targets` / `cargo test` 全パス維持。
- `KAKEN_CAPTURE` 系でスクリーンショット取得、VLM 評価と併用。
- パリィは `KAKEN_PARRY_CAPTURE` + `KAKEN_FORCE_JUST_DODGE` で再現。
