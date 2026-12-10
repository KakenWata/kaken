# COLD COLOSSEUM

## 概要

**COLD COLOSSEUM** は、氷を操る主人公が悪のボスである竜（ドラゴン）を倒すことを目的とした、**3Dハイスピードアクションゲーム**です。

剣による近接攻撃、氷を使った魔法攻撃、ダッシュによる回避、チャージ式のガードなどを駆使して敵と戦い、最終的にドラゴンの討伐を目指します。

## ゲームの特徴

- 3Dフィールドで繰り広げられるハイスピードアクション
- 片手剣を使用した近接攻撃
- 氷を利用した2種類の魔法攻撃
- ダッシュによる高速な回避アクション
- 3段階チャージ式のガードシステム（パリィ・ジャスト回避あり）
- エレベーターに乗ってボスの闘技場へ向かうステージ構成
- 3種類の攻撃とHPに応じたフェーズ変化を持つドラゴンボス戦
- ポーズメニュー、リトライ/タイトル復帰、キーコンフィグ対応の設定画面
- インゲームタイマーによるタイムアタック計測とベストタイム記録
- コンボ数・段階ダメージのHUD表示
- ヒットストップ・画面シェイク・被弾フラッシュ等の演出（個別ON/OFF可）

## 操作方法

| 操作 | キー（初期値） |
|---|---|
| 移動 | `W` / `A` / `S` / `D` |
| ジャンプ | `Space` |
| 通常攻撃 | 左クリック |
| 魔法攻撃A | `Q` |
| 魔法攻撃B | `E` |
| ガード | 右クリック（長押しでチャージ） |
| 回避 | ジャンプ + `W` / `A` / `S` / `D` |
| ポーズ | `Esc` |

キー配置は設定画面の「Key Config」から変更でき、設定ファイルに保存されます。

### タイトルメニュー

3D時計のメニューは `W` / `S` または上下矢印キーで選択し、`Enter` で決定します。
`START` でゲーム開始、`CONFIG` で設定、`QUIT` で終了します。

### 通常攻撃

**左クリック**

片手剣を振り回して敵を攻撃します。

### 魔法攻撃A

**Qキー**

魔法によって氷の剣をスポーンさせます。

氷の剣はプレイヤーの後方から膨らむように出現し、弧を描きながら敵を追尾して攻撃します。

### 魔法攻撃B

**Eキー**

剣を地面に突き刺し、周囲に氷を発生させる範囲攻撃です。

### 回避

**ジャンプ + W / A / S / D**

入力した移動方向にダッシュし、敵の攻撃を回避します。

### ガード

**右クリック**

剣を構えて敵の攻撃を防ぎます。

ガードは3段階のチャージ式になっています。

- 1段階目：20%
- 2段階目：50%
- 3段階目：100%

チャージ段階に応じてガード性能が変化します。

ガードは敵の攻撃をタイミングよく受け止めるとパリィ（反射）が発生し、ジャスト回避でも敵攻撃を無効化できます。

## エレベーター

ゲーム開始地点からボスの闘技場へは、マップ上のエレベーターに乗って移動します。

- プラットフォーム近くにいると自動で起動し、目的地まで移動します
- 乗っている間はプラットフォームに追従し、歩き回ることもできます
- 到着後は自由に降りられます
- 移動経路は発光粒子のガイドで表示されます

## ドラゴンの攻撃

ボスのドラゴンはHPに応じて3つのフェーズを持ち、それぞれ異なる攻撃を繰り出します。

| フェーズ | 条件 |
|---|---|
| 1 | 通常 |
| 2 | HP 50% 以下 |
| 3 | HP 25% 以下 |

攻撃はすべて予兆（テレグラフ）付きで、地面マーカーや音で事前に知らせます。

- **ブレス**：プレイヤーへ向かう炎弾
- **チャージ**：ドラゴンが突進するボディアタック
- **尻尾払い**：ドラゴン足元の広範囲攻撃

## ポーズメニュー

`Esc` キーでポーズメニューを開閉します。ポーズ中はゲームワールドが停止し、以下の操作ができます。

- **Resume**：ゲーム再開
- **Settings**：設定画面（ゲーム中も開けます）
- **Home**：タイトル画面へ戻る
- **Quit**：ゲーム終了

## ゲームオーバー / クリア

- プレイヤーが死亡するとゲームオーバー画面になり、**Retry**（リトライ）またはタイトルへ戻れます
- ドラゴンを倒すとクリア画面になります。クリアタイムとベストタイム（`best_time.txt` に保存）を表示し、**Retry** / **Title** ボタンで次の行動を選べます
- タイムはポーズ中を除く実プレイ時間で計測されます

## ゲームの目的

氷を操る主人公を操作して敵との戦闘を突破し、最終的に待ち受ける**悪の竜（ドラゴン）を倒すこと**が目的です。

## 必要環境

- OS：Windows 10 / Windows 11
- ゲームエンジン：Bevy

## 起動方法

ビルド済みの場合は `kaken.exe` を起動してください。

ソースコードから起動する場合は、Rust と Cargo をインストールしたうえで、プロジェクトのルートディレクトリから次のコマンドを実行します。

```powershell
cargo run --release
```

## 開発とテスト

### 全テスト

ユニットテストとヘッドレス統合テストをすべて実行します。

```powershell
cargo test
```

### テスト一覧

このプロジェクトは単一のバイナリクレートです。テストはモジュール名で絞り込んで実行できます。

| テストモジュール | 確認内容 | 実行コマンド |
|---|---|---|
| `gameplay::combat::tests` | ガード段階と軽減率 | `cargo test gameplay::combat::tests` |
| `gameplay::character::damage::tests` | ダメージ、パリィ、最小ヒット範囲 | `cargo test gameplay::character::damage::tests` |
| `gameplay::player::skill::tests` | クールダウン、範囲攻撃の重複命中防止 | `cargo test gameplay::player::skill::tests` |
| `gameplay::scene::tests` | ゲームシーン生成とプレイヤー・ボスの初期値 | `cargo test gameplay::scene::tests` |
| `gameplay::map::tests` | 地形デバッグ色、移動床コライダー分類 | `cargo test gameplay::map::tests` |
| `gameplay::elevator::tests` | 起動、全移動段階、単一マーカー時の上昇経路、プレイヤー輸送、一時停止、リセット | `cargo test gameplay::elevator::tests` |
| `menu::loading::tests` | 必須アセット待機とゲーム状態への遷移 | `cargo test menu::loading::tests` |
| `menu::hud::hp::tests` | HP比率とバー幅 | `cargo test menu::hud::hp::tests` |
| `menu::hud::skill::tests` | スキルHUDのアセット順 | `cargo test menu::hud::skill::tests` |
| `menu::settings::persistence::tests` | 設定保存、復元、破損データ処理 | `cargo test menu::settings::persistence::tests` |

すべてのテスト名を表示するには、次のコマンドを実行します。

```powershell
cargo test -- --list
```

特定のテストだけを実行する場合は、完全なテスト名を指定します。

```powershell
cargo test gameplay::elevator::tests::elevator_completes_all_route_phases -- --exact
```

テスト内のログも表示する場合は、`-- --nocapture` を追加します。

### ウィンドウを使ったゲームフロー確認

実際のアセットとゲームウィンドウを使用する combat self-test は、通常の `cargo test` とは別に起動します。

ボス撃破ルートを確認するには、次のコマンドを実行します。

```powershell
$env:KAKEN_COMBAT_SELFTEST = "1"; cargo run
```

プレイヤー敗北ルートを確認するには、値を `player` にします。

```powershell
$env:KAKEN_COMBAT_SELFTEST = "player"; cargo run
```

self-test を無効にして通常起動に戻すには、環境変数を削除します。

```powershell
Remove-Item Env:KAKEN_COMBAT_SELFTEST -ErrorAction SilentlyContinue
```

この確認は実際にウィンドウを起動するため、自動テストには含めていません。

## 設定画面

タイトルの `CONFIG` またはゲーム中のポーズメニューから開けます。設定は設定ファイルに保存されます。

- **Controls**：キーコンフィグ（移動・ジャンプ・ダッシュ・スキル）
- **Sound**：マスター / BGM / SFX / 環境音 音量、サウンドのオンオフ、ポーズ時BGMミュート
- **Video**：画質プリセット（Low / Medium / High：MSAAとシャドウの切り替え）、視野角、フルスクリーン、マウス感度、戦闘演出トグル（Hit Stop / Screen Shake / Hit Flash / Hit Particles / Parry Effect）
- **Dev**：デバッグ表示（FPS・クールダウン・座標・地形色・IK・レイキャスト）

## デバッグ設定

設定画面の「Dev」タブには各種デバッグ表示があります。

- **Terrain Colors**：マップ上の各メッシュに異なる淡いランダム色を適用して地形を見分けやすくします
- **Raycast Debug**：実行中の全レイキャスト（プレイヤーの接地判定・カメラ衝突・スキル判定など）を3D空間に可視化します
- **FPS / Cooldown / Player Position / IK Debug**：各種デバッグ情報の表示

## ドキュメント

- [AGENTS.md](AGENTS.md)：エージェント/開発者向けプロジェクト規約・構成・既知の問題
- [Documents/DEV_PLAN.md](Documents/DEV_PLAN.md)：開発計画・フェーズ
- [Documents/DEV_BACKLOG.md](Documents/DEV_BACKLOG.md)：開発班が他者の進行に依らず実行できるタスク詳細（パーティクル拡張・戦闘・オーディオ・基盤）
- [Documents/TEST.md](Documents/TEST.md)：テスト仕様・実行方法・既知失敗の記録
- [Documents/WBS.md](Documents/WBS.md)：作業分解構成（WBS）
- [docs/maintenance/project-audit.md](docs/maintenance/project-audit.md)：プロジェクト監査・完成度
- [docs/maintenance/known-issues.md](docs/maintenance/known-issues.md)：既知の問題・不具合一覧
- [docs/maintenance/feature-roadmap.md](docs/maintenance/feature-roadmap.md)：今後の機能計画
- [docs/maintenance/unused-code.md](docs/maintenance/unused-code.md)：未使用コード調査記録
- [docs/maintenance/performance.md](docs/maintenance/performance.md)：ビルド/実行性能記録
- [docs/maintenance/resume-progress.md](docs/maintenance/resume-progress.md)：作業再開用の進捗管理ファイル

## 主なコード構成

- `src/gameplay/scene.rs`：マップ、プレイヤー、ボスの生成
- `src/gameplay/elevator/`：エレベーターの状態・スポーン・制御・ガイド演出
- `src/gameplay/dragon.rs` / `src/gameplay/dragon/attack.rs`：ドラゴンの状態機械と攻撃実体
- `src/gameplay/ik.rs`：足のIK・視覚ルート補正
- `src/gameplay/ground_probe.rs`：共有グラウンドレイキャスト
- `src/gameplay/ray_debug.rs`：レイキャスト可視化
- `src/gameplay/player/attack.rs`：通常攻撃、ガード、追尾剣
- `src/gameplay/player/skill.rs`：スキル、範囲攻撃、クールダウン
- `src/gameplay/player/step_up.rs` / `ground_stick.rs` / `movement.rs`：移動・段差昇降・接地処理
- `src/gameplay/character/damage.rs`：命中判定、ダメージ、無敵時間、死亡処理
- `src/menu/`：タイトル・設定・ポーズ・HUD・ローディング画面

## 使用技術

### Bevy

ゲーム開発には Bevy を使用しています。

## 使用アセット・ライセンス

本ゲームでは、**SiroinoSotai（しろいの素体）**をはじめとする無料アセットを使用しています。

「SiroinoSotai」は、VRChat向けのアバターや衣装制作を想定して設計された3D共通素体です。

「SiroinoSotai」は CC0 ライセンスで提供されており、個人・法人、商用・非商用を問わず自由に利用できます。また、利用報告・許可申請・クレジット表記は必要ありません。

配布元：

[SiroinoSotai（しろいの素体） - BOOTH](https://booth.pm/ja/items/8268676)

その他の外部アセットについては、それぞれの配布元が定めるライセンス・利用規約に従って利用しています。

### Mixamo アニメーション

プレイヤーのアニメーションには、Mixamo のアニメーション素材を使用しています。

プロジェクト内の素材は `assets/player/animations/` にあり、取得した FBX とゲーム用に変換した GLB を含みます。

Adobe の [Mixamo FAQ](https://helpx.adobe.com/creative-cloud/faq/mixamo-faq.html) では、Mixamo のキャラクターおよびアニメーションを、ゲームを含む個人・商用・非営利のプロジェクトで利用できると案内されています。

本プロジェクトでは素材の出典として Mixamo を明記します。素材ファイルをゲーム本体から分離して単体で再配布・販売することは避け、利用・公開・再配布の前に Adobe の最新の利用規約と FAQ を確認してください。

この記載は、Mixamo 素材の権利を本プロジェクトが所有することを意味しません。

## 著作権

Copyright (c) 2026 COLD COLOSSEUM 制作チーム. All Rights Reserved.

本ゲームのプログラム、オリジナルの3Dモデル、ゲームシステム、演出、その他のオリジナル制作物に関する著作権は、**COLD COLOSSEUM 制作チーム**に帰属します。

ただし、外部から提供・取得したアセット、ライブラリ、その他の素材については、それぞれの権利者および配布元が定めるライセンス・利用規約が適用されます。

## 制作目的

本ゲームは、**課題研究の成果物として制作されたゲーム作品**です。