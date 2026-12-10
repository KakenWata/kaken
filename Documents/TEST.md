# テストのやり方と結果

最終更新: 2026-12-10（`cargo test` 実測）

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

## 現在の結果（2026-12-10 実行）

**104 passed / 4 failed / 0 ignored**（3.01s）

### 失敗しているテスト（既知・今回の変更と無関係）

| テスト | 場所 | 症状 |
|---|---|---|
| `menu::start::tests::hand_targets_are_exact_and_rotate_clockwise_with_a_full_turn` | `src/menu/start.rs:986` | 期待 `[0.0,45.0,85.0]` に対し実際 `[31.5,59.0,88.0]` — 時計メニューの針ターゲット計算がずれている |
| `menu::start::tests::clock_mesh_splits_into_randomized_triangle_shards` | `src/menu/start.rs:965` | `Option::unwrap()` on `None` — 時計メッシュ分割が想定外 |
| `menu::start::tests::clock_fragments_reverse_to_their_original_positions_without_hiding_numbers` | `src/menu/start.rs` | システム内パニック（時計破片アニメーション） |
| `gameplay::ik::tests::player_visual_transform_compensates_armature_tilt_without_model_height_offset` | `src/gameplay/ik.rs:434` | `original_origin.distance(corrected_origin) < 0.0001` 不成立 — IK視覚ルート補正の原点ずれ |

いずれも**発表物のゲーム動作には影響しない既知の失敗**。時計メニュー系3件はタイトル画面の内部ロジック、ik系1件は過去に削除された視覚ルート補正の名残テスト。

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
- 失敗4件は発表前に直すか「既知の失敗」として記録するか要判断（フェーズ3の整理対象）
