# 機能ロードマップ

凡例: [ ] 未調査 / [ ] 調査済み / [ ] 修正予定 / [ ] 作業中 / [x] 修正済み / [!] 要判断・外部素材待ち

## タイムアタック

- [x] ステージ開始時の計測開始（`OnEnter(InGame)` で `RunTimer` リセット、`src/gameplay/time_attack.rs`）
- [x] クリア時の計測終了（InGame離脱でtick停止→elapsed_secs確定）
- [x] クリアタイムのリザルト表示（GameClear画面に TIME/BEST/NEW! 表示）
- [x] リトライ時のタイマーリセット（GameOver→Loading→InGame でOnEnter再発火）
- [x] タイトル復帰時の状態リセット（同上）
- [x] ベストタイムの永続化（`best_time.txt`、Git管理外。.gitignore済み）
- [x] 通常モードとの整合（全モード計測。別モード化は要判断のまま）

## 戦闘演出

- [x] ダメージ数値表示（UIテキスト化・投影追従・フェード）
- [x] 画面シェイク（既存 `ScreenShake` 再利用）
- [x] 被弾スケールパルス（既存 `HitFlash`）
- [x] ヒットパーティクル（既存 `fx::particles`、HitPlayer/HitIce）
- [x] 攻撃ヒットSE（`play_combat_sword_hit` 等）
- [x] ヒットストップ（`fx/hit_stop.rs`。`Time<Virtual>` relative_speed=0＋実時間カウントダウン。パリィ/被弾/ヒットで時間差あり）
- [x] パリィ成功専用演出（ヒットストップ長め＋Skillパーティクル。`fx_parry_effect_enabled` で制御）
- [ ] 被弾リアクションアニメーション（プレイヤー・ドラゴンとも専用モーションなし・素材待ち）
- [ ] 死亡モーション（HP0で即GameOver/GameClear遷移・素材待ち）
- [x] 演出の個別ON/OFF設定（Video設定タブに Hit Stop/Screen Shake/Hit Flash/Hit Particles/Parry Effect の5トグル。`GameSettings` v13永続化）

## コンボ表示・リザルト

- [x] コンボ数のHUD表示（`hud/skill.rs` の `update_combo_display`。上部中央、最大コンボで金色）
- [x] コンボ倍率の表示（コンボ表示に段階ダメージ 15/18/22 を併記。`combo_attack_damage` で攻撃側と共有）
- [x] GameClear画面のボタン（Retry→Loading経由で再構築、Title→StartMenu。GameOverと同構成）
- [x] リザルト要素（クリアタイム・ベストタイム・NEW!・ドラゴン戦の被ダメージ/最大コンボ/回避/パリィ。GameClearのみスコアとS/A/B/C評価を表示）
- [x] GameOver/GameClearのUI統一（GameOverにもタイム表示追加。ボタン構成を揃えた）

## アニメーション

- [!] ドラゴン7クリップ（外部素材待ち）
- [!] プレイヤー被弾・死亡モーション（素材待ち）
- [ ] walk/sprint速度乖離の抜本対策（ロコモーション素材追加 or `SYNC_ANIMATION_SPEED_TO_MOVEMENT=false` での検証）
- [ ] ジャンプ/着地/ダッシュ遷移の自然さ検証
- [ ] ボス登場演出（エレベーター到着→ドラゴン出現の流れ）

## オーディオ

- [ ] BGM本実装（現在 `bgm.wav` 仮素材）
- [ ] ポジショナルオーディオ減衰の検証（bevy_kira_audio spatial。`playback.rs` にspatial設定なし→未使用の可能性）
- [ ] ドラゴン咆哮・登場SE（素材不足）
- [x] ポーズ時のBGMミュート（`sound/mod.rs` の `sync_bgm_pause`。設定「Pause BGM」トグル、デフォルトON。環境音は継続する仕様）
- [x] 環境音ループ（`play_grass_card_ambience`：grass_card近接で草原環境音をランダム間隔再生済み。洞窟/コロッセオ残響は未実装）

## UI/UX

- [ ] GameClearボタン・リザルト画面
- [ ] チュートリアルのスキップ/再表示/2周目抑制
- [ ] ポーズメニュー項目確認（ゲーム終了・操作説明再表示の有無）
- [ ] キーコンフィグ対象の拡大（ガード・攻撃が固定キーなら）
- [ ] ウィンドウモード選択肢（ボーダーレス/サイズ指定）
- [ ] PresentMode/VSync/FPS上限設定（`apply_graphics_quality` の中身要確認）
- [ ] セーブ/ロード（到達地点・ベストタイム）

## 技術・その他

- [ ] レイキャスト負荷の実測と削減（step_up/footsteps/ground_stick/map）
- [ ] `mainMap.glb` のGit管理方針（LFS or 別管理）
- [ ] `tmp_anim/` の整理（変換済みアニメーションの退避後削除）
- [ ] `Cargo.lock` のGit管理判断（現状ignore?要確認）
- [ ] ゲームパッド対応（未実装）
- [ ] ログのファイル出力
- [ ] 敵バリエーション追加（現在ドラゴン1種）
- [ ] 難易度選択
