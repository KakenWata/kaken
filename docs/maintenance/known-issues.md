# 既知の問題・不具合

## 修正済み

### IKテスト失敗
`player_visual_transform_compensates_armature_tilt_without_model_height_offset`

`PLAYER_VISUAL_CENTER_OFFSET_Y = 0.484` が意図的に入ったのに、テスト側が
旧仕様（原点一致）のまま残っていた。テストを現仕様に合わせて修正済み。

### 木箱が床から約0.5m浮いていた

床の実高さは y=-8.805 なのに、木箱は固定オフセットで y=-8.3 にスポーンしていた。
`breakable.rs` に `snap_barrels_to_ground` を追加し、真下へのレイキャストで
床へスナップするようにした。

### ダメージ数値が表示されなかった

`Text2d` をワールド座標にスポーンしていたが、InGameにCamera2dがなく画面外だった。
UI Textノード化して `world_to_viewport` で毎フレーム投影する方式に変更済み。

### ドラゴンが浮いていた／床をすり抜けていた

- GLBのメッシュ最下部は原点と同じ高さなのに `DRAGON_FEET_OFFSET = 9.5` で
  約9.5m空中に浮いていた → `0.05` に修正（`KAKEN_DRAGON_FEET_OFFSET` で上書き可）
- テストアリーナの床コライダーは `Collider::cuboid` に全長ではなく半分の値を
  渡していて、当たり判定が見た目より小さく1m下にあった → 修正済み

### 空振りでコンボが増えていた

クリック時点で `combo_step` を進めていたのを、実際に `apply_zone_damage` が
ヒットした時だけ進むように変更。空振りではHUDも最大コンボ記録も増えない。

## 未解決・要対応

### ドラゴンのアニメーションGLBが0本

`assets/3d/dragon/animations/` にGLBが1本もない。
`dragon/procedural_animation.rs` がコード生成の `AnimationClip` 7本を
ボーンへ焼いて代用している（`DRAGON_PROCEDURAL_ANIMATION` でON/OFF可）。
実GLBが1本でも置かれると自動で無効化される。
本物のアニメーションが来るまでの繋ぎ。

### プレイヤーモデルが素体

頭部・衣装なし。衣装モデル待ち。

### walk/sprintクリップと実移動速度の乖離

walk.glb ≈ 0.69m/s、sprint.glb ≈ 4.0m/s だが実移動は 8.0/12.0。
`SYNC_ANIMATION_SPEED_TO_MOVEMENT` で再生速度を実速度に合わせて誤魔化している。
抜本的にはロコモーション素材の追加が必要。

### `mainMap.glb` がGit管理外

`.gitignore` 対象。マップを変更した環境間で再現できない。
LFS導入か別管理か、チームで決める必要がある。

### レイキャスト負荷（未計測）

`SHARED_GROUND_PROBE` で1フレーム1回に集約済みだが、step_up/footsteps/
ground_stick/map に個別レイが残る。実機プロファイル計測が先。

### BGMが仮素材

`bgm.wav` は仮。戦闘中は `gameBGM.mp3` に切り替わるようにはなった
（`BATTLE_BGM` トグル、`sound/mod.rs` の `sync_battle_bgm`）。

### ポジショナルオーディオ未使用

bevy_kira_audio の spatial は音量を距離ベースの絶対dBで毎フレーム上書きするため、
使うと `sfx_volume` 設定が効かなくなる。実装するなら kira 拡張か
音量系の再設計が必要。UX回帰リスクがあるので要判断。

### 闘技場の中央の地面が少し低い

`bugs.md` から移動。マップ側の凹み。見た目の問題で当たり判定には影響なし（未検証）。

### タルを破壊するとパニックする（要再現確認）

`bugs.md` から移動。bevy_hanabi で `Vertex buffer layout not present` の
パニックが出た記録がある。破片エフェクト周りの可能性。
その後のエフェクト改修で解消しているかもしれないが未検証。

### 戦闘演出の残件

ヒットストップ・パリィ演出・被弾フラッシュ・画面シェイク・パーティクルは実装済み。
被弾/死亡リアクションアニメーションは素材待ち。

### マップ以外のマテリアルが片面描画に戻った（要目視確認）

`fix_map_materials` を `MapSceneRoot` 配下のみにスコープ化した。
プレイヤー/ドラゴン/スカイドーム等で面が欠ける場合は法線か巻き順の問題。
`DOUBLE_SIDED_MAP_MATERIALS` の適用範囲を見直す。
