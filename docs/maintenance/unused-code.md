# 未使用コード・警告の調査記録

`cargo check --all-targets` の警告は 17件 → 1件 に減らしてある。
残り1件はアニメーション実装予定で残しているドラゴン用enum（下記）。

## アセット整理（assets_quarantine/）

実行時に参照されないアセットを `assets_quarantine/` へ隔離した
（embed-assets で exe に全量埋め込まれるため assets/ 直下に残さない）。
主なもの: dragonFire.glb（実行時比較用に `assets/3d/dragon/` へ再配置）、
honoo_mesh.glb（honoo_layers.glb に置換）、SiroinoSotai.glb（panime.glb を使用）、
旧 sky EXR、未使用 HUD 画像
（hud/buttons 直下・settings_tab）、未使用 SE 3件、assets/my_icon.ico
（ルートの my_icon.ico を build.rs が使用）。
Mixamo FBX は実行時不要なため `tmp_anim/fbx_src/` へ移動。

## 削除したもの

| ファイル | 対象 | 対応 |
|---|---|---|
| `menu/start.rs` | 時計シャード散乱一式（`ClockFragment` 等とテスト3件） | Update未登録のデッドコード。削除 |
| `character/damage.rs` | `DamageDetectionArea`、`HitFlash.flash_color` | 未構築/未読。削除 |
| `character.rs` / `combat.rs` | guard/sprint/dodge の max_cooldown 系 | 代入のみで未読。削除 |
| `constants.rs` | `PLAYER_HEIGHT`, `player_ground_ray_origin` | 未参照。削除 |
| `components.rs` | `PauseBackButton`, `PauseSettingsRoot` | 未構築マーカー。削除 |
| `elevator/state.rs` / `mod.rs` | `ACTIVATION_RADIUS`、`ElevatorTransport` re-export | 未参照。削除 |
| `player/attack.rs` | `HomingSword.duration`, `SwordAttack.duration` | Timerが寿命管理。フィールド削除 |
| `player/input.rs` | `PlayerNetworkInput.skill` | 未読。フィールド削除 |
| `player/movement.rs` | `apply_network_input` | 呼び出し元ゼロ。削除 |
| `scene.rs` | `PlayerColliderInitialized.radius` | 未参照。フィールド削除 |
| `ik.rs` | `identify_foot_bones` の `pub` | private化 |
| `settings/components.rs` | `VolumeSliderFill` の中身 | ユニット構造体化 |

## 意図的に残している警告

### `DragonAct` の未構築バリアント
`dragon.rs` の `Idle`, `Telegraph`, `Stagger`, `Recover`

ドラゴンのアニメーションが未整備で行動として使われていない。
7クリップ規約に対応する予約バリアントなので、アニメーション実装時に使う。
`#[allow(dead_code)]` は付けない。

（`DragonBehaviorState::Stagger` の警告は現在出ていない）

## その他

- `src/` 内に TODO/FIXME/XXX/HACK コメントはない
- `DamageNumber.damage` は Text2d 時代の名残で、今は桁数からの中央揃え推定に使用
- `apply_network_input` は「ネットワーク入力」という名前だがシングルプレイ専用。
  `PlayerNetworkInput` はローカル入力のスナップショットとして残っている
