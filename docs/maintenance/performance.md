# パフォーマンス記録

## ビルド

| 計測 | 値 | 備考 |
|---|---|---|
| `cargo test` | 数十秒 | devプロファイル |
| `cargo check --all-targets` | 約7〜8秒（差分） | |
| `cargo build --release` フル | 16m33s | 2026-12-11実測 |
| `cargo build --release` 差分 | 約7分 | 旧設定の約19分から短縮 |
| `cargo build --profile maxperf` | 約17〜19分 | fat LTO + cgu=1 |
| `cargo build --profile dev-release` 初回 | 約15分 | 依存も別プロファイルで再コンパイルされるため |
| `cargo build --profile dev-release` 差分 | 1〜2分 | dev.ps1 用 |

プロファイル（`Cargo.toml`）:

| プロファイル | 用途 | 設定 |
|---|---|---|
| `dev` | `cargo run` / `cargo test` | opt-level=1、依存は3 |
| `dev-release` | `dev.ps1` | release継承 + LTO無し + cgu=256 + opt-level=2 + incremental |
| `release` | `cargo build --release` | thin LTO + cgu=16 + incremental + panic=abort |
| `maxperf` | `release.ps1` | release継承 + fat LTO + cgu=1 + incremental=false |

## 実行時の対策（実装済み）

| 対策 | 場所 | 内容 |
|---|---|---|
| `FIXED_UPDATE_HZ = 50` | `gameplay/mod.rs` | Bevyデフォルト64Hzから低下 |
| `SHARED_GROUND_PROBE` | `constants.rs` | 下向きレイを1フレーム1回に集約 |
| `SYNC_ANIMATION_SPEED_TO_MOVEMENT` | `constants.rs` | アニメ再生速度を実速度に同期 |
| `DOUBLE_SIDED_MAP_MATERIALS` | `scene.rs` | マップ法線対策。falseで負荷減 |
| クールダウン/HPバーの差分更新 | `menu/hud/` | 変化がないフレームは書き換えない |
| コライダー走査の打ち切り | `map/proximity.rs` | マップ配下でないメッシュは処理済み化 |
| ドラゴン回避レイの順序 | `dragon/steering.rs` | 中央→左右の順で早期return |
| アニメーションホストキャッシュ | `dragon/` `player/animation.rs` | AnimationPlayer子孫をキャッシュ |
| エレベーターガイド粒子のインプレース化 | `elevator/guide.rs` | 毎フレームのdespawn/respawnをやめた |
| 変化なしTransform書き込みの抑制 | `ik.rs` 等 | 同じ値の書き込みで伝播が走るのを防止 |
| ドラゴン攻撃クエリ巻き上げ | `dragon/attack.rs` | ループ外で1回だけ取得 |
| マップマテリアルの両面描画スコープ化 | `scene.rs` | `MapSceneRoot` 配下のみに限定 |

## 実行時実測（2026-12-12）

release build / RTX 3060 Ti / i5-11400 / High画質・ポストプロセス全ON / InGame静止:

| 条件 | FPS | GPU | CPU | RAM |
|---|---|---|---|---|
| vsyncあり | 60（上限） | 約39.5% | 約1コア | 約1.1GB |
| vsyncなし | 122〜171 | 平均約74%（瞬間98%） | 2〜3コア | 約1.1GB |

60FPS運用では余裕あり。高FPS化するならGPU描画負荷が先に限界。
詳細は `docs/test.md` の実測節を参照。

## ビルド時間短縮でやったこと

- release を thin LTO + cgu=16 + incremental に変更（差分約19分→約7分）
- `[profile.maxperf]` を追加してリリース物だけ最高設定に（`release.ps1` が使用）
- `[profile.dev-release]` を追加して日常の動作確認を高速化（`dev.ps1` が使用）
- `inspector` feature をデフォルト無効化（`--features inspector` で有効化）
- bevy を `default-features=false` にして bevy_audio を除外、音声は kira に一本化
- リンカは rust-lld 維持（link.exe 比でフルビルド約23%高速）
- `.cargo/config.toml` に `rustc-wrapper = "sccache"`（テンプレートは `.cargo/config.toml.example`）
- ローカルの `SCCACHE_CACHE_SIZE` を `30G` に拡張（既定 `10 GiB` では Bevy 系の複数プロファイルで上限に到達するため）
- GitHub Actions（`ci.yml` / `release.yml`）に `mozilla-actions/sccache-action@v0.0.11` + `SCCACHE_GHA_ENABLED: "true"` + `CARGO_INCREMENTAL: 0` を導入（`Swatinem/rust-cache@v2` は `cache-targets: false` にして Cargo registry/git のみキャッシュ）

### sccache ローカル導入手順（他環境向け）

```powershell
# 1. インストール（バイナリ配布を使う場合は scoop / winget / GitHub Releases でも可）
cargo install sccache

# 2. 設定ファイルを配置（.cargo/config.toml は .gitignore 管理外）
Copy-Item .cargo/config.toml.example .cargo/config.toml

# 3. キャッシュ上限を拡張（推奨: 30G。ディスク空き容量に合わせて調整）
[Environment]::SetEnvironmentVariable('SCCACHE_CACHE_SIZE', '30G', 'User')

# 4. 反映・確認
sccache --stop-server
sccache --start-server
sccache --show-stats
```

補足:
- `Cargo.toml` の `release` / `dev-release` には `incremental = true` を設定している（`dev` も既定で有効）。`sccache` はインクリメンタル有効なクレートをキャッシュしないが、Cargo は依存クレートを既定で `incremental = false` としてビルドするため依存側のキャッシュは有効に機能する。自クレート（`kaken`）の差分ビルドは Cargo の incremental の方が高速なため維持している。
- feature やリンカを切り替えると依存全体が再コンパイルされる点に注意。

## 残課題

- `KAKEN_NO_VSYNC=1` が現環境で60fpsに頭打ち（間接ディスプレイ経由の可能性）。
  ローカルモニタでの再計測が必要。`KAKEN_FPS_LOG=1` で `[Perf] fps=` を出せる
- `fix_map_materials` のスコープ化で、マップ以外のモデルで面が欠ける場合は
  法線/巻き順の問題（`known-issues.md` 参照）
- ドラゴンステアリングの FixedUpdate 移行は未実施
- CPUプロファイル（`cargo flamegraph` 等）は未実施
- 長時間プレイでのメモリリーク監視は未実施
