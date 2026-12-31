# コード監査メモ（2026-12-30 自律監査）

## 監査範囲と結果

### サウンド系（PDCA-1 で詳細監査済み）
- `sound/assets.rs` `load_sounds`: Startup で全ハンドルを一括ロード。
  `parry_cue` のパス・ファイル実体・デコード経路（kira/symphonia）に問題なし。
- `sound/playback.rs`: 全SEが `Res<Audio>` + `sfx_volume_decibels()` の
  同一経路。`play_parry_cue` は stage-1 グリントで毎テレグラフ発火を
  実機ログで確認済み。
- **発見**: テレグラフSEは他SEと同じ音量では戦闘音に埋もれる
  → `PARRY_CUE_EXTRA_GAIN_DB` で個別ブーストを導入。

### 破壊可能物（PDCA-2）
- `breakable.rs` はテストゼロだった → `BarrelDebrisFade` の
  フェード系に統合テストを追加（243件目）。
- GLTF 依存の `initialize_barrel_pieces`/`detect_breakable_hits` は
  実機確認が前提。フェードロジック自体は検証済み。

### ポーズ対応（PDCA-3）
- `origin_glow`, `parry_impact`, `DelayedEffect`, `breakable` の
  全 tick 系システムが `PauseMenuState.open` 早期 return 済み。
  規約適合、変更不要。

### ECS 階層（新規発見・未解決）
- 実行ログに `warning[B0004]` が1ラン12件出る:
  「Entity X with ChildOf has a parent Y without Children」。
- `ChildOf` は Bevy 0.19 で関係フックにより `Children` を自動維持する
  はずだが、不整合が残っている箇所がある。
- 発生例: プレイヤースポーン直後（970v1→971v1=player）、
  戦闘中（2662v5/2648v7/1949v7→2639v7）。世代番号 v5/v7 から
  Entity 再利用の可能性もあり、**dangling ChildOf → 誤親付け or
  despawn 時の子リーク**のリスクがある。
- 推定原因: `ChildOf` 挿入時に親 entity がまだ world に存在しない
  コマンド順序（同一フラッシュ内で子の insert が親 spawn より先に
  apply されるケース）か、GLTF/scene 系の既知挙動。
- **対応見送り理由**: 再現 entity の特定にデバッグ名表示や
  詳細プロファイルが必要で、盲目的な修正は既存の剣装着・
  頭部アタッチ・デブリ追従を壊すリスクが高い。
  → IMPROVEMENT_BACKLOG に P2 として記録。

### パフォーマンス
- `update_attack_origin_glows`: `collect_descendants` でドラゴン
  子孫のみにスコープ済み、`named_transform_query` は entity 個別
  get()（全件走査ではない）。1フレーム数百 get() 程度で問題なし。
- `update_telegraph_markers`: `excluded: Vec<Entity>` を毎フレーム
  確保するが要素2個、影響軽微。
- `tick_barrel_debris_fade`: 初回のみ子孫走査、以降は線形。
- 既存計測（performance.md）: 60fps で GPU 39.5% / CPU 1コアと余裕あり。
