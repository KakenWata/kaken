# AGENTS.md — COLD COLOSSEUM (kaken)

Rust / Bevy 0.19 の3Dサードパーソン・シューティングアクションゲーム。
Windows向け（`winres`/`windows`/`winit` 依存あり）。

## 環境・バージョン

- Rust edition 2024、`cargo` 標準ツールチェーン
- Bevy 0.19（`exr`, `bevy_scene`, `jpeg` feature）
- 物理: `avian3d 0.7`（旧avian/xpbd系）
- 音声: `bevy_kira_audio 0.26`（wav）
- パーティクル: `bevy_hanabi 0.19`
- crate名/バージョン: `kaken 1.3.6`

## ディレクトリ構成

```
src/
  main.rs               # エントリポイント、AppState、プラグイン登録
  gameplay/             # ゲームロジック（ECS主体）
    mod.rs              # GameplayPlugin、システム登録の中枢
    constants.rs        # 全ゲーム定数・アセットパス・機能トグル
    components.rs       # 共有Component（ポーズメニュー等）
    combat.rs           # 戦闘定数・CombatState/GuardLevel
    character.rs, character/damage.rs  # HP/チーム/ダメージ/ダメージ数値UI
    player/             # 移動・視点・攻撃・スキル・アニメーション・IK連携
    dragon/             # ボスAI・攻撃・アニメーション
    elevator/           # エレベーター（state/control/guide/spawn/tests）
    map/                # マップGLBロード・コライダー生成・地形回復（colliders/proximity/recovery/debug/tests）
    scene.rs            # ステージ構築・ドラゴン出現管理・プレイヤーコライダー初期化
    breakable.rs        # 破壊可能物（木箱）と破片
    ik.rs               # 足IK・アーマチュア補正
    ground_probe.rs     # 共有グラウンドプローブ（1フレーム1レイ）
    pause.rs            # ポーズメニュー
    camera.rs           # TPSカメラ・ScreenShake
    sound/              # BGM/SE・音量設定
    fx/                 # パーティクル・トレイル
    ray_debug.rs        # レイ可視化デバッグ
  menu/                 # UI層
    start.rs            # タイトル（時計メニュー）
    loading.rs          # ローディング画面
    hud/                # HPバー・スキル・FPS/位置/性能/日時オーバーレイ・クエスト・チュートリアル
                        # （debug_column.rs で右上デバッグ表示を縦積み共有）
    settings/           # 設定パネル・ハンドラ・永続化（RON）
    game_over.rs, game_clear.rs
    result.rs           # リザルト共通（戦績表示・動画後フェードイン）
    video.rs            # ローディング/リザルト動画（ffmpegパイプ再生）
assets/                 # GLB・wav・フォント・テクスチャ（mainMap.glbはGit管理外。
                        #  embed-assets でexeに全量埋め込まれるため未使用物は置かない）
assets_quarantine/      # 未使用アセットの隔離場所（assets/の外。git管理は継続）
tmp_anim/               # Mixamo FBX→GLB変換作業場（convert_all.py 等）
  fbx_src/              #   FBXソース（convert_all.py の入力）
docs/                   # 開発計画・テスト仕様・WBS・保守ドキュメント（README.md が目次）
```

## ビルド・テスト

```powershell
.\dev.ps1                  # dev でビルド（最速）→ dev-vX.Y.Z リリース（gh で成果物を添付）
.\dev.ps1 -Bump minor      # リリース時のバージョン上げ方を指定
.\dev.ps1 -NoEmbedAssets   # assets/ の exe 埋め込みOFF（ビルド高速化）。リリースは exe+assets の zip
.\dev.ps1 -BuildOnly       # ビルドのみ（リリースしない）
.\dev.ps1 -DragonTest      # ドラゴン戦テストモードで起動（dev-release・リリースなし）
.\dev.ps1 -Dev             # dev プロファイルで起動（リリースなし）
.\dev.ps1 -Release         # 本番リリース（release.ps1: maxperfビルド→vX.Y.Zタグ）
.\dev.ps1 -SkipPush        # dev リリースの push をスキップ（ローカルタグのみ）
cargo check --all-targets   # コンパイル確認（高速）
cargo test                  # ユニット+統合テスト（179件）
cargo build --release       # リリース確認用（thin LTO + incremental、差分約7分）
cargo run                   # 実行（dev, opt-level=1）
.\release.ps1               # 本番リリース: バージョンbump→maxperfビルド→vX.Y.Zタグ→push
.\dev-release.ps1           # devリリース: バージョンbump→dev-vX.Y.Zタグ→push（ビルドはdev.ps1側）
```

- `[profile.dev] opt-level = 1`、依存は `opt-level = 3`（起動を速くする設定）
- `[profile.dev-release]` は実行確認用の中間プロファイル（release継承 + LTO無し + cgu=256 + opt-level=2）。`-DragonTest` 等で使用。差分1〜2分
- `[profile.release]` は開発用に `lto="thin"` / `codegen-units=16` / `incremental=true`（差分約7分）。リリース物は `[profile.maxperf]`（fat LTO + cgu=1、release.ps1 が使用）
- `inspector` feature（デフォルト無効）で bevy-inspector-egui が有効。使うときは `--features inspector`。リリースは `release.ps1` が `--no-default-features` でビルド
- `embed-assets` feature（デフォルト有効）で assets/ を exe に埋め込む。`--no-default-features` または `dev.ps1 -NoEmbedAssets` で無効化（ビルド高速化・exe縮小。実行時に assets/ が必要になり、dev リリースは exe+assets の zip になる）

## コーディング規約

- Bevy 0.19 の ECS パターン（System + Query + Commands）。systemは原則 `Update`/`FixedUpdate`/`PostUpdate`/`OnEnter`/`OnExit` に登録。
- コメント・ログは日本語が主体。`info!`/`debug!`/`warn!` を状態遷移・異常系に使用。
- ゲーム定数は `gameplay/constants.rs` に集約。**機能トグルは const bool で切替可能にする文化**（例: `FIXED_UPDATE_HZ`, `SHARED_GROUND_PROBE`, `SYNC_ANIMATION_SPEED_TO_MOVEMENT`, `SHOW_CONTROLS_TUTORIAL`, `DOUBLE_SIDED_MAP_MATERIALS`）。新機能・演出も同様にON/OFF可能にすること。
- アセットパスも `constants.rs` に集約。
- テストは各モジュール末尾の `#[cfg(test)] mod tests`。Appを組み立ててECSごと検証する統合テストを含む。

## ECS設計上の注意

- `PhysicsPlugins` (avian3d) 使用。`FixedUpdate` は `FIXED_UPDATE_HZ=50`。物理関連システムは `PhysicsSystems::StepSimulation` / `Writeback` との `.before()/.after()` 順序指定が必須。
- `Position`(avian3d) と `Transform` の同期は `player_sync_position` が担当。`Writeback` より前に置くこと。
- ポーズ中は `PauseMenuState.open` を各systemが見て早期returnする方式（Time<Virtual>停止ではない）。**新しいゲームロジックsystemを追加したらポーズ対応を忘れないこと**。
- GLBアセットは非同期ロード。`setup_game` 時点でマップコライダーが存在しないことがある → 高さ依存の処理は後続システムで行う（`snap_barrels_to_ground` が例）。
- `DamageNumber`/`DamageNumberLayer` はUI Textノード。3D→2D投影は `Camera::world_to_viewport` を使用。
- 子要素のspawnは `ChildOf(parent)` コンポーネントまたは `.with_children()`。

## アセット管理ルール

- プレイヤーアニメーション: `assets/3d/player/animations/converted/*.glb`（Mixamo FBX→`tmp_anim/convert_all.py`で変換）。`PLAYER_ANIMATION_GLBS` に列挙。
- ドラゴンアニメーション規約: `assets/3d/dragon/animations/<name>.glb`（idle/telegraph/breath/charge/tail_sweep/recover/stagger の7本。現在0本）。
- `mainMap.glb` はGit管理外。変更時は他環境への配布方法を確認。
- 音声: `assets/sound/*.wav`（`sound_list.csv` が一覧のはず→実ファイル38本）。
- フォント: Orbitron（欧文）+ NotoSansJP（和文）。

## 変更時の注意

- **既存UX・ゲームバランスを壊さない**。新演出は個別ON/OFF可能に。
- **既存機能を勝手に削除しない**。デッドコード削除時は呼び出し経路をgrepで確認。
- `cargo test` 全件成功を維持（現在179件）。`docs/test.md` にテスト仕様あり。
- 警告を増やさない。dead_code警告が出たら `docs/maintenance/unused-code.md` の判断基準に従う。
- `git` 管理: 作業前に `git status` でユーザーの既存変更を確認・保護。

## 既知の問題（詳細は docs/maintenance/known-issues.md）

- ドラゴンアニメーション0本（外部素材待ち）
- プレイヤー素体モデル（衣装なし）
- walk/sprintクリップと実速度の乖離
- BGM仮素材・ドラゴン咆哮SEなし
- レイキャスト負荷は未計測
- `DragonAct`/`DragonBehaviorState` の一部バリアントは警告を承知で残置（アニメーション実装時に使用予定）

## ドキュメント管理

- `docs/dev-plan.md` — 開発計画・フェーズ・バックログ
- `docs/test.md` — テスト仕様・デバッグ環境変数・性能実測
- `docs/wbs.md` — 作業分解構成（WBS）
- `docs/maintenance/project-audit.md` — 監査結果・完成度
- `docs/maintenance/unused-code.md` — 未使用コード調査
- `docs/maintenance/performance.md` — ビルド/実行性能
- `docs/maintenance/known-issues.md` — バグ・未解決問題
- `docs/maintenance/feature-roadmap.md` — 今後の機能計画
- `docs/maintenance/resume-progress.md` — 作業再開メモ

状態マーカー: `[ ]` 未調査 / `[ ]` 調査済み / `[ ]` 修正予定 / `[ ]` 作業中 / `[x]` 修正済み / `[!]` 要判断・外部素材待ち
