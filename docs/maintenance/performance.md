# パフォーマンス記録

## ビルド

| 計測 | 値 | 備考 |
|---|---|---|
| `cargo test` | 約17-56s（debug test profile、環境依存） | 106 tests |
| `cargo check --all-targets` | 約7-8s（差分時） | フルは要再計測 |
| `cargo build --release` | **16m33s**（プロファイル変更後のフルリビルド：全依存込み） | 2026-12-11実測。`lto="thin"` + `codegen-units=16` + `incremental=true` に変更 |
| `cargo build --release`（2回目・main.rsのみtouch） | **7m19s** | 旧設定（fat LTO + cgu=1）ではソース1行変更でも約19分かかっていた → **約62%短縮** |

プロファイル設定（`Cargo.toml`）は2系統:

| プロファイル | 用途 | 設定 | ビルド時間 |
|---|---|---|---|
| `release` | 開発・動作確認（`cargo build --release`） | `lto="thin"` / `codegen-units=16` / `incremental=true` / `panic="abort"` | 差分約7分 |
| `maxperf` | GitHubリリース（`release.ps1` が `--profile maxperf` で使用） | `inherits="release"` + `lto="fat"` / `codegen-units=1` / `incremental=false` | 約19分/回（最高性能） |

→ **ビルド時間短縮と実行性能最大化を両立**: 日常は速い `release`、リリース物だけ `maxperf` で最高設定。実行性能差は理論上数%（未A/B計測）。

## 実行時パフォーマンス対策（実装済み）

| 対策 | 場所 | 内容 |
|---|---|---|
| `FIXED_UPDATE_HZ = 50` | `gameplay/mod.rs` | Bevyデフォルト64Hzから低下。物理サブステップとFixedUpdateのレイキャスト負荷を削減。 |
| `SHARED_GROUND_PROBE = true` | `gameplay/constants.rs` | IK・アニメーション・足音判定用の下向きレイを `ground_probe.rs` が1フレーム1回だけ飛ばして共有。 |
| `SYNC_ANIMATION_SPEED_TO_MOVEMENT = true` | `gameplay/constants.rs` | アニメ再生速度を実移動速度に同期（滑り対策）。 |
| `DOUBLE_SIDED_MAP_MATERIALS` | `gameplay/scene.rs` | マップ法線の不揃い対策。falseでフラグメント負荷減（面が欠ける可能性あり）。 |
| クールダウン表示の差分更新 | `menu/hud/skill.rs` | 変化がないフレームはText/Visibilityを書き換えない。 |
| HPバーの差分更新 | `menu/hud/hp.rs` | 同上。 |
| `update_map_collider_gizmo_lod` | `gameplay/map/debug.rs` | コライダーギズモのLOD制御。 |
| 近接コライダー走査の打ち切り | `gameplay/map/proximity.rs` | 衝突マップ配下でないメッシュを `MapColliderSourceProcessed` で処理済み化し、毎フレームの祖先走査＋名前小文字化を停止（2026-12-12）。 |
| ドラゴン回避レイの順序 | `gameplay/dragon/steering.rs` | ヒゲレイを中央→左右の順に変更。正面衝突時に左右2レイを節約（結果は同一）。 |

## 実行時パフォーマンス実測（2026-12-12、詳細は Documents/TEST.md）

release build / RTX 3060 Ti / i5-11400 / High画質・ポストプロセス全ON / InGame静止状態:

| 条件 | FPS | GPU | CPU | RAM |
|---|---|---|---|---|
| vsyncあり（通常） | 60（上限） | 約39.5% | 約1コア | 約1.1GB |
| vsyncなし（`KAKEN_NO_VSYNC=1`） | 122〜171 | 平均約74%（瞬間98%） | 2〜3コア | 約1.1GB |

→ 60FPS運用ではGPU・CPUとも余裕あり。高FPS化するならGPU描画負荷が先に限界。
計測用に `KAKEN_NO_VSYNC=1`（PresentMode::Immediate）と `KAKEN_ANIMATION_TEST=1`
（メニュー自動スキップ）を `main.rs`/既存機構で利用可能。

## 未計測・要計測項目

- [x] `cargo build --release` の正確な所要時間 → 旧: kaken本体のみ約19分、新: フルリビルド16m33s / 差分ビルド7m19s（2026-12-11実測）
- [x] 実機FPS → 上表（2026-12-12実測）。ドラゴン戦中・移動中・エフェクト多発時は未計測
- [ ] CPUプロファイル（`cargo flamegraph` 等）
- [ ] メモリ使用量 → プロセス約1.1GBは計測済み。長時間プレイでのリーク監視は未実施
- [ ] step_up / footsteps / ground_stick / map の個別レイキャスト回数（フレームあたり）

## ビルド時間短縮の検討メモ

- `bevy` のfeature見直しは効果が大きい可能性があるが、描画系（bevy_pbr, bevy_core_pipeline等）を削ると見た目が壊れるリスク大。現状維持を推奨。
- ~~LTO (`fat`) はリンク時間を大きく伸ばす~~ → **対応済み（2026-12-11）**: `lto="thin"` + `codegen-units=16` + `incremental=true` に変更し、差分ビルドを約19分→約7分に短縮。実行性能のA/B計測は未実施。
- `codegen-units` の増加はビルド高速化になるが同様に性能トレードオフ → 16に増加済み。
- 依存クレートの重複・不要featureの棚卸しは `cargo tree` / `cargo bloat` で要確認（未実施）。

## 追加の短縮策（2026-12-11 実施）

| 施策 | 内容 | 効果 |
|---|---|---|
| リンカ比較 | rust-lld vs MSVC link.exe を dev フルビルドで計測 → **lld 15m42s / link.exe 20m25s**。lld が約23%高速のため `linker = "rust-lld.exe"` を維持（`.cargo/config.toml`、5月から設定済みだった） | フルビルド約4分43秒短縮 |
| `inspector` feature opt-in化 | `default = []` に変更。bevy-inspector-egui/bevy_egui/bevy_dev_tools がデフォルトビルドから外れた。使うときは `--features inspector` | dev系ビルドの依存削減 |
| bevy audio 除外 | `bevy = { default-features = false, features = ["2d","3d","ui","exr","bevy_scene","jpeg"] }`。bevy_audio+vorbis系を除外し音声を bevy_kira_audio に一本化（`cargo tree -i bevy_audio` で消失確認） | bevy_audio 系クレート分のコンパイル削減 |
| sccache | `.cargo/config.toml` に `rustc-wrapper = "sccache"`。`cargo install sccache` 済み | キャッシュヒット率は現状約6%（プロファイル/リンカ変更で無効化されるため限定的）。`cargo clean` 後や check↔build 往復で効果 |

※ linker や feature を切り替えると依存全体が再コンパイルされる（fingerprint が変わるため）。計測は `Documents/TEST.md`「ビルド時間の計測記録」参照。
