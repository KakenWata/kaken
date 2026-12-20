# ドラゴン ブレス炎エフェクト再構築 調査・比較・実装計画

`炎.blend`（Blender 5.0 / EEVEE）の見た目を Bevy 0.19 環境で再現するための調査記録。
対象は `src/gameplay/fx/flame.rs` + `assets/shaders/flame.wgsl` + `assets/3d/dragon/honoo_layers.glb` の現行実装。

---

## 1. `.blend` の実態（Blender 5.0 で実測）

`tmp_firecheck/inspect_particles.py` / `inspect2.py` / `inspect3.py` で全パラメータを採取。

### パーティクルシステム（Icosphere に付与）

| 項目 | 値 |
|---|---|
| 発生源 | Icosphere（直径約2m）の **VOLUME** 内ランダム |
| count | 1000（フレーム1–250で放出） |
| lifetime | 50フレーム ≒ **2.08秒**（24fps） |
| lifetime_random | 0（全個体ほぼ同寿命） |
| particle_size | **1.97**（コレクションインスタンスのスケール倍率） |
| render_type | COLLECTION → `honoo`（平面〜平面.004 の5種、うち平面は頂点0で実質4種） |
| 回転 | `rotation_mode=NOR` + `angular_velocity_mode=VELOCITY` + `use_dynamic_rotation` → **速度方向へ自動配向しタンブリング** |
| physics | NEWTON、drag/brownian = 0 |

### フォースフィールド

- `Wind`（WIND型）: strength=50, flow=1.0, falloff=SPHERE, 回転 [-1.861, -1.358, 1.71]
- → 炎カードが生まれてから死ぬまで**絶えず風で流される**のが「生きた炎」の主因

### マテリアル（`マテリアル`）

ノードグラフ:

```
画像テクスチャ(炎=honoo.png) ─Color→ ミックスシェーダ.Factor
レイヤーウェイト.Facing ─→ カラーランプ.Factor ─→ カラーランプ.Color ─→ 放射.Color
透過BSDF ───────────────────────────────→ ミックスシェーダ(下位)
放射(Strength=6.0) ──────────────────────→ ミックスシェーダ(上位)
```

- **アルファ = honoo.png の輝度**（テクスチャが炎のシルエット/むらを決める）
- **発光色 = フレネル（Layer Weight Facing）で駆動される3ストップ・ランプ**
  - pos 0.159: (0.0201, 0.0028, 0.0030) 暗赤
  - pos 0.286: (0.0363, 0.0062, 0.0064) 深紅ピーク
  - pos 1.000: (0.0118, 0.0003, 0.0047) 赤紫
- Emission Strength = **6.0** → 実効HDR ≈ ランプ色 × 6（ピークで R≈0.22）

### 炎クアッド（honoo コレクション）

- 平面.001〜.004: 1m×1m クアッド、Displace モディファイア（strength=1.0, NORMAL方向）で歪み、Z方向サイズ約0.35m
- パーティクルサイズ1.97倍 → **実効 約2m の炎カード**が同時に最大 ~200枚（1000個÷寿命/発生期間比）重なる

### 重要な欠落

- **`honoo.png` は blend にパックも実ファイルも無い**（`//honoo.png` = `C:\Rust\kaken\honoo.png` を参照するが存在しない）。
  Blender 上で見えていた炎の「むら・シルエット」はこのテクスチャ由来であり、**我々は入手不可能**。現行の `flame_noise.png` による代替が現状の上限。

---

## 2. 現行実装の分析

### 構成

- `honoo_layers.glb`: 平面.001〜.004 を1シーンとしてエクスポート（Displace適用済み・マテリアル剥がし済み）
- `spawn_flame_blast_visual`: ブラストごとに `WorldAssetRoot` でGLBシーンを1個スポーン
- `apply_flame_materials`: 展開された4枚の Mesh3d 子孫に `FlameMaterial` を順に割当
- `flame.wgsl`: 2系統スクロールノイズ + フレネル + 正規化3ストップランプ + 頂点ディスプレース
- `spawn_flame_embers`: hanabi で火の粉を少量追加

### `.blend` との差分（＝見た目が弱い理由）

| # | 差分 | 影響 |
|---|---|---|
| 1 | **個体のライフサイクルが無い**。GLBの4枚が「1ブラスト=1塊」として同時に出て同時に消える | blendでは各カードがバラバラに生まれ・育ち・消える。「燃え盛り」の時間的な濃淡が出ない |
| 2 | **枚数が4枚のみ**。blendは同時 ~200枚 | 密度が桁違いに薄い。炎の「塊感」「重なりの濃淡」が出ない |
| 3 | **速度方向への自動配向が無い**。垂直化した固定4枚 | ブレスの進行方向に対して板が正対しない。斜めから見ると紙切れに見える場面が残る |
| 4 | **タンブリング（回転）が無い** | カードが回転しないので炎らしい「ゆらぎ」がシェーダーのUVスクロールだけに依存 |
| 5 | **Wind相当の移流が無い** | カード自体が流されない。頂点ディスプレースは微小（0.14）なので形の変化が乏しい |
| 6 | **色が暗赤系のみ**。正規化ランプはブレンドの暗いランプを gain=1.5 で持ち上げたもの | 高温核（橙〜白黄）が無く、blend より「くすんだ赤」に寄る。ブレンド自体も暗めだが Emission×6 の HDR で AgX が持ち上げていた可能性 |
| 7 | **honoo.png 欠落** | テクスチャ由来のシルエットの複雑さは原理的に再現不可（要: 代替テクスチャ or プロシージャル強化） |

**結論**: 現行実装は「4枚の静的カードをシェーダーで揺らす」近似であり、blendの本質である
**「多数のカードが個別に生まれ・流され・回転し・消える」粒子構造を再現していない**。これが最大のギャップ。

---

## 3. 代替アプローチの比較

| 案 | 概要 | 視覚忠実度 | GPU負荷 | メモリ/アセット | 実装複雑度 |
|---|---|---|---|---|---|
| **A. Flipbook（スプライトシート）** | BlenderでEevee連続レンダ→コマ割りシート化→UVアニメ | ◎ シルエットは最も忠実 | 低（板ポリ1枚/パーティクル） | △ シート数枚で数MB。`bevy_embedded_assets` で exe 肥大化 | 中（レンダ→シート化→UVシステム） |
| **B. パックドテクスチャ + WGSL再計算** | 密度/温度/煙をRGBにパックしたテクスチャ群をサンプルし、Blackbody/ColorRampをシェーダーで再計算 | ○ 形状・発色の自由度高い | 中（テクスチャ帯域） | ○ 1〜2枚で数百KB〜1MB | 中〜高（テクスチャ生成パイプライン要） |
| **C. Alembic (.abc) / USD ベイク** | blendのパーティクルをAlembic等で全フレーム焼き付け→GLBまたはVAT（頂点アニメテクスチャ）に変換して再生 | ◎ 動きはblendそのもの（変換精度依存） | △〜○（GLBノード数 or VATシェーダー負荷） | △〜✕（フレーム数×個体数で肥大化しやすい） | ✕〜△（変換パイプライン構築が重い） |
| **D. OpenVDBスライス → ボリュームレイマーチ** | VDB焼き付け→スライステクスチャ→raymarchシェーダー | ◎ 理論上最高 | ✕✕ 重い（フルスクリーンraymarch） | ✕✕ VDBデータ巨大・embed非現実的 | ✕✕ 非常に高い |
| **E. ハイブリッド: 炎カード・パーティクルシステム** | honoo系メッシュを「カード」として専用スポナーで大量スポーン。個別寿命・速度配向・タンブリング・Wind相当の移流・成長/フェードを実装。hanabi火の粉は残す | ◎ blendの構造を直接再現。テクスチャ欠落分のみ近似 | ○ 中程度（カード~60-100枚×シンプルシェーダー） | ◎ メッシュ・マテリアル共用でほぼ増えない | 中（スポーン+シェーダー改修） |
| **F. 現行4枚の漸進改善** | 枚数増・位相分散・ランプに高温核追加・スクロール強化 | △ 構造的限界あり | 低 | ◎ | 低 |

### 各案の補足

- **A (Flipbook)**: 「blendでレンダした炎そのもの」を再生できる最も確実な方法だが、
  (a) カメラ固定のため**回転・視点変化に弱い**（ブレスは3D空間を飛ぶ）、
  (b) シートを embedded assets に入れると exe が肥大化、
  (c) blendのパーティクルをそのままレンダするには結局ベイクが必要。
  「とにかくblendの1フレーム目の見た目」なら有効だが、動きの再現性はEに劣る。
- **B (パックドテクスチャ)**: 物理ベースの発色（温度→黒体放射）は美しいが、
  テクスチャを「正しく」作るには結局何らかのシミュレーション/ベイクが必要。
  honoo.png が無い現状では、我々がプロシージャルに焼くしかなく、**手間の割にEのシェーダー拡張で代替可能**。
- **C (Alembic/ベイク系)**: blendのパーティクルをそのまま「焼く」発想。
  **BevyにAlembic/USDローダーは存在しない**ため、.abcを直接読むことはできず、必ず何らかの形式へ変換する。
  現実的な経路は2つ:
  - **C-1. パーティクル→オブジェクト化→GLBベイク**: `tmp_firecheck/bake_fire_particles.py` で実績あり
    （炎板288ノード×100フレームのTRSアニメを1本のGLBアニメにマージ、約0.6MB）。
    AnimationPlayerでそのまま再生でき、**動きの忠実度は最高**。
    ただしブラストごとにGLBを再生する形になるため、(a) カメラワークに固定された「1セットの動き」しかない
    （発射方向・タイミングに追従しない）、(b) 数百ノードのTransformアニメはシーングラフ負荷が大きい、
    (c) 発生位置がGLB原点固定でドラゴン口元へ追従させる工夫が必要。
    なおこの方式は既に一度試して `dragonFire.glb` として実装→見た目の調整難しさから honoo_layers+シェーダー方式へ移行した経緯がある。
  - **C-2. VAT（Vertex Animation Texture）**: 頂点位置をテクスチャにベイクし、頂点シェーダーで復元する手法。
    ノード数を増やさず高忠実度を出せるが、ベイクツール自体を自作する必要があり実装コストは最大級。
  - Alembic(.abc)そのものは中間フォーマットとしての価値はあるが、Bevyで読むには結局GLB/VATへの変換が必要で、
    **「.abcを経由する必然性は薄い**（Blenderから直接GLBベイクできる）。USD/usdzも同様にローダー不在。
- **D (OpenVDB)**: 品質は最高だが、このゲームのスケール（TPS・1回のブラスト・60fps目標）には完全なオーバースペック。
  データサイズ・実装・デバッグコストすべて非現実的。**却下**。
- **E (ハイブリッド)**: blendの「コレクションインスタンス＋パーティクトルライフサイクル＋Wind」を
  Bevy/ECSで直接再現する案。**構造的に最も忠実**で、既存の honoo_layers.glb・FlameMaterial を部品として再利用できる。
  C-1（GLBベイク）で「見た目の正解データ」は既に作れるため、Eのシェーダー・パラメータ調整の**比較対象（ground truth）として併用価値が高い**。
- **F**: Eが難しい場合の保険。ランプに高温核を足す等の小改善はEと併用可。

---

## 4. 推奨案: **E（ハイブリッド炎カード・パーティクルシステム）**

### 理由

1. **blendの本質は「多数の独立カードの集団運動」**。シェーダー改良（E）では構造的に届かない
2. honoo_layers.glb・FlameMaterial・flame.wgsl を**そのままカードの見た目として再利用**でき、新規アセットほぼ不要
3. カード数を ~60-100 に抑えれば GPU負荷は許容範囲。メッシュ・マテリアル共用でメモリ増も微小
4. ライフサイクル（出現→成長→流される→フェード）を実装すれば「燃え盛り→衰え」の時間変化が出る
5. カードごとに位相・回転・スケールをずらせば honoo.png 不在の弱点を「多数のバリエーション」で補える

### 具体的な見た目の作り方

- **カード形状**: honoo_layers.glb の4メッシュを「1枚のカードセット」として流用。
  ただし現行は4枚が1つの相対Transformで固まっているので、**個別カード用に4種の単体メッシュGLBを別途エクスポート**するか、
  スポーン時に子メッシュを個別Transformでばら撒く。
- **スポーン**: ブラスト発生時、発射口（ドラゴン口元）から放物線状にカードを継続放出
  （blendの volume emit + lifetime 2.1s に相当。例: 0.8秒間で60枚、各寿命1.5〜2.5sランダム）
- **運動**: 初速=ブレス方向+拡散、減速ドラッグ、**Wind相当の低周波ノイズ移流**（頂点シェーダー or Transform更新）、
  **速度方向への自動配向**（`Transform::look_at` 相当）＋タンブリング（ageに応じた回転）
- **見た目**: FlameMaterial をカードごとに位相違いで適用。
  実装上は **8〜16種のマテリアルバリアントをプール**して割当（BevyのMaterialはAssetなので複製コスト小）
  または頂点カラー/UV2にseedを書き込んでシェーダーで位相化（より軽量・後述）
- **色**: 3ストップ暗赤ランプに**高温核（白黄）を加えた4〜5ストップ**へ拡張。
  `heat = noise + age減衰` で「生まれたて=白熱→育つ=深紅→消える=暗赤→透明」の温度勾配を表現
  （blendのフレネル駆動ランプの考え方を、温度プロキシで拡張）
- **フェード**: 寿命終盤30%で alpha を smoothstep で落とす（blendのパーティクル消滅に相当）
- **hanabi火の粉**: 既存 `spawn_flame_embers` は残す（火の粉の「散らばり」はblendの粒子には無いが、視覚的な補完として有効）

### embed-assets 観点

- honoo_layers.glb（現行 ~0.6MB級）+ flame_noise.png を再利用 → **アセット増はほぼゼロ**
- カード用に単体メッシュを切り出す場合も同程度。シート系テクスチャを増やさないので exe 肥大化なし

---

## 5. 実装計画

### Phase 1: 炎カード・スポナ（中核）

1. `honoo_layers.glb` から4種の単体炎カードメッシュを抽出して `honoo_card.glb`（4メッシュのみ）を再エクスポート。
   または既存GLBの子メッシュを個別Transformでスポーンする形に `apply_flame_materials` を改修
2. `src/gameplay/fx/flame.rs` に `FlameCard` コンポーネント追加:
   `age`, `lifetime`, `seed`, `velocity`, `angular_velocity`, `base_scale`, `spawn_origin`
3. `spawn_flame_blast_visual` を改修:
   - 従来の「GLBルート1個スポーン」→「ブラストにつき **N枚（例60枚）のカードを時間差スポーン**」へ
   - スポーンパターン: 発射口から放物線 + 拡散角、各カードにランダムな lifetime/scale/seed
   - `FlameEmitter` 的な状態を持たせ、ブラスト継続時間（~0.8s）にわたり放出
4. `update_flame_cards` システム（Update登録・ポーズ対応・`Without` disjoint注意）:
   - age進行 → 移動（初速+ドラッグ+Windノイズ）→ 速度方向配向 → タンブリング回転
   - lifetime終端で despawn、終盤でフェード

### Phase 2: シェーダー強化（見た目）

5. `flame.wgsl` 拡張:
   - `params` に `age01`（0→1の経過率）と `seed` を追加（頂点カラーor UV2 or material variantで注入）
   - `heat = clamp(noise*0.7 + (1-age01)*0.5, 0,1)` で温度プロキシ
   - ランプを **5ストップ**へ: 白熱核(1,0.95,0.8) → 橙(1,0.5,0.1) → 深紅(0.8,0.1,0.05) → 暗赤(0.3,0.03,0.03) → 赤紫(0.15,0.02,0.08)
   - alpha: `noise_alpha * smoothstep(1.0, 0.7, age01)`（終盤フェード）
   - 頂点ディスプレースを age 連動で増幅（育つほど揺らぐ）
6. `FlameMaterial` に `age`/`seed` 注入口を追加（`params` Vec4拡張 or 別uniform）

### Phase 3: 調整・検証

7. 定数化: `FLAME_CARD_COUNT`, `FLAME_CARD_LIFETIME_RANGE`, `FLAME_CARD_SCALE_RANGE`, `FLAME_WIND_STRENGTH` 等を `constants.rs` へ。`FLAME_SYSTEM_VERSION` 的な const bool で新旧切替可能に
8. `cargo check` / `cargo test`（炎関連テスト更新）
9. `dev.ps1 -DragonTest` or ドラゴンキャプチャで `captures/dragon_breath.mp4` 再生成 → 見た目確認
10. ドキュメント更新（`docs/maintenance/known-issues.md`, `docs/color-research.md` へ結果追記）

### リスク・留意点

- **カード数とパフォーマンス**: 60-100枚×シンプルシェーダーなら問題ないはずだが、ドラゴン戦は他パーティクルも多い。`FLAME_CARD_COUNT` で調整可能に
- **B0001 クエリ競合**: 新規システム追加時は `Without` disjoint を必ず付ける
- **ポーズ対応**: `update_flame_cards` はポーズ中早期return
- **honoo.png 不在**: シルエットの複雑さはプロシージャルノイズ+多数カードで補う。物足りなければ将来的に Blender でノイズテクスチャを焼いて差し替え
- **比較対象としてのGLBベイク（案C-1）**: `bake_fire_particles.py` で「blendそのままの動き」のGLBは既に生成可能。
  Eの見た目が物足りない場合の退避案として、ベイクGLBを横で再生して比較検証に使える（`dragonFire.glb` として実績あり）
- **既存 `honoo_layers.glb` との関係**: Phase 1で単体カード化するなら honoo_layers.glb は不要になる可能性。まずは「既存GLBの子メッシュを個別スポーン」で試し、ダメなら単体GLBを切り出す

---

## 6. 参考: 採取した blend パラメータ一覧

```
ParticleSystem (Icosphere):
  count=1000, frame_start=1, frame_end=250, lifetime=50f(2.08s), lifetime_random=0
  emit_from=VOLUME, use_emit_random=true, normal_factor=1.0
  particle_size=1.97, render_type=COLLECTION(honoo), rotation_mode=NOR
  angular_velocity_mode=VELOCITY, use_dynamic_rotation=true, physics=NEWTON

Wind field: strength=50, flow=1.0, falloff=SPHERE, rotation=[-1.861,-1.358,1.71]

Material: 画像テクスチャ(honoo.png,データ無し)→Mix.Factor
          LayerWeight.Facing→ColorRamp(3stop暗赤)→Emission.Strength=6.0
          Transparent⇄Emission をテクスチャ輝度でミックス

Quads: 平面.001-.004, 1m×1m, Displace(strength=1.0,NORMAL), z厚~0.35m
Icosphere: 直径~2m, VOLUME emit, Mask modifier付き
Render: EEVEE, AgX, 1920x1080, 24fps
```
