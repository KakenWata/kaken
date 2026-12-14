# コードベース／ビルド分析

2026-12-14 時点の実測値に基づく分析。数値は本リポジトリで実際に計測・確認したもの。
ビルド時間の詳細は `performance.md`、テスト仕様は `docs/test.md` を参照。

## 1. ソースコードの規模と構造

### 規模（実測）

| 項目 | 値 |
|---|---|
| Rust ソースファイル数 | 97 |
| 総行数 | 30,195 |
| 関数定義数（`fn` 出現数・概算） | 約752 |
| テスト数（`#[test]`） | 147（`cargo test` 実測 146件実行） |

### ディレクトリ別行数

| 領域 | 行数 | 構成比 |
|---|---|---|
| `src/gameplay/` | 22,643 | 約75% |
| `src/menu/` | 7,418 | 約25% |
| `src/main.rs` | 134 | — |

`src/gameplay/` の内訳（ファイル数・行数）:

| サブモジュール | 行数 | 主な内容 |
|---|---|---|
| `player/` | 5,638 | 移動・視点・攻撃・スキル・アニメーション・IK連携 |
| `dragon/` | 4,181 | ボスAI・攻撃・アニメーション・クリスタル |
| `elevator/` | 2,024 | エレベーター状態・誘導・スポーン（tests.rs が1,102行） |
| `map/` | 1,553 | マップロード・コライダー生成・地形回復 |
| `fx/` | 1,797 | パーティクル・トレイル |
| `sound/` | 909 | BGM/SE |
| gameplay直下 | 約6,500 | scene/character/combat/pause/ik/breakable 等 |

行数トップのファイル:

| ファイル | 行数 |
|---|---|
| `gameplay/dragon/attack.rs` | 1,456 |
| `gameplay/scene.rs` | 1,309 |
| `gameplay/elevator/tests.rs` | 1,102 |
| `menu/settings/persistence.rs` | 1,089 |
| `gameplay/dragon/procedural_animation.rs` | 907 |
| `gameplay/fx/particles.rs` | 844 |
| `gameplay/player/attack.rs` | 822 |
| `gameplay/character/damage.rs` | 804 |
| `gameplay/player/movement.rs` | 798 |
| `gameplay/player/skill.rs` | 789 |

### 構造上の特徴

- Bevy 0.19 の ECS。システム登録の中枢は `src/gameplay/mod.rs`（521行）で、
  `Update`/`FixedUpdate`/`FixedPostUpdate`/`PostUpdate`/`OnEnter` に集約。
- 定数は `gameplay/constants.rs`、共有 Component は `components.rs` に集約する規約。
- 各モジュール末尾に `#[cfg(test)] mod tests` を置く慣習で、ECS ごとの統合テストを含む。
- `elevator/tests.rs`（1,102行）や `map/tests.rs`（516行）のように、
  テストが実装ファイルを上回る規模のモジュールがある。

## 2. ビルド構成と成果物

### 依存関係（`Cargo.toml`）

- 直接依存 14 crate（`cargo tree` 総ノード数 約1,732）。
- Bevy 本体は `default-features = false` + `2d/3d/ui/exr/bevy_scene/jpeg`。
  `bevy_audio` を切り、音声は `bevy_kira_audio` に一本化済み。
- `inspector` feature（bevy-inspector-egui）はデフォルト無効。
- `bevy_embedded_assets` を `PluginMode::ReplaceDefault` で使用
  （`src/main.rs`）。**アセットを実行ファイルに埋め込む**ため、
  exe サイズとリンク時間の主要因になっている（後述）。
- Windows 固有依存: `winres`、`embed-resource`（build-dependencies）。

### ビルドプロファイル（`Cargo.toml`）

| プロファイル | 用途 | 設定 | 実測ビルド時間 |
|---|---|---|---|
| `dev` | `cargo run` / `cargo test` | opt-level=1、依存は3 | — |
| `dev-release` | `dev.ps1` | release継承 + LTO無し + cgu=256 + opt-level=2 + incremental | 初回約15分、差分1〜2分 |
| `release` | `cargo build --release` | thin LTO + cgu=16 + incremental + panic=abort | フル16m33s、差分約7分 |
| `maxperf` | `release.ps1` | fat LTO + cgu=1 + incremental=false | 約17〜19分 |

（ビルド時間は `performance.md` の計測記録より。2026-12-11 実測含む）

### 生成物サイズ（実測 2026-12-14）

| 成果物 | サイズ |
|---|---|
| `target/debug/kaken.exe` | 335 MB |
| `target/dev-release/kaken.exe` | 290 MB |
| `target/release/kaken.exe` | 294 MB |
| `target/maxperf/kaken.exe` | 262 MB |
| `assets/` 合計 | 190 MB（115ファイル） |

`assets/` の内訳:

| 領域 | サイズ | 主なファイル |
|---|---|---|
| `assets/3d` | 77 MB | SiroinoSotai.glb 24.2MB、panime.glb 14.8MB、mainMap.glb 12.4MB、dragon.glb 5.7MB |
| `assets/sky` | 70 MB | belfast_sunset_puresky_4k.exr 69.7MB |
| `assets/sound` | 32 MB | bgm.wav 18.9MB 他 |
| `assets/fonts` | 8.8 MB | NotoSansJP 可変フォント 8.7MB |

### `target/` ディレクトリ（実測 2026-12-14）

| プロファイル | サイズ |
|---|---|
| `target/debug` | **約47 GB** |
| `target/release` | 約11 GB |
| `target/dev-release` | 約4.7 GB |
| `target/maxperf` | 約3.4 GB |
| **合計** | **約66 GB** |

exe が 260〜335MB あるのは、190MB のアセットを `bevy_embedded_assets` で
埋め込んでいることが主因と考えられる（アセット実サイズ + Bevy 本体の
コード・リソースを含む）。リリース zip のサイズにも直結する。

### ビルド時間の内訳（実測・本セッション含む）

| コマンド | 実測値 |
|---|---|
| `cargo check --all-targets`（差分） | 約7.5秒 |
| `cargo test skill` コンパイル込み | 約17〜29秒（差分） |
| `cargo test` フルコンパイル | 約44秒（差分・キャッシュ有り） |
| `cargo test` テスト実行部 | 約1.7秒（146件） |

差分ビルドが数秒〜数十秒で済むのは sccache（`.cargo/config.toml` の
`rustc-wrapper`）と incremental が効いているため。フルビルド・
プロファイル/feature 切替時は依存全体（約1,700クレートノード）が
再コンパイルされ、15〜19分かかる。

## 3. パフォーマンス上のボトルネックと原因（証拠ベース）

### ビルド面

1. **`target/debug` が約47GB と異常に大きい**
   - 原因候補: incremental コンパイル成果物・dep-info・テストバイナリの蓄積。
     `cargo test` が dev プロファイルで test 用バイナリを別途生成するため
     exe が2系統（`kaken-*.exe`）存在し、差分のたびに増える。
   - 影響: ディスク逼迫、AV スキャン対象増、クリーン時の待ち時間。

2. **exe サイズ 260〜335MB**
   - 原因: `bevy_embedded_assets` によるアセット埋め込み（190MB）+
     Bevy の大きな依存グラフ。debug 情報は release 系では既に削減済み
     （maxperf が最小の262MB）なのに対し、debug が最大なのは
     デバッグ情報の差。

3. **フルビルド 15〜19分**
   - 原因: Bevy + 物理(Avian) + レンダリングの巨大な依存グラフ。
     LTO（thin/fat）と cgu=1（maxperf）はリンク・最適化時間を押し上げる。
   - 既に対策済み: sccache、rust-lld、プロファイル分離、inspector feature 分離。

### 実行時面（`performance.md` の実測とコード上の根拠）

- RTX 3060 Ti / i5-11400 で vsync なし 122〜171 FPS、GPU が先に限界
  （平均74%、瞬間98%）。CPU は 2〜3コア、RAM 約1.1GB。
- 残る既知の負荷要因（コード上確認済み）:
  - `update_elevator_guide` の地面プローブ: 今回の変更で1点あたり
    最大5レイ（よけ判定時）×最大48点。プレイヤー移動中のみだが、
    障害物の多い経路では旧来（1レイ/点）より増える。
  - `step_up_small_obstacles`: 壁検出で最大5高さ×前方レイ +
    上向き/下向きプローブ。クールダウン機構で緩和済み。
  - `ray_debug::cast_ray*` は全レイを `Mutex<Vec>` に記録するが、
    `RAY_DEBUG_ENABLED` が false なら早期 return（負荷は小さい）。
  - `player_is_grounded` は `player_move` 内で `apply_network_input_with_delta`
    からも呼ばれ、1フレームに複数回の下向きレイが発生し得る
    （`SHARED_GROUND_PROBE` は IK/アニメ/足音の3系統のみ集約）。

## 4. 最適化の提案

### ビルド時間・開発効率

1. **`target/debug` の定期的な掃除を運用に組み込む**
   - `cargo clean` は全プロファイルを消すので重い。`target/debug` のみ
     削除するか、`cargo sweep`（未使用日数指定で古い成果物を削除）導入を推奨。
     debug 47GB は突出しており、まずここを削る効果が大きい。

2. **アセット埋め込みの再検討**
   - exe 290MB 前後とリンク時間の主因。`bevy_embedded_assets` を
     やめて `assets/` を同梱する方式に戻せば exe は数十MB級に縮み、
     差分リンクも速くなる可能性が高い。ただし配布形態（単一exe配布か
     フォルダ同梱か）と起動時のファイル読み込みコストとのトレードオフ。
     リリース zip に既に assets が含まれるなら埋め込みの意味は薄い。

3. **プロファイル/feature の切替を避ける運用の明文化**
   - `inspector` feature やプロファイルを行き来すると依存全体が再コンパイル
     され15分級になる。`performance.md` に記載済みだが、AGENTS.md にも
     「dev-release で作業、inspector は必要時のみ」を明記すると再発防止になる。

4. **`cargo test` のコンパイル時間**
   - 差分で17〜44秒。テスト用バイナリが別途リンクされるため。
   `cargo nextest` 導入でテスト実行の並列化・バイナリ分割は可能だが、
   リンク回数が増える面もあり効果は要計測。

### コードの保守性

5. **巨大ファイルの分割候補**
   - `dragon/attack.rs`(1,456行)、`scene.rs`(1,309行)、
     `elevator/tests.rs`(1,102行)、`menu/settings/persistence.rs`(1,089行)。
     特に `attack.rs` はドラゴン攻撃の種類ごとに分割余地がある。
     テストファイルは `tests/` ディレクトリへの分離も検討可。

6. **`mod.rs`（521行）のシステム登録**
   - 登録が1箇所に集約されているのは利点だが、タプルが巨大で
   `.before()/.after()` の依存が読み取りにくい。機能単位の
   `add_systems` ブロック化や、スケジュール構成のドキュメント化で
   新規 system 追加時の順序ミスを防げる。

7. **ガイドパーティクルのプローブ負荷監視**
   - 今回追加した「よけ」判定で最悪5レイ/点になる。`docs/test.md` の
   `KAKEN_FPS_LOG` 等で実測し、問題があれば `GUIDE_AVOID_OFFSETS` の
   段階削減やプローブ間引きを検討。

## 5. まとめ

- コードは約3万行・97ファイルで、Bevy ECS の構成は一貫しており
  保守性は良好。テスト147件も揃っている。
- 最大の実務上の問題は **`target/` の約66GB（うち debug が47GB）** と
  **exe 260〜335MB（アセット埋め込みが主因）**。
- ビルド時間は既にかなり最適化済み（sccache・rust-lld・プロファイル分離）。
  残る改善余地は「target 掃除の運用化」と「アセット埋め込み方式の再検討」が
  効果が大きい。
