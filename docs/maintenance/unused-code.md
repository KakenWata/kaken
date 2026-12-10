# 未使用コード・警告 調査記録

最終更新: 2026-02（監査タスク 10-5）

`cargo check --all-targets` の警告は **17件 → 2件** に削減済み。
残る2件は意図的に残したドラゴン用 enum バリアント（下記参照）。

凡例: [x] 修正済み / [!] 意図的残置・要判断

## 修正済み（削除）

| ファイル | 対象 | 状況 | 影響 | 対応 |
|---|---|---|---|---|
| `src/menu/start.rs` | 時計シャード散乱一式（`ClockFragment`/`ClockMeshShard`/`ClockBreakAnimation`/`ClockRoot`/`split_clock_mesh`/`initialize_clock_fragments`/`animate_clock_fragments`/関連定数/テスト3件） | Update未登録の完全なデッドコード | なし（実行経路なし） | [x] 削除 |
| `src/menu/start.rs` | `hand_targets_are_exact_and_rotate_clockwise_with_a_full_turn` テスト | 旧仕様の期待値で失敗 | なし | [x] 削除（ユーザー指示） |
| `src/gameplay/character/damage.rs` | `DamageDetectionArea` | 一度も構築されないComponent | なし | [x] 削除 |
| `src/gameplay/character/damage.rs` | `HitFlash.flash_color` | 格納のみで未読（スケールパルスのみ実装） | なし | [x] フィールド削除 |
| `src/gameplay/character.rs` | `guard_max_cooldown`/`sprint_max_cooldown`/`dodge_max_cooldown` | 代入のみで未読（クールダウンはリテラル値で設定） | なし | [x] フィールド削除 |
| `src/gameplay/combat.rs` | `GUARD_MAX_COOLDOWN`/`SPRINT_MAX_COOLDOWN`/`DODGE_MAX_COOLDOWN` | 上記フィールド削除で参照ゼロに | なし | [x] 定数削除 |
| `src/gameplay/character.rs` | `pub use` の上記3定数 | 同上 | なし | [x] re-export削除 |
| `src/gameplay/constants.rs` | `PLAYER_HEIGHT`, `player_ground_ray_origin` | 未参照 | なし | [x] 削除（`player_ground_ray_origin_with_height` が後継） |
| `src/gameplay/components.rs` | `PauseBackButton`, `PauseSettingsRoot` | 未構築のマーカー | なし | [x] 削除 |
| `src/gameplay/elevator/state.rs` | `ACTIVATION_RADIUS` | 未参照定数 | なし | [x] 削除 |
| `src/gameplay/elevator/mod.rs` | `ElevatorTransport` の pub use | tests/controlは `state::*` 経由で参照 | なし | [x] re-export削除 |
| `src/gameplay/player/attack.rs` | `HomingSword.duration`, `SwordAttack.duration` | Timerが寿命管理、フィールド未読 | なし | [x] フィールド削除 |
| `src/gameplay/player/input.rs` | `PlayerNetworkInput.skill` | 構築されるが未読（スキル入力は別系統） | なし | [x] フィールド削除 |
| `src/gameplay/player/movement.rs` | `apply_network_input` | 呼び出し元ゼロの公開ラッパー（内部版 `apply_network_input_with_delta` が実働） | なし | [x] 削除 |
| `src/gameplay/scene.rs` | `PlayerColliderInitialized.radius` | `half_height` のみ参照 | なし | [x] フィールド削除 |
| `src/gameplay/ik.rs` | `identify_foot_bones` の `pub` | private型を引数に取るため `private_interfaces` 警告 | なし | [x] private化 |
| `src/gameplay/elevator/tests.rs` | 未使用ループ変数 `frame` | `for _ in` に変更 | なし | [x] 修正 |
| `src/menu/settings/components.rs` | `VolumeSliderFill(pub VolumeSliderTarget)` | `Has<>` 判定のみで中身未読 | なし | [x] ユニット構造体化 |

## 残存警告（意図的残置）

### `DragonAct` の未構築バリアント [!]
- `src/gameplay/dragon.rs:42-48`: `Idle`, `Telegraph`, `Stagger`, `Recover`
- 状況: ドラゴンのアニメーションクリップが未整備のため、行動ステートマシン上これらの行動は未使用。
- 判断: 7クリップ規約（idle/telegraph/breath/charge/tail_sweep/recover/stagger）に対応する設計上の予約バリアント。アニメーション追加時に使う予定のため削除しない。
- 推奨対応: ドラゴンアニメーション実装時に自然解消。急ぐなら `#[allow(dead_code)]` を付ける。

### `DragonBehaviorState::Stagger` [!]
- `src/gameplay/dragon.rs:115`
- 状況: 同上。のけぞり行動が未実装。
- 推奨対応: 同上。

## その他の調査結果

- **TODO/FIXME/XXX/HACK**: `src/` 内にコメントなし（0件）。
- **コメントアウトされた旧コード**: 大規模なものは確認されず。`//` 行コメントは仕様説明が主体。
- **`DamageNumber.damage` フィールド**: dead_code警告の原因は「Text2dの文字列をスポーン時に確定していたためフィールド未読」。今回 UI テキスト方式に作り替え、`damage` は桁数からの中央揃え推定に使用するよう接続済み（表示自体が壊れていた問題も同時に修正 → `known-issues.md` 参照）。
- **`apply_network_input`**: 「ネットワーク入力」という名前だがシングルプレイ専用。`PlayerNetworkInput` はローカル入力のスナップショットとして残置。
