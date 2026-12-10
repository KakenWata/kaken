# パフォーマンス記録

## ビルド

| 計測 | 値 | 備考 |
|---|---|---|
| `cargo test` | 約17-56s（debug test profile、環境依存） | 106 tests |
| `cargo check --all-targets` | 約7-8s（差分時） | フルは要再計測 |
| `cargo build --release` | **18m49s / 19m18s**（kaken本体のみ、依存キャッシュ済み） | LTO fat + codegen-units=1。フル依存込み初回は22m13s。ソース1行変更でもLTO再リンクで約19分かかる |

プロファイル設定（`Cargo.toml`）: dev は `[profile.dev] opt-level` 最適化＋debuginfo、release は LTO。詳細は Cargo.toml 参照。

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

- [x] `cargo build --release` の正確な所要時間 → kaken本体のみ約19分（2026-12-11実測）
- [ ] 実機FPS（ドラゴン戦・エレベーター移動中）
- [ ] CPUプロファイル（`cargo flamegraph` 等）
- [ ] メモリ使用量
- [ ] step_up / footsteps / ground_stick / map の個別レイキャスト回数（フレームあたり）

## ビルド時間短縮の検討メモ

- `bevy` のfeature見直しは効果が大きい可能性があるが、描画系（bevy_pbr, bevy_core_pipeline等）を削ると見た目が壊れるリスク大。現状維持を推奨。
- LTO (`fat`) はリンク時間を大きく伸ばす。実行性能優先のため現状維持が無難。`lto = "thin"` への変更はビルド短縮になるが実行性能が数%落ちる可能性。要A/B計測。
- `codegen-units` の増加はビルド高速化になるが同様に性能トレードオフ。
- 依存クレートの重複・不要featureの棚卸しは `cargo tree` / `cargo bloat` で要確認（未実施）。
