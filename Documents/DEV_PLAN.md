# COLD COLOSSEUM 開発計画（現状コード精査版）

作成日: 2026-12-10 / 対象リポジトリ: `C:\Rust\kaken`（Bevy 0.19.1 / Rust 2024 edition / avian3d 0.7 / kira音声 / Hanabi パーティクル）

---

## 1. 現状棚卸し（コード・アセット実測）

### 実装済み（動作確認レベル）
- **ゲームループ**: Boot(アセット先読み・ウィンドウ非表示) → StartMenu(3D時計メニュー) → Loading → InGame → GameClear/GameOver（`src/main.rs`, `src/menu/`）
- **プレイヤー**: 移動/ダッシュ/ジャンプ/回避ロール/3段チャージガード(パリィ・ジャスト回避)/通常攻撃/追尾剣(Q)/範囲氷攻撃(E)/IK・足滑り対策/足音/足音面判定（`src/gameplay/player/`）
- **敵**: ドラゴンAI（待機/テレグラフ/ブレス・チャージ・尻尾払い/被弾/フェーズHP50%・25%）（`src/gameplay/dragon/` + `dragon.rs`）
- **ステージ**: `mainMap.glb` + 実行時トライメッシュ/ハイトフィールドコライダー生成（`map.rs`）、エレベーター移動・ガイド演出（`elevator/`）
- **破壊物**: 木箱3個（スポーン地点）、剣接触判定・ホーミング剣優先・氷AoE、物理デブリ→6秒消滅（`breakable.rs`）
- **UI**: タイトル/ポーズ/設定(映像・音声・キーコンフィグ・開発)/HP/スキル/ドラゴンHPバー/チュートリアル/FPSグラフ（`src/menu/`）
- **設定永続化**: `settings.ron` 外部編集ホットリロード＋保存/リセット（`menu/settings/persistence.rs`）
- **サウンド**: BGMループ＋SE一式38ファイル、`sound_list.csv` で管理（`gameplay/sound/`）
- **README**: exe埋め込み（`include_str!`）＋アプリ内ビューワ（Creditタブ）

### 未実装・仮実装
- **ドラゴンアニメーション**: `assets/3d/dragon/animations/<name>.glb` が1本も無い。`dragon/animation.rs` は **7クリップ規約**（`idle/telegraph/breath/charge/tail_sweep/recover/stagger`）で未配置分はスキップ→現状アニメ無し or プレースホルダ
- **プレイヤー衣装**: `SiroinoSotai.glb` は素体のみ（頭部・服なし）
- **移動アニメの速度乖離**: 実測 walk=0.69m/s / sprint=4.0m/s に対しゲームは8〜12m/s。再生速度同期（実装済み・`animation.rs`）で誤魔化しているが根本的にはクリップ不足
- **ドラゴン.glbにアニメーションが1本も無いとAnimationGraphが機能しない**旨のコメントあり（`animation.rs:14`）→ 最低1本の同梱が必須

### 環境上の注意（今回の作業で判明）
- **Cドライブ残量が0バイトまで枯渇した実績あり**。`cargo clean` で15.7GB解放。`target/` はフルビルドで十数GB規模。**こまめな容量確保が必須**
- **`assets/3d/map/*` が .gitignore 対象** → `mainMap.glb` はGit管理外。チーム間共有はLive Share/Devinのファイル同期か手動受け渡しが必要
- `Cargo.lock` もignore → clone直後は依存解決が走る（要ネット）
- `settings.ron` / `settings.dat` はマシン固有でignore（正しい）
- `tmp_anim/`（Blender変換スクリプト・ルートモーション計測GLB）は未追跡の作業場

---

## 2. 開発環境・ワークフロー

### 使えるもの
| ツール | 用途 | 注意点 |
|---|---|---|
| Devin | コード読解・修正・`cargo check/build/test` 実行 | このチャットで直接指示可能。長時間ビルドはバックグラウンド実行になる |
| VS Code Live Share | リアルタイム共同編集・画面共有 | ペアプロ・レビュー用。ビルドは各自ローカルで |
| Blender 5.0 (`blender.exe`) | FBX→GLB変換・ルートモーション計測 | `tmp_anim/` に変換スクリプト実績あり |
| `cargo` | ビルド/テスト | 下記コマンド体系 |

### ビルド・実行コマンド（確立済み）
```powershell
cargo run                    # 開発実行（debug・inspector有効）
cargo run --release          # リリース実行（inspector有効・LTO）
cargo run --release --no-default-features   # 最高性能構成（egui/Inspector除去）
cargo test                   # ユニット＋ヘッドレス統合テスト
cargo build --release --no-default-features  # 配布用exe生成（release.ps1と同じ）
.\release.ps1                # バージョンbump→ビルド→タグ→gh release
```

### feature構成（今回導入）
- `default = ["inspector"]` … `bevy-inspector-egui` + WorldInspectorPlugin
- `--no-default-features` … egui/Inspectorを完全除去。**Dev タブのInspectorトグルはこの構成では無効**

### 既知のテスト失敗（今回の変更と無関係・要追跡）
- `menu::start` 時計系テスト 3件
- `ik` 変換テスト 1件
- → 発表前に直すか「既知の失敗」として記録を残すか判断が必要

### デバッグ手段（整備済み）
- `KAKEN_DEBUG_MOVE=1` / `KAKEN_DEBUG_STEP_UP=1` 環境変数
- Dev タブ：FPS/Cooldown/座標/Terrain Colors/Raycast Debug/Collider Debug/IK Debug/各種ログトグル
- `KAKEN_COMBAT_SELFTEST=1|player` でボス撃破/敗北ルートのセルフテスト（ウィンドウ起動）
- `KAKEN_ANIMATION_TEST` / `KAKEN_WALK_BOB_TEST` で歩行ボブ計測

### パフォーマンス施策（実施済み）
- release: `lto="fat"` `codegen-units=1` `panic="abort"`（**初回ビルド約27分**、以降も重い）
- egui/Inspector feature gate
- IK足レイを `show_ik_debug` 時のみに限定、`identify_foot_bones` 1回化
- ポーズブラー画像キャッシュ、PauseDbg削除、足音ログ削除
- **未対応**: 移動中レイキャスト本数（step_up/footsteps/ground_stick）— #1の残課題

---

## 3. リスクと対策

| リスク | 影響 | 対策 |
|---|---|---|
| **Cドライブ枯渇** | ビルド失敗・exe上書き不可 | 定期的に `cargo clean` または target削減。配布は `--no-default-features` のみで二重featureビルドを避ける |
| **mainMap.glb がGit管理外** | 他メンバーがマップを取得できない | Live Shareでの直接共有 or リリースに同梱。最悪「マップは自分のPCのみ」前提で分担 |
| **ドラゴンアニメ7本の制作負荷** | Wに集中・12/14遅延 | フェーズ1は3本のみ＋既存モーション流用で仮組み。残りは12/18以降 |
| **LTOビルド27分** | 直前修正が間に合わない | **12/14以降はfeature構成を固定し、コード変更を最小化**。当日hotfixは `--no-default-features` でない通常ビルドで妥協可 |
| **衣装未完成** | 素体のまま発表 | 12/14時点で間に合わなければ素体発表。衣装はフェーズ2以降 |
| **テスト失敗4件** | 品質不安 | 発表物はゲーム動作が本質なので、失敗テストは「既知」として記録 |
| **BGM未完成（K・土日）** | 無音BGMで発表 | 現行 `bgm.wav` で代用可。間に合えば差し替えのみ |

---

## 4. フェーズ別計画

### フェーズ1：〜12/14（作品完成ライン）

**目標**: 「タイトル→エレベーター→ボス戦→クリア/ゲームオーバー」が発表でデモできる安定版。

| # | タスク | 担当 | 内容・参照先 | 完了条件 |
|---|---|---|---|---|
| 1-1 | ドラゴン最低限アニメ（3本） | W | `assets/3d/dragon/animations/` に `idle/telegraph/stagger.glb`。残り4本（breath/charge/tail_sweep/recover）は既存モーション流用 or プレースホルダで仮組み | GLB納品＋dragon.glbに最低1本同梱 |
| 1-2 | ドラゴンアニメ組み込み | 自分/A/Y | `dragon/animation.rs` の `build_dragon_animations`、`scene.rs:413` 周辺のロード処理。7クリップ規約に合わせる | ドラゴンが状態に応じてアニメ再生 |
| 1-3 | 衣装（最低限） | W | `SiroinoSotai.glb` へ頭部・簡易服1着。全10クリップで破綻確認 | 衣装版GLB or 素体のまま（間に合わなければ保留） |
| 1-4 | 衣装組み込み | 自分/A/Y | `scene.rs` プレイヤースポーン差し替え、`ik.rs` の足ボーン再確認 | 全アクションで破綻なく動作 |
| 1-5 | 移動アニメ最終調整 | 自分/A/Y | `animation.rs` の基準速度定数、`constants.rs` の同期トグル | デモで見栄え優先のバランス |
| 1-6 | デモ導線の通し確認 | 自分/A/Y | `cargo run` で全ルート確認。`KAKEN_COMBAT_SELFTEST` でボス撃破/敗北も | 発表で落ちない安定版 |
| 1-7 | マップ微調整 | R | `mainMap.glb` の視界・引っかかり・戦闘エリア | デモで違和感なし |
| 1-8 | UI最終確認 | 2DデザインM | `assets/hud/`、`src/menu/` 全画面 | 表示崩れゼロ |
| 1-9 | エフェクト最終調整 | 3DデザインM | `src/gameplay/fx/` | デモ映え |
| 1-10 | BGM/SE最終調整 | K | `assets/sound/`、`sound_list.csv` | 音量バランス済み |
| 1-11 | デモ準備・バックアップ収録 | 自分/A/Y | 発表資料（完成済み）＋exeでリハーサル。OBS等でプレイ動画バックアップ | デモ手順＋バックアップ動画 |

### フェーズ2：12/18〜1/18（発表準備・リハーサル・校内発表会）

| # | タスク | 担当 | 内容 |
|---|---|---|---|
| 2-1 | ドラゴンアニメ本実装 | W | breath/charge/tail_sweep/recover の本制作。フェーズ変化モーション差分 |
| 2-2 | 本アニメ組み込み | 自分/A/Y | フェーズごとのモーション切替・繋ぎ確認 |
| 2-3 | 発表環境最終適合 | R | 投影・操作環境での最終確認、引っかかり残件 |
| 2-4 | 発表会ビジュアル素材 | 2DデザインM | ポスター/サムネ等 |
| 2-5 | タイトル/クリア演出強化 | 3DデザインM | `game_clear.rs`/`game_over.rs`（余力があれば） |
| 2-6 | 音響最終チェック | K | 会場スピーカー想定の音量・ループ |
| 2-7 | リハーサル・発表会運用 | 全員 | 12/21・1/15リハーサル、1/18発表(2〜4限) |
| 2-8 | 当日hotfix | 自分/A/Y | 最終ビルド・既知バグ緊急修正 |

### フェーズ3：1/22〜2/9（データ整理・合同発表会）

| # | タスク | 担当 | 内容 |
|---|---|---|---|
| 3-1 | リポジトリ・データ整理 | 自分/A/Y | `tmp_anim/` 削除、`AGENTS.md` にビルド/実行手順追記、未コミット整理 |
| 3-2 | 合同発表会向け最終版 | 自分/A/Y | 発表時間に合わせたデモ尺調整、`--no-default-features` 最終ビルド |
| 3-3 | 合同発表会準備・発表 | 全員 | 1/22〜準備、2/9発表(5,6限) |
| 3-4 | 研究紀要・記録物最終化 | 自分/A/Y | 技術的学び（Blender変換・ルートモーション検証・Bevy最適化）を追記 |

---

## 5. 直近の具体的アクション（今週）

> 他担当の進行を待たずに開発班が進められるタスクの詳細は [DEV_BACKLOG.md](DEV_BACKLOG.md) を参照（パーティクル拡張・リザルト強化・オーディオ演出・基盤整備）。

1. **Wへドラゴンアニメ3本の発注**（idle/telegraph/stagger優先、残り4本は後回しで合意）
2. **Devinで `dragon/animation.rs` の組み込み準備**（GLBが来たら即載せられる状態に）
3. **`mainMap.glb` の共有方法をチームで決める**（Live Share or 手動）
4. **Cドライブの空き容量を確保**（`cargo clean` or 不要ファイル削除）
5. **`AGENTS.md` にビルド/実行/テストコマンドを追記**（チーム・Devin共通の知識として）
