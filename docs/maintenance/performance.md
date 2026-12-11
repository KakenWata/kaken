# パフォーマンス記録

## ビルド

| 計測 | 値 | 備考 |
|---|---|---|
| `cargo test` | 約17-56s（debug test profile、環境依存） | 106 tests |
| `cargo check --all-targets` | 約7-8s（差分時） | フルは要再計測 |
| `cargo build --release` | **16m33s**（プロファイル変更後のフルリビルド：全依存込み） | 2026-12-11実測。`lto="thin"` + `codegen-units=16` + `incremental=true` に変更 |
| `cargo build --release`（2回目・main.rsのみtouch） | **7m19s** | 旧設定（fat LTO + cgu=1）ではソース1行変更でも約19分かかっていた → **約62%短縮** |

プロファイル設定（`Cargo.toml`）: dev は `[profile.dev] opt-level=1`＋依存はopt-level=3。release は `lto="thin"` / `codegen-units=16` / `incremental=true` / `panic="abort"`（旧: fat LTO + cgu=1）。実行性能は理論上数%低下する可能性があるが、体感差は未計測。気になる場合は `lto="fat"` に戻せば旧挙動（約19分/回）に戻る。

## 実行時パフォーマンス対策（実装済み）

| 対策 | 場所 | 内容 |
|---|---|---|
| `FIXED_UPDATE_HZ = 50` | `gameplay/mod.rs` | Bevyデフォルト64Hzから低下。物理サブステップとFixedUpdateのレイキャスト負荷を削減。 |
| `SHARED_GROUND_PROBE = true` | `gameplay/constants.rs` | IK・アニメーション・足音判定用の下向きレイを `ground_probe.rs` が1フレーム1回だけ飛ばして共有。 |
| `SYNC_ANIMATION_SPEED_TO_MOVEMENT = true` | `gameplay/constants.rs` | アニメ再生速度を実移動速度に同期（滑り対策）。 |
| `DOUBLE_SIDED_MAP_MATERIALS` | `gameplay/scene.rs` | マップ法線の不揃い対策。falseでフラグメント負荷減（面が欠ける可能性あり）。 |
| クールダウン表示の差分更新 | `menu/hud/skill.rs` | 変化がないフレームはText/Visibilityを書き換えない。 |
| HPバーの差分更新 | `menu/hud/hp.rs` | 同上。 |
| `update_map_collider_gizmo_lod` | `gameplay/map.rs` | コライダーギズモのLOD制御。 |

## 未計測・要計測項目

- [x] `cargo build --release` の正確な所要時間 → 旧: kaken本体のみ約19分、新: フルリビルド16m33s / 差分ビルド7m19s（2026-12-11実測）
- [ ] 実機FPS（ドラゴン戦・エレベーター移動中）
- [ ] CPUプロファイル（`cargo flamegraph` 等）
- [ ] メモリ使用量
- [ ] step_up / footsteps / ground_stick / map の個別レイキャスト回数（フレームあたり）

## ビルド時間短縮の検討メモ

- `bevy` のfeature見直しは効果が大きい可能性があるが、描画系（bevy_pbr, bevy_core_pipeline等）を削ると見た目が壊れるリスク大。現状維持を推奨。
- ~~LTO (`fat`) はリンク時間を大きく伸ばす~~ → **対応済み（2026-12-11）**: `lto="thin"` + `codegen-units=16` + `incremental=true` に変更し、差分ビルドを約19分→約7分に短縮。実行性能のA/B計測は未実施。
- `codegen-units` の増加はビルド高速化になるが同様に性能トレードオフ → 16に増加済み。
- 依存クレートの重複・不要featureの棚卸しは `cargo tree` / `cargo bloat` で要確認（未実施）。
