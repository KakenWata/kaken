# リグレッションテスト記録

## 実行結果（2026-12-30）

- `cargo check`: エラー0、警告17件（全て既存・新規警告なし）
- `cargo test`: **243件全パス**（前回242 + 新規 `debris_fade_slides_fades_and_hides`）

## 今夜追加したテスト

| テスト | 検証内容 |
|---|---|
| `breakable::tests::debris_fade_slides_fades_and_hides` | 破片のスライド移動・専用マテリアル複製・アルファ→0・寿命終了時 Visibility::Hidden・共有マテリアルが不透明のまま残ること |

## 既存の関連テスト（再確認済み）

- `origin_glow`: スポーン/デスポーン/パーツ選択/ボーン名境界
- `parry_impact`: 法線→回転写像・リング生成→消滅
- `particles`: リングテクスチャ・デブリメッシュ・FxAssets構築
- `sound::settings`: dB変換のクランプ（parry_cue の +4dB は
  `.min(3.0)` でクリップ防止済み、dB変換自体は既存テストで担保）

## 実機検証

- `KAKEN_PARRY_CAPTURE=1` 全5技: `[SFX] parry_cue play` ×8回発火、
  `[OriginGlow] spawn` 全アクトで正しい部位、panic/vertex buffer
  エラー0件、動画5本正常エンコード

## 第2セッション追加分（2026-12-30）

| 変更 | 検証方法 | 結果 |
|---|---|---|
| コンボチェイン（behavior.rs） | `cargo test` + `KAKEN_COMBAT_SELFTEST=1` | 244件パス、チェイン7回発火、panic 0 |
| probe 10Hz間引き＋bounds早期return | `cargo test` + selftest FPS計測 | 244件パス、fps 63.8(dev-release) |
| Visibility::Inherited 追加×5箇所 | `cargo test` + `KAKEN_DEBUG_HIERARCHY=1` selftest | 244件パス、B0004 58→0件 |
| hierarchy_debug 診断システム | env無効時の通常実行 | 7 warnings維持、コスト実質ゼロ |
