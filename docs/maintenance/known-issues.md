# 既知の問題・不具合

凡例: [ ] 未調査 / [ ] 調査済み / [ ] 修正予定 / [ ] 作業中 / [x] 修正済み / [!] 要判断・外部素材待ち

## 修正済み

### [x] IKテスト失敗 `player_visual_transform_compensates_armature_tilt_without_model_height_offset`
- 原因: `dab7b37 "fix home"` で `PLAYER_VISUAL_CENTER_OFFSET_Y = 0.484` が意図的に追加されたが、テストの原点一致アサーションが旧仕様のまま残っていた。
- 対応: テストを「意図的オフセットを除き原点が保存される」契約に合わせて修正。実装側のバグではなかった。
- 結果: `cargo test` 106 passed / 0 failed。

### [x] 破壊可能木箱が床から約0.5m浮いている
- 原因: マップ床の実高さは y=-8.805 だが、木箱は固定オフセットで y=-8.3 にスポーンしていた。GLBの非同期ロードのため `setup_game` 時点ではマップコライダーが存在せず、高さを直接参照できなかった。
- 対応: `src/gameplay/breakable.rs` に `snap_barrels_to_ground` システムを追加。`BarrelPieces.grounded` フラグで1回だけ、真下へのレイキャスト（`ray_debug::cast_ray` + `SpatialQueryFilter::from_excluded_entities`）で床へスナップ。
- 結果: 見た目・物理ともに床へ接地。

### [x] ダメージ数値が画面に表示されない
- 原因: `spawn_damage_number` が `Text2d` を `ワールド座標 × 40.0, z=100` にスポーンしていた。InGameにCamera2dは存在せず（HUD用Camera2dはUI専用）、実質画面外。
- 対応: `DamageNumber` をUI `Text` ノード化し、TPSカメラの `world_to_viewport` で毎フレーム投影。対象に追従・上昇・フェードアウト。`DamageNumberLayer` を遅延生成し、OnExit(InGame)で `cleanup_damage_numbers` が残存物を除去。
- 結果: 敵・プレイヤーへのヒットでダメージ数値が頭上に表示される。`damage` フィールドも中央揃え推定に接続済み。

## 未解決・要対応

### [!] ドラゴンのアニメーションが0本
- `assets/3d/dragon/animations/` ディレクトリ自体が存在しない。
- `dragon/animation.rs` は idle/telegraph/breath/charge/tail_sweep/recover/stagger の7クリップ規約だが、`dragon.glb` 自体にもアニメーションが1本もなく、BevyのglTFローダ仕様上 `AnimationPlayer` が付かない。
- 暫定対応済み: `dragon/procedural_animation.rs` がコード生成の `AnimationClip` 7本をボーンへ焼き、`AnimationTargetId`/`AnimatedBy`/`AnimationPlayer` を手動付与してループ/単発再生する（溜め→攻撃→戻りが読める動き）。実GLBが1本でも配置されると自動で無効化される。`DRAGON_PROCEDURAL_ANIMATION` でON/OFF可。
- 影響: ボスがモーション無しで滑る。発表物で最も目立つ欠陥。
- 対応: Mixamo/Blender等でのアニメーション制作が必要（外部素材待ち）。

### [!] プレイヤーモデルが素体
- `SiroinoSotai.glb`（`PLAYER_GLB = "3d/player/panime.glb"`）は頭部・衣装なし。
- 対応: 衣装モデルの用意が必要（外部素材待ち）。

### [!] walk/sprintクリップと実移動速度の乖離
- walk.glb ≈ 0.69m/s、sprint.glb ≈ 4.0m/s 相当だが、実移動は MOVE_SPEED=8.0 / DASH_SPEED=12.0。
- `SYNC_ANIMATION_SPEED_TO_MOVEMENT = true` で再生速度を実速度にスケールして誤魔化しているが、足の滑りが残る可能性。
- 対応: `constants.rs` の `SYNC_ANIMATION_SPEED_TO_MOVEMENT` を `false` にすると等速再生＋速度クランプに切替可能（検証用）。抜本的にはロコモーション素材の追加が必要。

### [ ] `mainMap.glb` がGit管理外
- `.gitignore` 対象。マップを変更した環境間で再現不可。
- 対応: Git LFS導入 or アセットリポジトリ分離を検討（サイズ・ライセンス確認が先）。

### [ ] レイキャスト負荷（未計測）
- `FIXED_UPDATE_HZ=50` で緩和済み。`SHARED_GROUND_PROBE=true` で1フレーム1回の共有プローブに集約済みだが、step_up/footsteps/ground_stick/mapの各システムが個別にレイを打つ経路が残る。
- 対応: 実機でのプロファイル計測が先（`docs/maintenance/performance.md` 参照）。

### [ ] BGMが仮素材
- `assets/sound/bgm.wav` のみ。DEV_PLANでも「現行bgm.wavで代用可」とリスク記載。本BGM未制作。

### [~] ドラゴン専用の咆哮・登場SEなし
- `assets/sound/dragon_roar.wav` を追加済みで、ドラゴン出現時・突進テレグラフ時・アイドル咆哮（7〜14秒間隔）で再生中。dragon_breath(4)/dragon_fire(2)/dragon_footstep(1) も既存。
- 残: 地鳴り・登場ファンファーレ等の専用SEは無し。

### [x] ポーズ時にBGMが鳴り続ける
- 対応: `GameSettings::bgm_pause_enabled`（デフォルトON、設定v14）＋ `sound/mod.rs` の `sync_bgm_pause` でポーズ中はBGM音量0。環境音(草原)はゲームワールドの音として継続する仕様。

### [!] ポジショナルオーディオ未使用（実装は要判断）
- `bevy_kira_audio 0.26` には `SpatialAudioPlugin`/`SpatialAudioEmitter`/`SpatialAudioReceiver`/`PlayingAudio::with_emitter` があり、ドラゴンSE(dragon_footstep/fire/breath)に適用可能。
- ただし `run_spatial_audio` は距離から **絶対dB(0〜-60)** を `set_decibels` で毎フレーム上書きするため、`with_volume` の sfx_volume 設定が spatial 音に効かなくなる。
- 音量設定を壊さない実装には kira 側の拡張か音量の別系統管理が必要。ドラゴン戦の聴感改善としては魅力的だが、UX回帰リスクがあるため要判断。

### [ ] 戦闘演出の残件
- ヒットストップ・パリィ演出・被弾フラッシュ・画面シェイク・パーティクルは実装済み＋個別ON/OFF設定あり（`fx_*` トグル5種）。
- 残: 被弾/死亡リアクションアニメーション（素材待ち）、コンボ倍率表示、ボス登場演出。

### [!] マップ以外のマテリアルが片面描画に戻った（要目視確認）
- `scene.rs::fix_map_materials` を「全 StandardMaterial 一括」から「`MapSceneRoot` 配下のみ」にスコープ化（GPU負荷削減のため）。
- 以前は全モデルが `cull_mode=None`（両面）だったため、**プレイヤー/ドラゴン/スカイドーム等のGLBで面の巻き順や法線が不正な場合、見た目が欠ける可能性がある**。通常のGLBは問題ないはずだが、実機でキャラやドラゴンが消える/暗くなる場合はこの変更が原因。対処は `DOUBLE_SIDED_MAP_MATERIALS` の適用範囲拡大。
