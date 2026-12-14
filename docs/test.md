# テストのやり方と結果

最終更新: 2026-12-11（`cargo test` 実測）

## 実行方法

```powershell
# 全テスト（ユニット＋ヘッドレス統合テスト）
cargo test

# モジュール名で絞り込み
cargo test gameplay::combat::tests
cargo test menu::settings::persistence::tests
cargo test gameplay::elevator::tests

# 特定のテストだけ（完全名 + --exact）
cargo test gameplay::elevator::tests::elevator_completes_all_route_phases -- --exact

# ログも表示
cargo test -- --nocapture

# テスト名一覧
cargo test -- --list
```

このプロジェクトは単一バイナリクレート。テストは `#[cfg(test)] mod tests` で各モジュールに同居。

## 現在の結果（2026-12-11 実行）

**106 passed / 0 failed / 0 ignored**（2.43s）

全テスト成功。過去に失敗していた `gameplay::ik` のテストは
`PLAYER_VISUAL_CENTER_OFFSET_Y` の意図的オフセットを考慮する形に修正済み
（`docs/maintenance/known-issues.md` 参照）。

## テストモジュール一覧（README準拠）

| モジュール | 確認内容 | 実行コマンド |
|---|---|---|
| `gameplay::combat::tests` | ガード段階と軽減率 | `cargo test gameplay::combat::tests` |
| `gameplay::character::damage::tests` | ダメージ、パリィ、最小ヒット範囲 | `cargo test gameplay::character::damage::tests` |
| `gameplay::player::skill::tests` | クールダウン、範囲攻撃の重複命中防止 | `cargo test gameplay::player::skill::tests` |
| `gameplay::scene::tests` | ゲームシーン生成とプレイヤー・ボスの初期値 | `cargo test gameplay::scene::tests` |
| `gameplay::map::tests` | 地形デバッグ色、移動床コライダー分類 | `cargo test gameplay::map::tests` |
| `gameplay::elevator::tests` | 起動、全移動段階、輸送、一時停止、リセット | `cargo test gameplay::elevator::tests` |
| `menu::loading::tests` | 必須アセット待機と状態遷移 | `cargo test menu::loading::tests` |
| `menu::hud::hp::tests` | HP比率とバー幅 | `cargo test menu::hud::hp::tests` |
| `menu::hud::skill::tests` | スキルHUDのアセット順 | `cargo test menu::hud::skill::tests` |
| `menu::settings::persistence::tests` | 設定保存、復元、破損データ処理 | `cargo test menu::settings::persistence::tests` |

## ウィンドウを使った確認（自動テスト外）

実アセット＋実ウィンドウでゲームフローを確認するセルフテスト。別途起動が必要。

```powershell
# ボス撃破ルート
$env:KAKEN_COMBAT_SELFTEST = "1"; cargo run

# プレイヤー敗北ルート
$env:KAKEN_COMBAT_SELFTEST = "player"; cargo run

# 無効化して通常起動に戻す
Remove-Item Env:KAKEN_COMBAT_SELFTEST -ErrorAction SilentlyContinue
```

## その他のデバッグ用環境変数

| 変数 | 効果 |
|---|---|
| `KAKEN_DEBUG_MOVE=1` | 移動デバッグログ |
| `KAKEN_DEBUG_STEP_UP=1` | 段差昇降デバッグログ |
| `KAKEN_ANIMATION_TEST` | アニメーションテストモード |
| `KAKEN_WALK_BOB_TEST=1` | 歩行ボブ計測 |
| `KAKEN_WALK_BOB_DIRECTION` | ボブ計測の方向指定 |

## 補足

- `cargo test` は dev プロファイル（`opt-level=1`、依存は `opt-level=3`）でビルドされる
- テストは Bevy `App` をヘッドレスで起動する統合テストを含む（`gameplay::elevator::tests` 等）

## ビルド時間の計測記録

2026-12-11 計測。`cargo build`（dev プロファイル、依存フルビルド時）。

| リンカ | ビルド時間 | 備考 |
|---|---|---|
| rust-lld（`.cargo/config.toml` 設定） | **15m42s** | 採用 |
| MSVC link.exe（既定） | 20m25s | 約23%遅い |

- lld の方が約4分43秒速いため `linker = "rust-lld.exe"` を維持
- 差分ビルド（kaken本体のみ再コンパイル）: lld で約15〜35秒
- プロファイル設定は `docs/maintenance/performance.md` 参照
  （release=thin LTO速い版 / maxperf=fat LTO最高速版）
- `inspector` feature はデフォルト無効。使うときは `--features inspector`
- `bevy` は `default-features=false`（2d/3d/ui のみ）。音声は bevy_kira_audio に一本化し bevy_audio を除外済み
- `.cargo/config.toml` の `rustc-wrapper = "sccache"` で依存コンパイルをキャッシュ（要 `cargo install sccache`）

## 実行時パフォーマンス実測（2026-12-12）

`cargo build --release`（thin LTO）で計測。`KAKEN_ANIMATION_TEST=1` でメニューをスキップして
InGameへ自動遷移。計測地点はスポーン直後の静止状態（Idleアニメ強制、ドラゴン未出現の可能性あり。
ドラゴン戦・エレベーター移動中・パーティクル多発時は未計測）。

**環境**: Windows 11 / i5-11400（6C12T）/ RTX 3060 Ti 8GB / RAM 31.8GB
**設定**: graphics_quality=High（MSAA 4x / 4カスケード / shadow map 2048）、
bloom/SSAO/DoF/モーションブラー/色収差/ヴィネット全ON（settings.ron 実値）

### 垂直同期あり（通常プレイ、PresentMode=AutoVsync）

| 指標 | 値 | 計測方法 |
|---|---|---|
| FPS | **60**（1s avg、モニタ60Hz上限） | ゲーム内FPSオーバーレイを画面キャプチャ→OCR |
| GPU利用率 | **約39.5%**（39-40%で安定） | nvidia-smi 5秒×12サンプル |
| VRAM | wgpu確保 **515MiB**（システム全体では約2.84GB） | perfオーバーレイ + nvidia-smi |
| CPU | オーバーレイ表示 約70〜117%（約1コア分） | perfオーバーレイ（sysinfo） |
| RAM | プロセス **約1.12GB**、システム 18.4/31.8GB | perfオーバーレイ + psutil |

### 垂直同期なし（`KAKEN_NO_VSYNC=1`、PresentMode::Immediate）

`main.rs` に計測用の環境変数を追加済み（未設定なら従来通りvsync）。

| 指標 | 値 | 備考 |
|---|---|---|
| FPS | **122 / 162 / 171**（1s avg、3サンプル） | ゲーム内オーバーレイOCR |
| GPU利用率 | **60〜98%（平均約74%）** | nvidia-smi 5秒×15サンプル。瞬間98%まで到達 |
| VRAM | 約2.9〜3.0GB（システム全体） | nvidia-smi |
| CPU | **150〜300%**（6コア中2〜3コア分） | psutilプロセスCPU |
| RAM | 約1.05〜1.12GB | psutil |

### ボトルネック分析

- **vsync時点では余裕あり**: 60FPSキャップに対しGPUは約4割しか使っていない
- **vsync解除でGPUが主犯に**: 平均74%・瞬間98%まで上昇しFPSは120〜170へ。
  この状態ではGPUバウンド気味（CPUは2〜3コアでまだ余裕）
- つまり「60FPS固定なら何も問題ないが、高リフレッシュレート環境や
  フレームレート上限開放ではGPUが先に限界に来る」構造
- 高FPS化したい場合の削減候補は描画負荷側: `DOUBLE_SIDED_MAP_MATERIALS=false` 検証、
  シャドウカスケード/解像度、ポストプロセス（DoF/MB/SSAO）の既定値見直し
- CPU側は現状余裕あり（最大でも全コアの半分以下）。レイキャスト削減の効果は限定的と予想

### 計測の再現方法

```powershell
# 通常計測（vsync）
$env:KAKEN_ANIMATION_TEST="1"; .\target\release\kaken.exe

# vsync解除計測
$env:KAKEN_ANIMATION_TEST="1"; $env:KAKEN_NO_VSYNC="1"; .\target\release\kaken.exe
```

`perf_measure.py` / `perf_measure2.py`（リポジトリ直下）に自動計測スクリプトあり
（nvidia-smi + psutil + 画面キャプチャ。FPS値はスクリーンショットのOCRで取得）。

### 再計測（2026-12-12・最適化後）

最適化適用後の release/dev 両ビルドで `KAKEN_NO_VSYNC=1 KAKEN_FPS_LOG=1` を計測。
`KAKEN_FPS_LOG=1` を `menu/hud/perf.rs` に追加し、0.25秒ごとのFPSをログ出力可能にした
（`[Perf] fps=X.X`、perf_run2.log で確認可能）。

| 指標 | 値 | 前回比 |
|---|---|---|
| FPS | **約60.0で頭打ち** | 前回vsync解除時 122/162/171 → **低下** |
| GPU利用率 | 平均38.2%（33〜42%） | vsync時 39.5% とほぼ同等 |
| CPU | 平均約90%（1コア分弱） | 同等 |
| RAM | 約1.0GB | 同等 |

**FPS頭打ちの分析**: dev ビルド（opt-level=1）でも同じく60.0固定のため、
ゲームロジックではなく **PresentMode::Immediate が現環境で効いていない**
（テアリング非対応のディスプレイ/リモートセッション経由の間接ディスプレイで
vsync相当にフォールバックしている可能性）。前回計測時は122〜171fpsが出ていたため、
コード側の回帰ではなく環境要因の可能性が高い。ローカルモニタ直結で再計測推奨。

今回の最適化（マテリアルの両面描画スコープ化・エレベーターガイド粒子の
インプレース化・Transform変更検出抑制・アニメーションホストキャッシュ）は
フレームあたりのコストを下げるもので、60fpsキャップ環境では数値に出にくい。
高FPS環境での再計測が本来の効果測定になる。
