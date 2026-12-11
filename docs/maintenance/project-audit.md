# プロジェクト全体監査

最終更新: 監査タスク 10 実施時
対象: COLD COLOSSEUM（Rust / Bevy 0.19 / TPSアクション）

## 完成度サマリ

| 領域 | 状態 | 備考 |
|---|---|---|
| コアゲームループ（InGame/Title/GameOver/GameClear） | ✅ 動作 | 状態遷移・ポーズ・リトライ実装済み |
| プレイヤー操作（移動/視点/ジャンプ/ダッシュ/ガード/回避/スキル） | ✅ 動作 | TPSカメラ・IK・足音・足滑り対策あり |
| 戦闘（通常攻撃3コンボ/ガード3段/パリィ/反射/ダメージ数字） | ✅ 動作 | ダメージ数字は今回修正 |
| 敵（ドラゴン1体・行動AI・ブレス弾・突進・尻尾・テレグラフ） | ⚠️ 要改善 | アニメーション0本でモーション不足 |
| マップ（GLBロード・コライダー生成・近接コライダー・地形回復） | ✅ 動作 | `mainMap.glb` がGit管理外 |
| 破壊可能物（木箱3個・破片物理） | ✅ 動作 | 接地問題は今回修正 |
| エレベーター（縦移動・誘導パーティクル・客待機） | ✅ 動作 | |
| HUD（HPバー・スキルクールダウン・FPS/位置/性能オーバーレイ・チュートリアル） | ✅ 動作 | |
| 設定（画質/音量/キーコンフィグ/感度/FOV・永続化） | ✅ 動作 | |
| オーディオ（BGM/SE/足音/戦闘音/環境音/ポーズBGMミュート） | ⚠️ 一部 | BGM仮素材、ポジショナル音は未使用の疑い |
| アニメーション（プレイヤー10クリップ） | ⚠️ 要改善 | 速度乖離・被弾/死亡モーションなし |
| 演出（ScreenShake/HitFlash/ヒットストップ/パリィ演出/パーティクル/SE） | ✅ 動作 | 個別ON/OFF設定5種あり |
| タイムアタック・コンボ表示・リザルト | ✅ 動作 | 計測・ベストタイム永続化・GameClearボタン完備 |
| テスト | ✅ 全件成功 | 106 passed / 0 failed |
| 警告 | ✅ ほぼ解消 | 残2件は意図的残置（ドラゴンenum） |

## 主要な構造

- `src/main.rs` / `src/lib.rs` 的なエントリ + `AppState`（StartMenu→Loading→InGame→GameOver/GameClear）
- `src/gameplay/` — ゲームロジック（ECS主体、avian3d物理）
  - `player/` — 移動・カメラ・攻撃・スキル・アニメーション・IK連携
  - `dragon/` — ボスAI・攻撃・アニメーション制御
  - `elevator/`, `map.rs`, `breakable.rs`, `scene.rs` — ステージ構成
  - `character/` + `combat.rs` — HP・チーム・ダメージ・クールダウン
- `src/menu/` — タイトル・HUD・設定・ポーズ・リザルト
- `assets/` — GLB・音声・フォント・テクスチャ

## 品質上の強み

- テストカバレッジが広い（106件、ECS Appを使った統合テスト含む）
- 定数による機能トグル文化（`FIXED_UPDATE_HZ`, `SHARED_GROUND_PROBE`, `SYNC_ANIMATION_SPEED_TO_MOVEMENT`, `SHOW_CONTROLS_TUTORIAL` 等）
- ポーズ時の物理・タイマー凍結が系統的に実装済み
- 未使用コードの棚卸しを実施し警告をほぼゼロ化

## 改善優先順位（監査タスクの優先度A〜Eに対応）

1. **A 安定性**: ✅ 完了 — テスト全成功（106件）・木箱接地修正・IKテスト修正
2. **B 品質**: ✅ 大部分完了 — 未使用コード整理済み、AGENTS.md作成
3. **C 機能**: ✅ ほぼ完了 — タイムアタック・ダメージ数字・ヒットストップ・コンボ表示・GameClear/リザルト実装済み
4. **D 演出/操作性**: 一部完了 — ポーズBGMミュート追加。アニメーション改善・ロックオン・オーディオ本実装は残
5. **E 整理**: 進行中 — `resume-progress.md` で進捗管理。レイキャスト計測・Git管理・ドキュメント統合は残

## ファイルサイズ（分割検討対象）

| ファイル | 行数 | 評価 |
|---|---|---|
| `src/gameplay/map/` | mod 50 + colliders 554 + proximity 175 + recovery 109 + debug 145 + tests 516 | 旧 `map.rs`(1482行) を責務別に分割済み（2026-12-11） |
| `src/menu/settings/persistence.rs` + `persistence/tests.rs` | 1089 + 217 | テストを分離済み。実装部は妥当なサイズ |
| `src/menu/settings/handlers/` | mod 52 + apply 265 + buttons 413 + sliders 97 + keys 102 + labels 169 + scroll 29 | 旧 `handlers.rs`(1085行) を責務別に分割済み |
| `src/menu/settings/panel/` | mod 117 + widgets 378 + tabs 404 + readme 142 | 旧 `panel.rs`(1005行) を責務別に分割済み |
| `src/gameplay/elevator/tests.rs` | 1014 | テストのみ |

過剰な細分化を避ける方針のため、現時点での強制分割は行わない。
