# テストのやり方と結果

## 実行方法

```powershell
cargo test                                          # 全部
cargo test gameplay::combat::tests                  # モジュールで絞る
cargo test gameplay::elevator::tests::elevator_completes_all_route_phases -- --exact
cargo test -- --nocapture                           # ログ付き
cargo test -- --list                                # テスト名一覧
```

単一バイナリクレートで、テストは各モジュール末尾の `#[cfg(test)] mod tests` に置く。

## 現在の結果

**179 passed / 0 failed**（2026-12-14 時点）

## ドラゴン戦のテスト

### ユニット・統合テスト

| テスト | 場所 | 見ているもの |
|---|---|---|
| `dragon_battle_on_flat_ground` | `dragon/attack.rs` | 平らな床＋物理ありのECSで実際のシステムを回し、ドラゴンが近づく・攻撃状態に入る・プレイヤーにダメージが入ることを確認 |
| `swoop_flies_up_lands_and_damages` | `dragon/attack.rs` | Swoop が弧を描いて飛び、着地で範囲ダメージが出ること |
| `dragon_steers_toward_player_over_flat_ground` | `dragon/steering.rs` | 床コライダー上でプレイヤー方向へ実際に移動すること |
| `ice_volley_shards_march_toward_the_target` | `fx/ice_volley.rs` | 氷片の着弾点が目標方向へ順に分散すること |
| `ice_volley_aims_at_a_dragon_inside_the_aim_cone` | `player/skill.rs` | 照準コーン内のドラゴンだけを狙うこと |
| `zone_damage_only_hits_the_locked_target` ほか | `character/damage.rs` | `only_target` / `ZoneFacing` の対象限定・正面コーン判定 |
| `sword_attack_hits_only_enemies_inside_the_front_arc` | `player/attack.rs` | 通常攻撃が正面の敵にだけ当たること |
| `target_marker_shows_only_when_the_dragon_is_aimed_at` | `player/target_marker.rs` | ターゲティングマーカーが照準時だけ出ること |
| `dragon_test_mode_places_player_near_the_dragon` | `scene.rs` | テストモードでエレベーター強制到着・プレイヤー転送が効くこと |

### 実機で遊べるテストモード

```powershell
$env:KAKEN_DRAGON_TEST = "1"     # または "player"
cargo run --release
```

`(0, 0, -2000)` に専用アリーナ（80×80m の床＋高さ8mの壁）を生成し、
エレベーターをスキップしてドラゴンをスポーン、プレイヤーを足元から10mの位置へ転送する。
カメラ・移動・剣・スキル・ガードは通常通り使える。

## ウィンドウを使った確認（自動テスト外）

```powershell
$env:KAKEN_COMBAT_SELFTEST = "1"; cargo run       # ボス撃破ルート
$env:KAKEN_COMBAT_SELFTEST = "player"; cargo run  # プレイヤー敗北ルート
Remove-Item Env:KAKEN_COMBAT_SELFTEST -ErrorAction SilentlyContinue
```

## デバッグ用の環境変数

| 変数 | 効果 |
|---|---|
| `KAKEN_DRAGON_TEST` | ドラゴン戦テストモード（専用アリーナ） |
| `KAKEN_DRAGON_FEET_OFFSET` | ドラゴンの足元オフセット上書き（既定 0.05） |
| `KAKEN_COMBAT_SELFTEST` | ボス撃破/敗北ルートのセルフテスト |
| `KAKEN_DEBUG_MOVE` / `KAKEN_DEBUG_STEP_UP` | 移動・段差のデバッグログ |
| `KAKEN_ANIMATION_TEST` | アニメーションテストモード（メニュー自動スキップ） |
| `KAKEN_WALK_BOB_TEST` / `KAKEN_WALK_BOB_DIRECTION` | 歩行ボブ計測 |
| `KAKEN_NO_VSYNC` | PresentMode::Immediate（FPS計測用） |
| `KAKEN_FPS_LOG` | `[Perf] fps=` をログ出力 |
| `KAKEN_DRAGON_CAPTURE` / `KAKEN_DRAGON_CAPTURE_BREATH_ONLY` | ドラゴン行動動画キャプチャ（ブレスのみ可） |
| `KAKEN_PARRY_CAPTURE` / `KAKEN_ATTACK_CAPTURE` / `KAKEN_CAPTURE` | パリィ/攻撃/画面・移動キャプチャ |
| `KAKEN_CAPTURE_TAG` | キャプチャ出力名に付ける識別子（`dragon_<tag>_<技名>.mp4`） |
| `KAKEN_FLAME_METHOD` | ドラゴン炎方式を起動時に上書き（0-7 または方式名。比較キャプチャ用） |
| `KAKEN_FX_PARTICLES` / `KAKEN_FX_PARRY` | ヒットパーティクル／パリィ演出を起動時に上書き（1/0。検証キャプチャ用） |

炎方式の比較動画は `tools/capture_flame_comparison.ps1` で全8方式を
一括撮影できる（出力: `captures/dragon_flame_<方式>_breath.mp4`）。

## ビルド時間の計測記録

2026-12-11 計測。dev プロファイルのフルビルド。

| リンカ | 時間 | 備考 |
|---|---|---|
| rust-lld（`.cargo/config.toml`） | 15m42s | 採用 |
| MSVC link.exe | 20m25s | 約23%遅い |

差分ビルド（kaken本体のみ）は lld で約15〜35秒。

プロファイルは3系統ある（`Cargo.toml` 参照）:

| プロファイル | 用途 | 設定 | 目安 |
|---|---|---|---|
| `dev` | `cargo run` / `cargo test` | opt-level=1、依存は3 | 最速コンパイル |
| `dev-release` | `dev.ps1` | release継承 + LTO無し + cgu=256 + opt-level=2 | 差分1〜2分 |
| `release` | `cargo build --release` | thin LTO + cgu=16 + incremental | 差分約7分 |
| `maxperf` | `release.ps1` | fat LTO + cgu=1 | 約17〜19分 |

`dev.ps1` の使い方:

```powershell
.\dev.ps1                    # dev-release でビルドして起動
.\dev.ps1 -DragonTest        # ドラゴン戦テストモード
.\dev.ps1 -BuildOnly         # ビルドのみ
.\dev.ps1 -Dev               # dev プロファイルで起動
.\dev.ps1 -Release           # ビルド確認後にリリースまで自動
```

## 実行時パフォーマンス実測（2026-12-12）

`cargo build --release` で計測。`KAKEN_ANIMATION_TEST=1` でメニューをスキップして
InGameへ自動遷移。計測地点はスポーン直後の静止状態（ドラゴン未出現の可能性あり。
ドラゴン戦・エレベーター移動中・パーティクル多発時は未計測）。

環境: Windows 11 / i5-11400 / RTX 3060 Ti 8GB / RAM 31.8GB
設定: graphics_quality=High、bloom/SSAO/DoF/モーションブラー等すべてON

### vsyncあり（通常プレイ）

| 指標 | 値 |
|---|---|
| FPS | 60（モニタ上限） |
| GPU | 約39.5% |
| VRAM | wgpu確保 515MiB |
| CPU | 約1コア分 |
| RAM | プロセス約1.12GB |

### vsyncなし（`KAKEN_NO_VSYNC=1`）

| 指標 | 値 |
|---|---|
| FPS | 122 / 162 / 171 |
| GPU | 平均約74%（瞬間98%） |
| CPU | 2〜3コア分 |

60FPSキャップならGPU・CPUとも余裕がある。高FPS化するならGPU描画負荷が先に限界になる。
削減候補は `DOUBLE_SIDED_MAP_MATERIALS`、シャドウカスケード、ポストプロセスの既定値。

### 再計測（最適化後）

最適化適用後は dev/release 両ビルドで約60.0fpsに頭打ち。
`PresentMode::Immediate` がこの環境（リモート/間接ディスプレイ経由の可能性）で
効いていないと思われ、前回の122〜171fpsは環境要因の差。ローカルモニタ直結での再計測が必要。

計測スクリプトは `perf_measure.py` / `perf_measure2.py`（リポジトリ直下）。

## 補足

- `cargo test` は dev プロファイルでビルドされる
- テストは Bevy `App` をヘッドレスで起動する統合テストを含む
- `inspector` feature はデフォルト無効。使うときは `--features inspector`
- bevy は `default-features=false`。音声は bevy_kira_audio（wav/mp3/ogg）に一本化
- `.cargo/config.toml` の `rustc-wrapper = "sccache"` で依存コンパイルをキャッシュ（他環境は `.cargo/config.toml.example` をコピーし、`SCCACHE_CACHE_SIZE=30G` 設定を推奨。手順は `docs/maintenance/performance.md`）
