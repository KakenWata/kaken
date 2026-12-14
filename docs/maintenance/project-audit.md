# プロジェクト監査

対象: COLD COLOSSEUM（Rust / Bevy 0.19 / TPSアクション）

## 完成度

| 領域 | 状態 | 備考 |
|---|---|---|
| コアゲームループ | 動作 | StartMenu→Loading→InGame→GameOver/GameClear |
| プレイヤー操作 | 動作 | TPSカメラ・IK・足音・段差昇降 |
| 戦闘 | 動作 | 3コンボ・ガード3段・パリィ・ダメージ数値 |
| 敵（ドラゴン） | 要改善 | 行動AIはあるがGLBアニメ0本（プロシージャルで代用中） |
| マップ | 動作 | `mainMap.glb` はGit管理外 |
| 破壊可能物 | 動作 | 木箱3個・破片物理 |
| エレベーター | 動作 | 縦移動・ガイド粒子 |
| HUD | 動作 | HP・スキル・コンボ・ドラゴンHPバー |
| 設定 | 動作 | 画質/音量/キーコンフィグ・永続化 |
| オーディオ | 一部 | BGM仮素材、ポジショナル音は未使用 |
| アニメーション | 要改善 | 速度乖離・被弾/死亡モーションなし |
| 演出 | 動作 | ヒットストップ等、個別ON/OFFあり |
| タイムアタック・リザルト | 動作 | 計測・ベストタイム・評価 |
| テスト | 全件成功 | 139件 |

## 構造

- `src/main.rs` — エントリ、`AppState`（StartMenu→Loading→InGame→GameOver/GameClear）
- `src/gameplay/` — ゲームロジック（ECS主体、avian3d物理）
  - `player/` — 移動・カメラ・攻撃・スキル・アニメーション・IK
  - `dragon/` — ボスAI・攻撃・アニメーション
  - `elevator/`, `map/`, `breakable.rs`, `scene.rs` — ステージ構成
  - `character/` + `combat.rs` — HP・チーム・ダメージ
- `src/menu/` — タイトル・HUD・設定・ポーズ・リザルト
- `assets/` — GLB・音声・フォント・テクスチャ

## 強み

- テストが広い（139件、ECS Appを使った統合テスト含む）
- 機能トグル文化（`FIXED_UPDATE_HZ`, `SHARED_GROUND_PROBE`, `BATTLE_BGM` 等）
- ポーズ時の物理・タイマー凍結が系統的に入っている
- 未使用コードを棚卸しして警告をほぼゼロにしている

## ファイルサイズ

| ファイル | 行数 | 評価 |
|---|---|---|
| `src/gameplay/map/` | 計約1550 | 旧 `map.rs`(1482行) を責務別に分割済み |
| `src/menu/settings/persistence.rs` | 1089 | テストは分離済み |
| `src/menu/settings/handlers/` | 計約1130 | 旧 `handlers.rs`(1085行) を分割済み |
| `src/menu/settings/panel/` | 計約1040 | 旧 `panel.rs`(1005行) を分割済み |
| `src/gameplay/elevator/tests.rs` | 1014 | テストのみ |

凝集性を優先する方針なので、現時点での強制分割はしない。
