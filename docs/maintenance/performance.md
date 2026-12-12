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

## 実行時最適化（フレーム時間）

計測結果（`Documents/TEST.md` 実測節）: 60FPS 運用では GPU 約40%・CPU 約1コアで余裕あり。vsync 解除時は GPU が主犯（平均74%・瞬間98%）で FPS 120〜170。

### 実施済み

| 対策 | 内容 | 効果 |
|---|---|---|
| マップコライダー走査打ち切り | `map/proximity.rs` — マップ配下でないメッシュは処理済みマーカーで二度と走査しない | 毎フレームの祖先チェーン走査（String確保含む）を排除 |
| ドラゴン回避レイ順序 | `dragon/steering.rs` — ヒゲレイを中央→左右の順にし、中央ヒットで早期return | 阻害フレームのレイキャスト 最大4本→1本 |
| 共有グラウンドプローブ | `ground_probe.rs` — IK/アニメ/足音/着地で1レイ共有（`SHARED_GROUND_PROBE`） | レイキャスト本数を集約 |
| アニメーションホストキャッシュ | `dragon/animation.rs` / `player/animation.rs` — AnimationPlayer を持つ子孫Entityを Local<HashMap> にキャッシュ。従来はボーン数十〜100の子孫ツリーを毎フレーム `collect_descendants` + `Query::get_mut` で舐めていた | 毎フレーム約100〜200回のクエリルックアップ→1〜2回。リグ未ロード時のみ再スキャン |
| エレベーターガイド粒子のインプレース化 | `elevator/guide.rs` — 従来は毎フレーム最大48個の粒子を全て despawn→respawn（エンティティチャーン＋各粒子レイキャスト）。既存粒子を再利用し増減分のみ生成/破棄、Transform は値が変わる時だけ書き込み | 毎フレーム最大48回の spawn/despawn を解消（エンティティ確保・アーキタイプ移動・コマンドフラッシュの削減） |
| 変化なしTransform書き込みの抑制 | `ik.rs`（アーマチュア高さ固定）、`dragon/presentation.rs`（プレースホルダスケール・正面追従）、`player/movement.rs`（move_and_slide結果・Position同期）— 同じ値を書き込むと change detection が立ちボーン配下へ GlobalTransform 伝播が毎フレーム走っていた | 静止時の約60〜100エンティティ分の伝播コストを削減 |
| ドラゴン攻撃クエリ巻き上げ | `dragon/attack.rs` — `update_dragon_attacks` が攻撃エンティティごとに `dragon_query.single()` していたのをループ外へ | 微細 |
| マップマテリアルの両面描画スコープ化 | `scene.rs::fix_map_materials` — 旧実装は OnEnter で**全** StandardMaterial の `cull_mode=None` にしていた（プレイヤー/ドラゴン/エフェクト含む全モデルがバックフェースカリング無効）。`MapSceneRoot` 配下のマテリアルのみに限定し、完了後は `MapMaterialsFixed` で早期return | マップ以外の全モデルでバックフェースカリング復活 → フラグメント負荷削減（GPUバウンド環境で効果大） |

### パーティクル品質向上（`fx/particles.rs`）

- 火花・炎・衝撃波・パリィリングを `AlphaMode::Add`（加算合成）に変更 → 発光感が大幅向上。砂埃・着地リングは `Blend` 維持
- `RoundModifier` で板ポリの角を丸め（roundness 0.85〜1.0）→ ハードな四角い粒が解消
- 粒子数を約1.5倍に増量（hit 22→34/26→38、skill 48→72、breath 40→60、各capacityも拡大）

### 残課題・未検証

- **`KAKEN_NO_VSYNC=1` が現環境で60fpsに頭打ち**（2026-12-12再計測、dev/release両方）。前回は122〜171fpsが出ていたため、テアリング非対応の間接ディスプレイ/リモートセッション経由でvsyncフォールバックしている可能性。ローカルモニタでの再計測が必要。`KAKEN_FPS_LOG=1` で `[Perf] fps=` をログ出力可能
- `fix_map_materials` のスコープ化により、**マップ以外のモデル（プレイヤー/ドラゴン/スカイドーム）で面が欠ける場合はそのモデルの法線/巻き順に問題がある**。その場合は `DOUBLE_SIDED_MAP_MATERIALS` の適用範囲を見直すか、該当モデルのみ両面化する対応が必要（known-issues.md 記載済み）
- ドラゴンステアリングの FixedUpdate 移行は未実施（移動特性が変わるため要検証）
- 実機での FPS/見た目の再計測は `perf_measure.py` で可能
