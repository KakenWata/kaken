# 作業再開用 進捗管理ファイル

最終更新: 2026-12-11
対象: COLD COLOSSEUM（kaken）— 中断した大規模改善タスクの引き継ぎ記録

> このファイルはトークン切れ等で作業が中断した際の再開地点。
> 次回はまず本ファイルと `git status` / `git diff` を確認すること。

## 1. 前回の作業状況

プロジェクト全体のコード改善・機能追加・バグ修正・ドキュメント整理タスク。
前回はトークン上限で中断。今回は実ファイルを調査して未完了分のみ継続した。

## 2. 現在のGit状態（2026-12-11時点）

- ブランチ: `main`（origin/main と同期、未コミット変更あり）
- 変更ファイル: 25ファイル modified + 新規 `AGENTS.md`, `docs/`, `src/gameplay/time_attack.rs`, `src/gameplay/fx/hit_stop.rs`
- **全変更は未コミット**。ユーザーの既存変更を含む可能性があるため、コミットはユーザー判断に委ねる。
- `.gitignore` に `best_time.txt` を追加済み（ベストタイム保存先。settings.dat と同じランタイムファイル）

## 3. 完了済み項目（検証済み）

### 安定性（A）
- [x] `cargo test` **106 passed / 0 failed**（2026-12-11 実測。旧記録の 103/1 は古い）
- [x] IKテスト失敗 → テスト側を意図的オフセット仕様に修正（`ik.rs`）
- [x] 木箱3個の浮き → `snap_barrels_to_ground`（`breakable.rs`、レイキャストで床スナップ）
- [x] ダメージ数値が表示されない → UI Textノード化＋`world_to_viewport`投影（`character/damage.rs`）

### コード品質（B）
- [x] 未使用コード大規模整理（`start.rs` 時計シャード -494行、cooldown系フィールド/定数削除等）
- [x] `cargo check --all-targets` 警告は意図的残置のドラゴンenum 2件のみ
- [x] `AGENTS.md` 作成済み、`docs/maintenance/` 5ファイル整備済み
- [~] 巨大ファイル分割 → 方針「凝集性優先」で現状維持（`project-audit.md` 参照）
- [x] ビルド時間 → `cargo build --release` 実測 **19m18s**（kaken本体のみ、LTO fat。詳細は performance.md）

### ゲーム機能（C）
- [x] タイムアタック（`time_attack.rs`: RunTimer、format_time、best_time.txt永続化）
- [x] ヒットストップ（`fx/hit_stop.rs`: Time<Virtual>停止、パリィ/被弾/ヒットで時間差）
- [x] 演出個別ON/OFF（GameSettings v13: fx_hitstop/screen_shake/hit_flash/hit_particles/parry_effect、設定UI Videoタブ）
- [x] コンボ表示（`hud/skill.rs` update_combo_display、上部中央、最大で金色。段階ダメージ15/18/22併記）
- [x] コンボ段階ダメージ共有化（`attack.rs` の `combo_attack_damage`。HUDと攻撃判定で同一値）
- [x] GameClear画面（TIME/BEST/NEW!表示、Retry/Titleボタン）
- [x] GameOver画面（タイム表示追加、UI統一）

### 演出・操作性（D）
- [x] ポーズ時BGMミュート（`bgm_pause_enabled`、設定v14、`sync_bgm_pause`。2026-12-11 本セッション追加）
- [x] ポジショナルオーディオ調査完了 → 未使用を確認。ただし bevy_kira_audio の spatial は音量を絶対dB上書きするため sfx_volume が効かなくなる。実装は要判断として `known-issues.md` に記録
- [ ] アニメーション改善 → 外部素材待ち（ドラゴン7クリップ、被弾/死亡モーション）
- [ ] パリィ・ジャスト回避演出 → ヒットストップ+パーティクルは実装済み、専用モーションは素材待ち
- [ ] ロックオン・エイム補助 → 未着手（大きめ。要設計判断）
- [ ] オーディオ本実装 → BGM仮素材のまま
- [ ] チュートリアル拡張 → 入力でのスキップは実装済み。再表示導線は未実装（ポーズメニューに画像ボタン追加が必要で素材依存）

### 最終整理（E）
- [ ] レイキャスト負荷の実測
- [ ] `mainMap.glb` Git管理方針
- [ ] `tmp_anim/` 整理
- [ ] `Cargo.lock` Git管理判断（現在 .gitignore 済み）
- [x] 進捗管理Markdown（本ファイル）
- [x] ルートREADME総合目次化（ドキュメント節・新機能・設定項目を追記。2026-12-11）
- [x] DEV_PLAN §6「開発班バックログ」追記（2026-12-11。DEV_BACKLOG.md は DEV_PLAN に統合して削除。他者進行に依らずできるタスクを詳細化。パーティクル拡張＝hanabi活用前提＋Mへのアセット発注リスト・戦闘・オーディオ・基盤の4分類＋優先度マトリクス）
- [x] hanabi 0.19 の能力再調査 → `EffectMesh`/`EffectAsset::mesh()`（メッシュパーティクル）と `sprite_grid_size`（フリップブック）対応を確認。板ポリ/ローポリ片・連番テクスチャはMの発注物としてDEV_PLAN §6.1に一覧化

## 4. 実装途中の項目

- `cargo build --release` — **完了・成功**（19m18s、最終ソースで2回目を実施済み）

## 5. 未着手項目（優先度順）

1. ~~リリースビルド結果の確認・記録~~ → 完了（19m18s成功、performance.md更新済み）
2. ロックオン/エイム補助の設計判断（大きめ。要プロトタイプ）
4. コンボ倍率表示（小。damage 12/18/22 の段階表示）
5. チュートリアルのスキップ/再表示
6. レイキャスト負荷のプロファイル計測
7. `tmp_anim/` 整理、`mainMap.glb` 管理方針
8. ルートREADME整備（総合目次化）— `Documents/` と `docs/` の階層整理

## 6. 新しく発見した問題

- `best_time.txt` が .gitignore 未登録だった → 追加済み
- `sync_bgm_volume`（GameSettings変更時）と `sync_bgm_pause`（ポーズ変更時）の競合 → `.after()` で順序保証済み
- `mainMap.glb` は `.gitignore` の `/assets/3d/map/*` で管理外（AGENTS.md記載と一致）
- ポジショナルオーディオ: bevy_kira_audio の `run_spatial_audio` が音量を距離ベース絶対dBで毎フレーム上書きするため、spatial化すると sfx_volume 設定が効かなくなる。実装するなら kira 拡張か音量系の再設計が必要（要判断）
- リリースビルドはソース編集中に1回目が完了したため、最終ソースで2回目を実施し成功を確認済み

## 7. テスト結果

```
cargo test → 106 passed / 0 failed / 0 ignored（2026-12-11 に複数回実測、最終確認済み）
cargo check --all-targets → 警告2件（DragonAct/DragonBehaviorState::Stagger、意図的残置）
cargo build --release → 成功 19m18s（最終ソース、2026-12-11）
```

## 8. Releaseビルド結果

- **成功**: `Finished release profile in 19m18s`（2026-12-11、最終ソース）
- **プロファイル変更済み（2026-12-11後半）**: `release` = `lto="thin"` + `codegen-units=16` + `incremental=true`（差分ビルド7m19s、旧約19分→約62%短縮）。さらに `[profile.maxperf]`（fat LTO + cgu=1）を追加し `release.ps1` を `--profile maxperf` / `target\maxperf\kaken.exe` に変更 → **ビルド高速化とリリース最高性能を両立**
- `docs/maintenance/performance.md` 更新済み

## 9. 次に実施する作業

1. ロックオン/エイム補助の設計判断（TPSカメラ `camera.rs`・攻撃 `attack.rs` の照準補正が絡む。要プロトタイプ）
2. 余力があればチュートリアル再表示導線 or レイキャスト計測
3. `tmp_anim/` 整理と `mainMap.glb` 配布方法の確認（フェーズ3タスク）

## 10. 作業再開時点の注意事項

- **全変更未コミット**。`git status` で差分を確認してから作業すること
- 新機能は `GameSettings` トグル＋設定UI行のセットで追加する文化（`SettingsToggleTarget` enum → `label()`/`toggle()` → `generic_toggle_row()` → persistence v14 形式）
- 設定フォーマットを変えたら `FORMAT_VERSION` をインクリメントし、deserialize にバージョンゲート付き読み取りを追加（v13/v14 の既存パターン参照）
- ポーズ対応: 新しいゲームロジックsystemは `pause_menu.open` の早期returnを忘れないこと
- ヒットストップ中は `Time<Virtual>` が停止するため delta_secs≈0 になる点に注意（RunTimerも実質停止する＝仕様として許容）
- ドラゴンenum警告2件はアニメーション実装予定の意図的残置。`#[allow]` を付けない
- `cargo test` 実行前に `cargo check` で警告が増えていないか確認すること

## 11. ビルド高速化の追加施策（2026-12-11 後半）

- `inspector` feature をデフォルト無効化（opt-in: `--features inspector`）
- bevy を `default-features=false`（2d/3d/uiのみ）にし bevy_audio を除外 → 音声は bevy_kira_audio のみ
- `.cargo/config.toml`: `rustc-wrapper = "sccache"`（要 `cargo install sccache`）、リンカは rust-lld 維持（link.exe比でフルビルド約23%高速、計測は TEST.md）
- `cargo test` 117件全パス確認済み
- **注意**: feature/linker変更は依存全体の再コンパイルを引き起こす。`cargo check` はsccacheで速い
