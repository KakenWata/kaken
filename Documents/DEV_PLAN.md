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

> 他担当の進行を待たずに開発班が進められるタスクの詳細は下記「開発班バックログ」セクションを参照（パーティクル拡張・リザルト強化・オーディオ演出・基盤整備）。

1. **Wへドラゴンアニメ3本の発注**（idle/telegraph/stagger優先、残り4本は後回しで合意）
2. **Devinで `dragon/animation.rs` の組み込み準備**（GLBが来たら即載せられる状態に）
3. **`mainMap.glb` の共有方法をチームで決める**（Live Share or 手動）
4. **`AGENTS.md` にビルド/実行/テストコマンドを追記**（チーム・Devin共通の知識として）

---

## 6. 開発班バックログ（他者の進行に依存しないタスク）

作成: 2026-12-11 / 詳細版。W（アニメ）・R（マップ）・2D/3Dデザイン・K（音響）など他担当の進行を待たずに、開発班（自分/A/Y）がコードだけで進められるタスク。
外部素材が必要なタスクは「素材到着後の作業手順」として分離し、今できる下準備も明記する。

凡例: 工数感 = S(半日以内) / M(1〜2日) / L(3日以上) / ?(要調査)

### 6.1 パーティクル・エフェクト拡張【最重要・中核テーマ】

#### 役割分担（hanabiでやること / Mにデザインしてもらうこと）

**開発班は bevy_hanabi 0.19 を使い切る前提で実装する。** hanabi は板ポリ（ビルボード）だけでなく、**`EffectMesh` / `EffectAsset::mesh()` によるメッシュパーティクル**と **`ParticleTextureModifier::sprite_grid_size` によるフリップブック（アニメーションテクスチャ）** もサポートする（0.19.0 ソース確認済み）。したがって「板ポリ片・ローポリ片・連番炎テクスチャ」は **Mがアセットを作れば hanabi でそのまま出せる**。

現在のエフェクト基盤は `src/gameplay/fx/`：

| 系統 | 実装 | できること | できないこと |
|---|---|---|---|
| `particles.rs` | bevy_hanabi 0.19（`default-features=false, features=["3d"]`） | GPUパーティクル、グラデーション(色/サイズ/透明度)、球/円筒/コーン形状スポーン、ドラッグ・重力・加速度、ビルボード板ポリ、**メッシュパーティクル（`EffectMesh`）**、**フリップブック（`sprite_grid_size`）**、式による初期化/更新 | ボリューム/レイマーチ炎煙、パーティクル同士・地形との衝突、サブエミッター（0.19非対応）、速度方向へ伸びるストレッチ板、パーティクル単位のメッシュバリエーション（1エフェクト1メッシュ） |
| `trail.rs` | 自前リボンメッシュ | 剣・ダッシュの軌跡（毎フレームメッシュ再構築） | パーティクルベースの残像、剣以外への汎用化は未整備 |
| `blob_shadow.rs` | デカール的影 | 足元の偽影 | — |
| `hit_stop.rs` | Time<Virtual>停止 | ヒットストップ | — |

**hanabi が不得意なもの → Mにデザインしてもらうアセット一覧**（これが今回の発注リスト）:

| hanabiの不得意 | Mへの発注物 | 使い道 |
|---|---|---|
| 3D形状・厚みのある破片（板ポリ1枚では物足りないもの） | **ローポリ片メッシュ**: 氷片（3〜5種バリエーション）、火の粉/火の粉カード、岩片、剣気片、パリィの衝撃波デブリ。Blenderでローポリ＋ペイント済みテクスチャ or 単色+法線 | `EffectMesh` でメッシュパーティクル化。複数種を出したい場合はエフェクトを複数定義して混在スポーン |
| 炎・煙・爆発の「動き」 | **フリップブック用スプライトシート**: 炎のゆらぎ（8〜16コマ）、煙の立ち昇り、爆発/衝撃波の開くリング。透過PNG・グリッド状に並べる | `sprite_grid_size` で時間進行に沿ってコマ送り。板ポリ炎ジェット・着地リングに使用 |
| リング状の波紋・床面エフェクト | **リング/波紋メッシュ or リングテクスチャ**: パリィ成功リング、着地ショックウェーブ、スキルB氷結床、エレベーター到着の光条 | Plane3d系メッシュ＋`EffectMesh`、またはbillboard板＋リングテクスチャ |
| 帯状・尾を引く軌跡 | **リボン/帯メッシュ or グラデーション帯テクスチャ**: ブレスの火柱、尻尾払いの薙ぎ払い、剣・スキル軌跡の強化版 | `trail.rs` のリボンを拡張するか、帯メッシュを `EffectMesh` に割当 |
| 速度方向に伸びる飛翔物エフェクト | **縦長グラデーションカード**（炎の矢、氷の矢、突進風圧） | ストレッチ非対応のため、あらかじめ縦長に描いた板ポリで誤魔化す |
| ボリューム感のある大火・煙（レイマーチ相当） | **大判フリップブック or 複数層メッシュカード**: ドラゴンブレス全体、登場演出の業火 | hanabiの限界を「複数エフェクトの重ね掛け＋大きな板ポリカード群」で誤魔化す。フェイク前提 |

**開発班側の方針**: 上記アセットが届くまでは、hanabiの既存能力（グラデーション・形状・フリップブック・`EffectMesh`への暫定プレーン/箱メッシュ）で先行実装し、**マテリアル/メッシュ差し替え口を `FxAssets` に用意しておく**。Mの素材が来たらパス差し替えだけで見た目が上がる構造にする。

#### 実装候補（3DデザインMのドラゴン色塗り完了後に本実装）

色塗り完了を待つものは「ドラゴン本体に紐づく位置合わせが必要」なもの。コード側の下準備は今すぐ可能。

- **ブレス攻撃の炎上ジェット【L・要ドラゴン色塗り後】**
  - 現状: `dragon/attack.rs` で発射時に `FxKind::Breath` を1回バースト＋炎テクスチャのメッシュ弾。持続的な火柱になっていない
  - 目標: ドラゴン口元からプレイヤー方向へ数秒間、途切れない炎の流れ
  - 実装方針: `SpawnerSettings::rate(rate)` + `FxLifetime` を長めに（攻撃継続時間に合わせる）。スポーン位置をドラゴンの口元へ追従（Transformを毎フレーム更新 or 子エンティティ化）。色グラデーションを「白熱→橙→煙」に3段化。口元位置は当面 `origin + direction * 2.0` のオフセットで代用可、リギング後は口ボーンへ差し替え（`attack.rs:413` に差し替えコメント済み）
  - メッシュ炎カード版（板ポリ炎）を作る場合は `EffectMesh` に炎カードメッシュを割り当て、Mのペイント済み炎テクスチャを使う
  - トグル: `fx_breath_flame_enabled`（GameSettings v15）

- **チャージ時の砂埃トレイル【M・色塗り後推奨だが先行可】**
  - 現状: `FxKind::Dust` は着地/ダッシュ用バーストのみ
  - 目標: ドラゴンが突進する間、足元から継続的に砂埃が巻き上がる
  - 実装方針: `rate` スポナーをドラゴン位置に追従配置、低速・上向き初速・長めlifetime・土色グラデーション。`DragonAct::Charge` 中だけアクティブにするゲートが必要
  - トグル: `fx_charge_dust_enabled`

- **尻尾払いの扇状エフェクト【M・色塗り後】**
  - 現状: TailSweep は判定のみで専用エフェクトなし
  - 目標: 尻尾の薙ぎ払い範囲に扇/円弧状の気流エフェクト
  - 実装方針: `SetPositionCone3d` で扇形スポーンを試す。難しければ範囲全体に低速パーティクル＋Ring状テクスチャで誤魔化す。**要プロトタイプ**
  - トグル: `fx_tail_sweep_enabled`

- **パリィ成功の専用リング【S・今すぐ可能】**
  - 現状: パリィ成功時は `FxKind::Skill`（汎用衝撃波）を流用＋ヒットストップ0.12s
  - 目標: 「受け止めた」感を出す同心円リング＋短い白フラッシュ
  - 実装方針: 新規 `FxKind::ParryRing`。半径方向初速を揃えたパーティクル＋Ring状テクスチャ（`soft_particle_image` と同じ手順でコード生成可能）＋ごく短い寿命
  - トグル: 既存 `fx_parry_effect_enabled` に内包

- **着地・ダッシュの強化【S〜M・今すぐ可能】**
  - 現状: `FxKind::Dust` バーストのみ
  - 目標: 着地時に「ドン」とリング状の砂煙＋微小シェイク連動
  - 実装方針: Dust のパラメータ強化 or 新規 `FxKind::LandingRing`。着地検出は `ground_stick.rs`/`movement.rs` の接地遷移を参照
  - トグル: `fx_landing_enabled`

- **剣・スキルの軌跡パーティクル【M・今すぐ可能】**
  - 現状: `trail.rs` のリボンメッシュ（剣・ダッシュのみ）
  - 目標: スキルA（氷の剣）飛行中の軌跡、スキルB（氷の範囲）の展開リング
  - 実装方針: 氷の剣は発射体に `rate` スポナーを追従 or 既存リボンを `TrailKind` 拡張で流用。スキルBは床面に広がるリング状エフェクト（ParryRing 応用）
  - トグル: `fx_skill_trail_enabled`

- **メッシュ系パーティクル（板ポリ/ローポリ片）【M・素材は後でOK】** ★板ポリ系の要
  - 現状: hanabi の `EffectMesh`/`EffectAsset::mesh()` でメッシュパーティクルは出せるが、現在は `DefaultMesh`（板ポリ）のみ
  - 目標: 氷片・火の粉・岩片など、Mが作るローポリ片メッシュを `EffectMesh` に割り当ててスポーン
  - 実装方針: `EffectAsset` に `mesh` を設定するか、スポーンエンティティに `EffectMesh(handle)` を付与。メッシュは `assets/` に置き `FxAssets` にハンドルを集約。**Mの素材が来るまでは暫定で箱/板/三角錐メッシュをコード生成して先行実装**し、差し替え口だけ用意する
  - 用途候補: 被弾時の氷片飛散、ブレスの火の粉、ドラゴン着地の岩片、パリィの衝撃波デブリ
  - トグル: `fx_mesh_particles_enabled`

- **ボス登場演出【M・色塗り後〜GLB待ちでも一部可】**
  - 現状: エレベーター到着→ドラゴン出現は `scene.rs` の `DragonEncounterSpawn` で制御。演出は最小限
  - 目標: 出現時の闘技場オーラ/衝撃波/地鳴りSE（SEは素材待ち、パーティクルは可）
  - 実装方針: スポーン時に `Skill` 大型版＋`Dust` 広範囲＋画面シェイク大きめ
  - トグル: `fx_dragon_intro_enabled`

- **その他の小粒エフェクト【各S】**
  - ガード構え/パリィチャージ中のオーラ: `rate` スポナーをプレイヤーに追従（ガードレベルで色変化）
  - エレベーター到着/出発の光条エフェクト
  - ゲームクリア/オーバー画面へのパーティクル演出

#### パーティクル実装の共通ルール

- 新エフェクトは `FxKind` 追加 → `build_fx_assets` で `EffectAsset` 構築 → `spawn_effect` または追従スポーンシステム、の3点セット
- **全エフェクトに `GameSettings` トグルを必須化**（`fx_*_enabled`、設定v15以降、Videoタブに追加）
- `SpawnerSettings::rate`/`burst` を使う場合は `FxLifetime` と掃除系を必ずセットで実装（`despawn_expired_effects` が既にある）
- メッシュ系パーティクルは hanabi の `EffectMesh`/`EffectAsset::mesh()` で実装し、専用ECSシステムは作らない（Mのメッシュ素材は `FxAssets` に集約して差し替え可能にする）
- Mへのアセット発注は「hanabiが不得意なもの」表に従う。届くまでは暫定メッシュ/テクスチャで先行実装する
- パーティクル数・品質は `GraphicsQuality` 連動を検討（Low で count 半減など。現状は未連動）
- テスト: `EffectAsset` 構築のスモークテストを `particles.rs` の `#[cfg(test)]` に追加する文化を推奨

### 6.2 戦闘・ゲーム性（コードのみで完結）

- **ロックオン/エイム補助【L・要設計判断】**
  - 現状: TPSカメラ（`camera.rs`）＋マウス照準。ロックオン機構なし
  - 検討案: ソフトロック（攻撃時に照準に近い敵へ軌道補正）/ ハードロック（専用キーでカメラ追従、UIマーカー必要）/ エイム補助のみ（マウス感度を敵方向に微補正）
  - 依存: なし。**トグル必須＋デフォルトOFF推奨**（TPS操作性を壊しやすい）

- **リザルト画面の強化【M・今すぐ可能】**
  - 現状: GameClear に TIME/BEST/NEW!、GameOver にタイム表示。被ダメージ・評価なし
  - 実装案: `RunTimer` と同じく `RunStats` リソースを追加し、被ダメージ合計・最大コンボ・回避成功数・パリィ成功数をラン中に集計（`damage.rs`/`attack.rs`/`combat.rs` の既存イベントポイントにフック）。GameClear/GameOver に表示。評価（S/A/B/C）はクリアタイム＋被ダメージから算出。**バランスは要調整**
  - 依存: なし

- **チュートリアル再表示【S・今すぐ可能】**
  - 現状: `SHOW_CONTROLS_TUTORIAL` で初回のみ表示、任意入力で消去（`tutorial.rs`）
  - 実装案: 設定画面に「Controls Tutorial: Show/Hide」トグル or ポーズメニューに再表示ボタン。ポーズメニューは画像ボタン（`pause/select_*.png`）なので新規ボタンは素材待ち → **設定画面にトグルを置く方が現実的**
  - `GameSettings::show_controls_tutorial` を永続化し、InGame突入時に参照
  - 依存: なし

- **セーブ/ロード（到達地点）【M・今すぐ可能】**
  - 現状: `best_time.txt` のみ永続化。到達地点なし
  - 実装案: エレベーター到着・ドラゴン戦突入などのチェックポイントを `checkpoint.txt` に保存。「Continue」はタイトルメニュー改修が必要で中規模。最低限「前回到達地点」を記録してデバッグ表示でも可
  - 依存: なし

- **その他の小粒ゲーム性【各S〜M】**
  - コンボ継続ボーナス: 一定コンボ維持で次の一撃ダメージ微増（`combo_attack_damage` に継続ボーナス項追加）
  - 被弾回数カウント: ノーヒット演出の布石（`RunStats` と共通基盤）
  - ドラゴンの行動バリエーション: フェーズ2/3で新攻撃追加は `dragon/attack.rs` + `DragonAct` enum の拡張で可能（アニメは `PlaceholderAnimator` で代用継続）
  - 難易度選択: `GameSettings` に `difficulty` を追加し、ドラゴンHP/攻撃力をスケーリング。**バランス要検証**

### 6.3 オーディオ（Kの素材を待たずにコードでできること）

- **BGMのフェード・演出【S・今すぐ可能】**
  - 現状: `start_bgm` で `looped()` 再生のみ。フェードイン/アウトなし
  - 実装案: `linear_fade_in`/`fade_in`（bevy_kira_audioの `AudioTween`）でタイトル→ゲーム開始時にフェードイン、GameOver/Clear遷移時にフェードアウト
  - 依存: なし（既存 `bgm.wav` で実装可）

- **ポーズ時の環境音制御【S・今すぐ可能】**
  - 現状: ポーズBGMミュート実装済み（`bgm_pause_enabled`）。環境音（草原）は鳴り続ける仕様
  - 実装案: `ambient_pause_enabled` トグル追加で環境音もポーズ連動。環境音は `audio.play()` のワンショットなので「止める」ではなく「鳴らさない」制御（`play_grass_card_ambience` に `pause_menu.open` チェック追加）
  - 依存: なし

- **SEのバリエーション自動生成【S・要判断】**
  - 現状: SEは `assets/sound/*.wav` 38本。ドラゴン咆哮・登場ファンファーレなし
  - 実装案: 既存SEを `playback_rate`/`with_volume`/`with_panning` で変化させて「それっぽい」代替を作る（例: dragon_fire を低ピッチで咆哮風に）。**外部素材を勝手に作らないルールとの兼ね合いで要判断**。既存素材の再生パラメータ変更なので新素材ではないと解釈可能だが、ユーザー確認推奨
  - 依存: なし

- **ポジショナルオーディオ【L・要設計判断】**
  - 現状: 調査済み。bevy_kira_audio の `SpatialAudioPlugin`/`with_emitter` は存在するが、`run_spatial_audio` が音量を絶対dB(0〜-60)で毎フレーム上書きするため `sfx_volume` 設定が効かなくなる
  - 実装案: ドラゴンSE（footstep/fire/breath）に `with_emitter(dragon_entity)` を適用。音量問題の回避策は `SpatialDampingCurve` 拡張 or 「距離減衰のみ・音量スライダー対象外」と割り切るか、kiraをフォーク/パッチするか。**UX回帰リスクがあるため、実装するなら設定トグル＋デフォルトOFFで**
  - 依存: なし（設計判断が先）

### 6.4 技術・基盤（コードのみ）

- **パフォーマンス計測【M・今すぐ可能】**
  - 現状: `FIXED_UPDATE_HZ=50`、`SHARED_GROUND_PROBE` で緩和済みだが実測なし
  - 実装案: レイキャスト回数カウンタ追加（一時的な `#[cfg]` or Dev設定トグル）、`docs/maintenance/performance.md` に計測結果を記録する運用を確立。`cargo flamegraph` / `cargo bloat` の導入検討
  - 依存: なし

- **ウィンドウ・描画設定の拡張【S〜M】**
  - 現状: `apply_graphics_quality` で MSAA/シャドウ/カスケードを画質プリセット連動。`fullscreen` のみ
  - 実装案: `window_mode` を `Fullscreen`/`Borderless`/`Windowed` の3択に拡張、`PresentMode`（Immediate/Mailbox/Fifo）・VSync・FPS上限の設定項目追加。`GameSettings` v15 で永続化
  - 依存: なし

- **ログ出力【S・今すぐ可能】**
  - 現状: `info!`/`warn!` は stdout のみ
  - 実装案: `bevy::log` のファイル出力 or `tracing`/`simplelog` 導入。ローンチ時の不具合報告用に `kaken.log` を出力
  - 依存: クレート追加（`simplelog` 等）の是非を確認

- **アセット・リポジトリ管理【S・判断系】**
  - `mainMap.glb` のGit管理: 現在 `.gitignore` で除外。Git LFS導入 or 別リポジトリ管理 or 「配布は手動」の明文化。**チーム合意が必要**
  - `tmp_anim/` の整理: FBX→GLB変換作業場。変換済みファイルの退避先を決めて削除 or `.gitignore` 確認
  - `Cargo.lock` のGit管理: 現在 `.gitignore`。バイナリ配布アプリなら **コミット推奨**（再現性のため）。チーム判断
  - `--no-default-features` ビルド検証: `default = ["inspector"]` なので inspector 無効ビルドが壊れていないか `cargo check --no-default-features` で確認（短時間で終わる検証タスク）

- **ドラゴンアニメ組み込み準備【済・手順書化推奨】**
  - 現状: `dragon/animation.rs` の `AnimationGraph` + 7クリップ規約（idle/telegraph/breath/charge/tail_sweep/recover/stagger）は実装済み。GLBが来れば `assets/3d/dragon/animations/<name>.glb` に置くだけで動く設計
  - 残タスク: GLB到着時の手順を `docs/` に手順書として残す（命名規則・dragon.glbへの同梱要否・テスト方法）

### 6.5 優先度マトリクス（開発班視点）

| 優先 | タスク | 工数 | 依存 | 理由 |
|---|---|---|---|---|
| ★★★ | パーティクル基盤拡張（共通ルール整備＋ParryRing/LandingRing等の小粒から） | M | なし | 見た目改善の費用対効果が最大。トグル文化に乗せやすい |
| ★★★ | メッシュ系パーティクル（`EffectMesh`＋暫定メッシュ） | M | M素材は後でOK | 板ポリ/ローポリ片は Mの発注物。基盤を先に作り素材差し替え口を用意 |
| ★★★ | ブレス炎上ジェット | L | ドラゴン色塗り | ボス戦の最大の見せ場。色塗り後に集中実装 |
| ★★ | リザルト画面強化（RunStats） | M | なし | デモの完成度に直結。基盤は小さい |
| ★★ | BGMフェード | S | なし | 即効性あり |
| ★★ | `--no-default-features` 検証＋tmp_anim/Cargo.lock判断 | S | なし | フェーズ3タスクの前倒し |
| ★ | ロックオン（ソフトのみ） | L | なし | UXリスク大。プロトタイプから |
| ★ | ポジショナルオーディオ | L | 設計判断 | 音量UX回帰リスク |
| ★ | セーブ/ロード・難易度選択 | M〜L | なし | 余力があれば |

### 6.6 実装時の共通ルール（再掲・AGENTS.md準拠）

- 新機能・新演出は **個別ON/OFF可能** にする（`GameSettings` + 設定UI + persistence バージョンアップ）
- 既存UX・ゲームバランスを壊さない。デフォルトは現行動作維持 or 安全側
- `cargo test` 全件成功を維持（現在106件）。`cargo check --all-targets` で警告を増やさない
- ポーズ対応: 新しいゲームロジックsystemは `pause_menu.open` の早期returnを忘れない
- コメント・ログは日本語。定数は `constants.rs`、アセットパスも同様に集約
- 外部素材（アニメ・モデル・SE・テクスチャ）が必要なものは **勝手に代替素材を作らない**。コード側の下準備だけ進める
