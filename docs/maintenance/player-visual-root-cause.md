# プレイヤーキャラクター見た目不整合の根本原因分析と恒久対策

作成日: 2026-02-22 / 対象: `assets/3d/player/animations/converted/*.glb`, `src/gameplay/ik.rs`

## 1. 症状

- キャラクターがわずかに浮いて見える（時々）
- 不自然な傾き・向きの残留
- 見た目の動きとゲームプレイ移動が同期しない
- Mixamo の変位と実移動量の不一致（再生速度を上げると不自然になる）
- 一部の補正が他の状態を悪化させる

## 2. 調査方法（実測エビデンス）

GLB をバイナリ解析し、全20クリップの `Armature` ノードの animation channel を抽出・統計した（`tmp_anim/normalize_armature_tracks.py` および調査用スクリプト群）。

### 2.1 Armature トラックの有無

| カテゴリ | クリップ |
|---|---|
| Armature トラック**あり** (12本) | attack_heavy, attack_impact, attack_jump, attack_slash1/3/4/5, attack_slide, attack_spin, jog_diagonal, run_treadmill, side_step |
| Armature トラック**なし** (8本) | idle, walk, sprint, sprint_left, jump, roll, guard, cast |

### 2.2 Armature translation の実測範囲（変換前）

- `attack_jump`: Z -0.198 → **2.141**（約2.3m の前方リュージ）
- `attack_slide`: Z → **2.394**
- `attack_spin`: Z → **1.538**、rotation Y成分 -0.987〜0.990（約360°のスピン）
- `attack_slash4`: Z → 0.725、`attack_slash3`: Z → 0.443
- `jog_diagonal`: X/Z で約1m ドリフト、`side_step`: X → -0.687
- `run_treadmill`: 小振動のみ（インプレース用途）

### 2.3 Armature rotation の入口姿勢がクリップ毎に不一致

各クリップの rotation トラック先頭フレーム値を比較したところ、`panime.glb` のバインド姿勢 `(0.162, -0.117, -0.020, 0.980)` に対し、`attack_impact` は `(0.065, 0.402, -0.006, 0.913)` と大きく異なる**固定オフセット**を保持していた。これは FBX→GLB 変換時にソースリグの Armature バインド姿勢が正規化されなかったことを示す。

### 2.4 Hips トラックは全クリップで静的

全クリップで Hips の translation/rotation/scale は n=2 キーフレームの定数（rotation=identity, scale=1）。つまり**ルートモーションは全て Armature ノードに焼き込まれている**。

## 3. 根本原因

### RC1: アセット側の不整合（傾きの直接原因）

Bevy のアニメーションシステムは、あるクリップがアニメーションしないプロパティの値を**リセットしない**。そのため:

1. Armature トラックを持つクリップ（attack_* 等）再生中は Armature にクリップ固有の姿勢オフセット＋ルートモーションが書き込まれる
2. トラックを持たないクリップ（idle/walk 等）へ遷移すると、**最後に書き込まれた Armature 姿勢が残留**する
3. idle 中も前クリップの傾き・位置ズレが見え続ける → 「わずかな傾き」「浮き」の正体

### RC2: ランタイム補正の対症療法化

`stabilize_player_armature_vertical_motion`（`ik.rs`）は XZ を常時固定（これは正しい: 水平方向はゲームプレイ側が管理）していたが、rotation/scale の扱いが問題だった:

- rotation を**無条件固定**すると attack_spin/jump/slide の意図した回転モーションまで消える（前回の修正で混入した副作用）
- 「攻撃中だけ Y を解放」という条件分岐は、どのクリップが Armature を実際にアニメーションするかという**データ側の事実を見ていない**経験則だった

### RC3: 浮遊の3層補正

- `PLAYER_VISUAL_CENTER_OFFSET_Y = 0.484`（スポーン時の静的オフセット）
- `initialize_player_collider` の `float_offset`（メッシュバウンドを**その時の任意ポーズ**で一度だけ計測）
- `FootContactOffset` の毎フレーム足裏補正（デッドゾーン・最大0.25m・両足共有時のみ）

`idle.glb` の再焼き付けで Hips 高さが 0.7396→0.730 に変化したため、静的オフセットが陳腐化し、初期化時計測もポーズ依存で不正確になり得た。静的値・一回計測・毎フレーム補正の3層が互いに異なる基準で較正されていた。

### RC4: 変位の二重管理

アニメーションクリップには最大2.4mのベイク済み前進があるが、XZ固定で無効化され、代わりに `apply_root_motion` のプロシージャルパルス（`lunge_distance` 0.3〜0.75m）が変位を供給している。`attack.rs:140` のコメント「アーマチュアのルートモーションで既に大きく前進するクリップは見た目側が動くので小さくする」は**XZ固定導入前の前提**であり、現在は成立していない。クリップの足運びと実移動の対応が取れず、フットスライド・変位の不一致として知覚される。

## 4. 実施した恒久対策

### 4.1 アセット正規化（根本原因の除去）

`tmp_anim/normalize_armature_tracks.py` を作成し、全 converted GLB の Armature トラックを**バイナリレベルでインプレース書き換え**（GLB構造・長さ不変、git差分はバイナリのみ）:

- **translation**: X/Z をバインド値に固定（インプレース化）、Y は `bind.y + (track.y - track.y[0])` でクリップ内変動のみ保持
- **rotation**: `q'(k) = B_bind ⊗ inv(q(0)) ⊗ q(k)` で**入口姿勢を全クリップでバインドに統一**。スピン等の回転モーション自体は保持
- **scale**: 全キーフレームを (1,1,1) に固定

正規化後の実測: 全クリップの Armature translation X/Z がバインド一定、rotation 先頭フレームが全て `(0.162,-0.117,-0.020,0.980)` に一致。attack_impact の異常オフセットは除去され、attack_spin の ±0.99 yaw スピンは保持されている。

### 4.2 ランタイム補正の最小化（`ik.rs`）

`stabilize_player_armature_vertical_motion` を以下の不変条件のみに整理:

| 成分 | 非攻撃時 | 攻撃時 |
|---|---|---|
| translation X/Z | バインド固定（ゲームプレイが水平移動を管理） | 同左 |
| translation Y | バインド高固定 | クリップ追従（構え・踏み込み） |
| rotation | バインド固定（姿勢残留を防止） | クリップ追従（スピン等を再生） |
| scale | 常に 1.0 | 同左 |

rotation の解放条件を「攻撃中のみ」とした根拠: 正規化後、Armature rotation を持つ非攻撃クリップは run_treadmill/jog_diagonal/side_step のみで、前二者は実質未使用または微小な揺れであり、攻撃クリップのスピン再生を優先する。全クリップが入口=バインドに揃ったため、攻撃終了→idle 遷移時の残留も解消される。

### 4.3 検証

- `cargo check --all-targets`: クリーン（意図的な `DragonAct` 警告のみ）
- `cargo test --locked`: **204件全通過**
- GLB 再解析で正規化結果を実測確認済み

## 5. 残存リスクと今後の検証項目

1. **浮遊の完全解消は要実機確認**: 3層のY補正は残置（既存機能の保護）。`initialize_player_collider` の一回計測が任意ポーズで行われる問題は残るが、`FootContactOffset` が定常状態を補正する設計。`KAKEN_CAPTURE=1` または `show_ik_debug` で実際の見た目を確認されたい。
2. **run_treadmill の微小な揺れ**: 非攻撃時は rotation がバインド固定のため、クリップ内の微小なリーンが抑制される（知覚困難なレベル）。気になる場合はアクティブアニメーション種別を参照する拡張が必要。
3. **lunge_distance の再調整**: XZインプレース化により変位はプロシージャルパルスが唯一の供給源。攻撃の踏み込み距離感が弱い場合は `attack.rs` の `lunge_distance` を実機で再調整すること（アセット側の焼き込み変位は既に除去済みで二重適用の心配はない）。
4. **今後の新規クリップ追加時**: `convert_all.py` で変換した GLB は本スクリプトで正規化すること。`tmp_anim/` の変換パイプラインに本スクリプトの呼び出しを組み込むことを推奨。
5. **`panime.glb` 内蔵アニメーション**: `Armature|mixamo.com|Layer0`（183ch）が同梱されているが、ゲームは個別GLBの `Animation(0)` のみを使用しており未使用。残置で問題ないが、混乱防止のため将来的に除去検討。

## 6. なぜ以前の修正が失敗したか

- **オフセットの追加・微調整**:症状の層（表示Y）だけを触り、アセット側の姿勢不整合（RC1）に到達しなかった
- **再生速度の変更**:変位の不一致（RC4）を時間軸で誤魔化そうとしたが、原因は空間軸の二重管理
- **無条件の回転固定**:対症療法が攻撃モーションを破壊し「他を悪化させる補正」になった
- 今回の対策は**データ側の不変条件（全クリップ入口=バインド、XZ=インプレース）をアセットに埋め込み**、ランタイムは最小限の安全網のみにした。これにより個別クリップへの例外的補正が不要になった。
