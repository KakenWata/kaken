# 画面の色味と Blender の色味の違い — 考察・課題調査

ドラゴンのブレス炎（`炎.blend` → `honoo_layers.glb` + `FlameMaterial`）を
Blender の見た目に近づける過程で判明した、Blender と Bevy 0.19 の
色再現パイプラインの差異と課題のまとめ。

## 1. パイプラインの対応関係

| 段階 | Blender | Bevy 0.19 |
|---|---|---|
| シーン照明 | Eevee/Cycles のライト・ワールド | `bevy_pbr` クラスタードライト＋環境光 |
| マテリアル発光 | Emission シェーダー × Strength | `emissive_factor` × `emissive_strength`（KHR_materials_emissive_strength） |
| 色ランプ | ColorRamp ノード（0..1 入力） | カスタムシェーダー内の手続きランプ |
| View Transform | AgX / Filmic | `Tonemapping::AgX`（`BLENDER_AGX_TONEMAPPING = true`） |
| 最終出力 | sRGB ディスプレイ変換 | Bevy の出力変換（tonemap 後に sRGB） |

## 2. 判明した主な差異

### 2.1 トーンマッピングによるハイライトの無彩色化
- Blender で Emission Strength 6.0 の炎は、AgX のハイライトロールオフで
  「白っぽい橙」に見える。
- Bevy 側も AgX を使うが、`emissiveFactor` をそのまま輝度として扱うため、
  同じ strength でも**より早く白飛び**する（linear → AgX の入力レンジ差）。
- 対策として `dragonFire.glb` の Emission Strength を 6.0 → 2.0 に下げた
  経緯あり（現在は honoo_layers + シェーダー方式に移行済み）。

### 2.2 glTF はパーティクルシステムをエクスポートしない
- `炎.blend` の炎の実体は Icosphere の **パーティクルシステム**
  （1000個・寿命50f・`honoo` コレクションのクアッド5種をランダム配置）。
- glTF にはパーティクル・Force Field・Displace モディファイアの
  動的評価が含まれないため、GLB 単体では「見た目が全く違う」状態になる。
- 対策: `honoo_layers.glb`（Displace 適用済みの静的プレーン4枚）＋
  `FlameMaterial` シェーダーで近似し、火の粉は `bevy_hanabi` で補完。

### 2.3 カラーパンプの生値が極端に暗い
- `honoo_ramp.json` の実測値は linear で 0.0003〜0.0363 と非常に暗い
  （Blender 上では Emission×強度と合成されて見えていた）。
- そのまま gain 1.0 で使うと真っ黒、逆に白飛びするよう持ち上げると
  色相が失われる。
- 対策: ピーク値 0.0363 で**色相比を保ったまま正規化**し、
  `ramp_gain`（現在 1.5）で明るさだけを別途制御する方式を採用
  （`flame.rs::normalized_ramp_stops`）。

### 2.4 sRGB / Linear の取り違えリスク
- Blender の ColorRamp 値・画像テクスチャは **scene linear** 基準。
- Bevy の `LinearRgba` uniform は linear のままシェーダーへ渡るため
  換算不要だが、`Color::srgb` で指定する HUD/UI 色とは基準が違う点に注意。
- PNG テクスチャは sRGB としてデコードされるため、
  `flame_noise.png` のようなデータ用テクスチャは
  色情報ではなく**輝度のみ**を使う設計にして誤差を排除した。

### 2.5 発光の「明るさ」と「色」の分離
- Blender は Emission Color（色）× Strength（明るさ）が分離している。
- Bevy の `FlameMaterial` でも `ramp_gain`（明るさ）と
  正規化ストップ色（色相）を分離して保持している。
  今後色調整する際は **gain を触らず色相ストップだけを調整する** のが安全。

## 3. 現在の既知の課題

| 課題 | 状態 | 備考 |
|---|---|---|
| AgX での炎の実際の見え方が Blender EEVEE と完全一致しない | 未解決 | レンダラー差（EEVEE のブルーム/光漏れ vs Bevy のポストエフェクト） |
| `honoo.png`（炎.blend が参照するテクスチャ）がリポジトリに無い | 未解決 | `assets/fx/flame.png` や `flame_noise.png` で代用中。本物のテクスチャ入手で改善余地 |
| パーティクルの「個々の炎クアッド」のバラつき | 近似 | hanabi の火の粉＋4プレーンの重なりで代替。1枚1枚の形状差は再現不可 |
| Displace の動的変形 | 近似 | 頂点シェーダーで `(noise-0.5)*amp` の静的うねりのみ。Blender のフレーム毎変位とは位相が違う |
| Bloom との相性 | 未検証 | `ramp_gain` を上げると Bloom で滲みすぎる可能性。要目視確認 |
| 環境光・霧の色との馴染み | 未検証 | ステージの空気感（曇り/晴れ）で炎の見え方が変わる |

## 4. 調査・検証で使った手法

- **Blender 側の数値採取**: `bpy` で `炎.blend` のパーティクル設定・
  マテリアルの Emission/ColorRamp をダンプ（`tmp_firecheck/` の
  Python スクリプト群）。
- **glTF 構造の確認**: GLB の JSON チャンクをパースして
  メッシュ/ノード/属性（POSITION/NORMAL/TEXCOORD_0）を列挙。
- **画面キャプチャの定量比較**: `KAKEN_DRAGON_CAPTURE=1` で連番 PNG を
  出力し、PIL+NumPy で「暖色ピクセル数」「輝度分布」「ブロック平均色」を
  フレーム毎に計測。炎の発色が暗赤〜深紅（avg rgb ~ (100,30,30) 系）に
  収まっていることを確認。
- **方式別ブレス動画の撮影**: Dev設定で炎表現方式を選び、
  `KAKEN_DRAGON_TEST=1`、`KAKEN_DRAGON_CAPTURE=1`、
  `KAKEN_DRAGON_CAPTURE_BREATH_ONLY=1` を指定して起動する。
  出力先は `captures/dragon_breath.mp4` で共通のため、次の方式を撮る前に
  方式名を付けて退避する。
- **レンダリングエラーの切り分け**: `bevy_render` のログに
  naga/WGSL のコンパイルエラーが出ないこと、`[Flame] materials ready`
  ログでアセットロード完了を確認。

## 5. 今後の改善候補

1. `honoo.png` の入手・再現（Blender のテクスチャがあれば
   プレーンのディテールが一段上がる）。
2. `ramp_gain` / `shape` パラメータの A/B 比較キャプチャを取り、
   Blender EEVEE レンダー（`tmp_firecheck/blend_f80.png` 等）と
   平均輝度・色相を定量的に比較するツールを作る。
3. 必要なら `Tonemapping::BlenderFilmic` への切替を検討
   （`BLENDER_AGX_TONEMAPPING` と同じ const トグル方式で）。
4. パーティクル感をさらに上げるなら、honoo_layers の各プレーンに
   微小な回転ドリフトをシェーダーで掛ける（現在は UV スクロールのみ）。
