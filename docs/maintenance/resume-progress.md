# 作業再開メモ

このファイルは中断時の再開地点として使う。
再開時はまず `git status` / `git log` を確認すること。

## 現在の状態（2026-12-14 追記）

- テスト 179件全パス、`cargo check` 警告は意図的残置の `DragonAct` バリアント1件のみ
- 炎ブラストは `honoo_layers.glb`（炎.blend の4枚板）＋ `flame.wgsl` の
  カスタムマテリアルで再構成。hanabi の火の粉は `flame_ember` で控えめに併用
- 未使用アセットは `assets_quarantine/` に隔離済み（dragonFire.glb,
  honoo_mesh.glb, SiroinoSotai.glb, 旧sky EXR, 未使用HUD画像, 未使用SE 等）
- Mixamo FBX ソースは `tmp_anim/fbx_src/` へ移動（`convert_all.py` 更新済み）
- リザルト画面は mp4 再生→黒帯フェード（1.4s）で結果パネルを公開
- スキルアイコン: 使用可能時はスキル色の円ゲージ層のみ alpha パルス発光、
  クールダウン中は暗い円オーバーレイ＋全体減光＋秒数はグレー表示
  （`menu/hud/skill.rs`）
- 道しるべ: クエスト誘導は `QUEST_GUIDE_ENABLED=false` で停止
  （エレベーター誘導のみ残す）。リボン高さは地面+0.9mのオフセットに修正済み
- ドラゴン: 接近4.5→7.0/周回2.4→3.0/離脱3.2→4.0、速度と高度に緩やかな変動、
  ブレスの技選択重みを引き上げ（behavior.rs / steering.rs）
- 炎ブラスト: honoo_layers.glb の水平プレーンを -90°回転して垂直化
  （横から見ると紙切れだった問題を修正）、シェーダーに高温核・
  ノイズ主導アルファ・ディスプレースメント強化を追加
- 剣振り: UpperArm_R/LowerArm_R へ PostUpdate(AnimationSystems後)で
  追加回転デルタを適用する腕振りを追加（attack.rs）
- デバッグ表示は `DebugColumn` で右上縦積み。日時デバッグは設定の
  `datetime_debug` トグル（persistence RON バージョン更新済み）

## 現在の状態（2026-12-14）

- v1.3.16 リリース済み（maxperf、GitHub Actions で zip 配布）
- テスト 139件全パス
- ドラゴン戦テストモードあり（`KAKEN_DRAGON_TEST=1` で専用アリーナへ）
- `dev.ps1` で高速ビルド＆起動、`-Release` でリリースまで自動化

## 進行中・未コミットになりがちなもの

- `mainMap.glb` はGit管理外。変更してもコミットされないので配布方法に注意
- `settings.ron` / `settings.dat` / `best_time.txt` はマシン固有のランタイムファイル
- `tmp_anim/` はFBX→GLB変換の作業場。FBXソースは `tmp_anim/fbx_src/`、
  変換済みGLBは `assets/3d/player/animations/converted/`

## 作業時の約束事

- 新機能・新演出は `GameSettings` トグル＋設定UI＋persistence のセットで追加する。
  設定フォーマットを変えたら `FORMAT_VERSION` を上げてバージョンゲート付きで読む
- 新しいゲームロジックsystemは `pause_menu.open` の早期returnを忘れない
- ヒットストップ中は `Time<Virtual>` が止まるので delta_secs≈0 になる（仕様）
- ドラゴンenum警告2件は意図的残置。`#[allow]` を付けない
- `cargo check` で警告が増えていないか確認してから `cargo test`

## ドラゴン戦で今やっていること

- GLBアニメ0本のため `procedural_animation.rs` でコード生成アニメを代用中。
  実GLBが1本でも `assets/3d/dragon/animations/` に置かれると自動で切り替わる
- 足元オフセットは `DRAGON_FEET_OFFSET = 0.05`。
  浮き/埋まりが気になったら `KAKEN_DRAGON_FEET_OFFSET` で実行時に調整できる
- 専用アリーナは `(0, 0, -2000)`。床・壁のサイズは `scene.rs` の
  `DRAGON_TEST_ARENA_*` 定数
- ターゲティングは照準コーン ±20°（`HOMING_SWORD_TARGET_MAX_ANGLE`）
- スキルBの氷片は `3d/crystal/crystal.glb` を縮小して飛ばしている
  （`ice_volley.rs` の `GLB_*_SHARD_SCALE`）

## 残っている大きめの課題

1. ドラゴン・プレイヤーの本アニメーション（外部素材待ち）
2. プレイヤー衣装（外部素材待ち）
3. walk/sprint の速度乖離（ロコモーション素材待ち）
4. BGM本実装（`bgm.wav`/`gameBGM.mp3` は仮素材）
5. `mainMap.glb` のGit管理方針（チーム判断）
6. レイキャスト負荷の実測
7. ポジショナルオーディオ（要設計判断）
