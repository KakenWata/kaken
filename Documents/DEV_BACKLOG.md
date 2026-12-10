# 開発班バックログ（他者の進行に依存しないタスク）

作成: 2026-12-11 / 対象: COLD COLOSSEUM（kaken）
関連: [DEV_PLAN.md](DEV_PLAN.md) / [WBS.md](WBS.md) / [../docs/maintenance/feature-roadmap.md](../docs/maintenance/feature-roadmap.md)

このドキュメントは **W（アニメ）・R（マップ）・2D/3Dデザイン・K（音響）など他担当の進行を待たずに、開発班（自分/A/Y）がコードだけで進められるタスク** を詳細化したもの。
外部素材が必要なタスクは「素材到着後の作業手順」として分離し、今できる下準備も明記する。

凡例: 工数感 = S(半日以内) / M(1〜2日) / L(3日以上) / ?(要調査)

---

## 1. パーティクル・エフェクト拡張【最重要・中核テーマ】

### 1.1 現状の技術制約（正確な棚卸し）

現在のエフェクト基盤は `src/gameplay/fx/`：

| 系統 | 実装 | できること | できないこと |
|---|---|---|---|
| `particles.rs` | bevy_hanabi 0.19（`default-features=false, features=["3d"]`） | GPUパーティクル、グラデーション(色/サイズ/透明度)、球/円筒スポーン、ドラッグ・重力・加速度、ビルボード | **持続排出**（`SpawnerSettings::once` のみ使用中）、メッシュパーティクル、フリップブック/スプライトシート、パーティクル衝突、サブエミッター活用、ボリューム/レイマーチ |
| `trail.rs` | 自前リボンメッシュ | 剣・ダッシュの軌跡（毎フレームメッシュ再構築） | パーティクルベースの残像、剣以外への汎用化は未整備 |
| `blob_shadow.rs` | デカール的影 | 足元の偽影 | — |
| `hit_stop.rs` | Time<Virtual>停止 | ヒットストップ | — |

**要点**: hanabi 自体は `SpawnerSettings::rate`（持続排出・particles/sec）と `SpawnerSettings::burst`（周期バースト）、`SetPositionSphere/Circle/Cone3d` 等の形状モディファイアをサポートする（0.19.0 で sub-emitter は**非対応**、要確認済み）。現状は「ワンショットバースト5種＋ソフト円テクスチャ1枚」しか使っていないため、**見た目の貧弱さは実装の未活用が主因**。kira（音声）とは無関係に、パーティクル面はコードだけで大幅強化できる。

### 1.2 実装候補（3DデザインMのドラゴン色塗り完了後に本実装）

色塗り完了を待つものは「ドラゴン本体に紐づく位置合わせが必要」なもの。コード側の下準備は今すぐ可能。

#### ブレス攻撃の炎上ジェット【L・要ドラゴン色塗り後】
- **現状**: `dragon/attack.rs` で発射時に `FxKind::Breath` を1回バースト＋炎テクスチャのメッシュ弾。持続的な火柱になっていない
- **目標**: ドラゴン口元からプレイヤー方向へ数秒間、途切れない炎の流れ
- **実装方針**:
  - `SpawnerSettings::rate(rate)` + `FxLifetime` を長めに（攻撃継続時間に合わせる）
  - スポーン位置をドラゴンの口元へ追従させる（`Transform` を毎フレーム更新するシステム、またはエンティティをドラゴンの子にする）
  - 色グラデーションを「白熱→橙→煙」に3段化、サイズを先端で細くする表現
  - 口元位置は当面 `origin + direction * 2.0` のオフセットで代用可。リギング後は口ボーンの `ChildOf`/追従に差し替え（`attack.rs:413` に差し替えコメント済み）
- **設定トグル**: `fx_breath_flame_enabled`（GameSettings v15）
- **素材依存**: 色塗り完了で口元の見た目が確定してから位置合わせ。テクスチャは既存 `DRAGON_FIRE_TEXTURE` 流用 or 追加なしでコード生成も可

#### チャージ時の砂埃トレイル【M・色塗り後推奨だが先行可】
- **現状**: `FxKind::Dust` は着地/ダッシュ用バーストのみ
- **目標**: ドラゴンが突進する間、足元から継続的に砂埃が巻き上がる
- **実装方針**: `rate` スポナーをドラゴン位置に追従配置、低速・上向き初速・長めlifetime・土色グラデーション。ドラゴンの `Charge` 行動中だけアクティブにするゲートが必要（`DragonAct::Charge` 判定で有効化）
- **トグル**: `fx_charge_dust_enabled`

#### 尻尾払いの扇状エフェクト【M・色塗り後】
- **現状**: TailSweep は判定のみで専用エフェクトなし
- **目標**: 尻尾の薙ぎ払い範囲に扇/円弧状の気流エフェクト
- **実装方針**: `SetPosition` を円盤ではなく扇形にするには hanabi の `SetPosition` モディファイアで角度制限が必要 → 難しければ「範囲全体に低速パーティクルをばら撒き＋Ring状テクスチャ」で誤魔化す。**要プロトタイプ**
- **トグル**: `fx_tail_sweep_enabled`

#### パリィ成功の専用リング【S・今すぐ可能】
- **現状**: パリィ成功時は `FxKind::Skill`（汎用衝撃波）を流用＋ヒットストップ0.12s
- **目標**: 「受け止めた」感を出す同心円リング＋短い白フラッシュ
- **実装方針**: 新規 `FxKind::ParryRing`。半径方向初速を揃えたパーティクル＋Ring状テクスチャ（`soft_particle_image` と同じ手順でコード生成可能）＋ごく短い寿命。パーティクル衝突なし・メッシュ不要なので hanabi の範囲内
- **トグル**: 既存 `fx_parry_effect_enabled` に内包（ON/OFFは既に設定済み）

#### 着地・ダッシュの強化【S〜M・今すぐ可能】
- **現状**: `FxKind::Dust` バーストのみ
- **目標**: 着地時に「ドン」とリング状の砂煙＋微小シェイク連動
- **実装方針**: Dust のパラメータ強化 or 新規 `FxKind::LandingRing`。着地検出は `ground_stick.rs`/`movement.rs` の接地遷移を参照
- **トグル**: `fx_landing_enabled`

#### 剣・スキルの軌跡パーティクル【M・今すぐ可能】
- **現状**: `trail.rs` のリボンメッシュ（剣・ダッシュのみ）
- **目標**: スキルA（氷の剣）飛行中の軌跡、スキルB（氷の範囲）の展開リング
- **実装方針**:
  - 氷の剣: 発射体エンティティに `rate` スポナーを追従させるか、既存リボンを `TrailKind` 拡張で流用
  - スキルB: 発動時に `Skill` バーストに加え、床面に広がるリング状エフェクト（ParryRing の応用）
- **トグル**: `fx_skill_trail_enabled`

#### ボス登場演出【M・色塗り後〜GLB待ちでも一部可】
- **現状**: エレベーター到着→ドラゴン出現は `scene.rs` の `DragonEncounterSpawn` で制御。演出は最小限
- **目標**: 出現時の闘技場オーラ/衝撃波/地鳴りSE（SEは素材待ち、パーティクルは可）
- **実装方針**: スポーン時に `Skill` 大型版＋`Dust` 広範囲＋画面シェイク大きめ。ドラゴンのフェーズ1開始までの「出現ポーズ」演出はアニメ待ちだが、パーティクルとカメラ演出はコードだけで組める
- **トグル**: `fx_dragon_intro_enabled`

#### その他の小粒エフェクト【各S】
- 被弾時の「氷片飛散」: `HitIce` を強化 or メッシュデブリは `breakable.rs` の破片システム流用で別系統化
- ガード構え/パリィチャージ中のオーラ: `rate` スポナーをプレイヤーに追従（ガードレベルで色変化）
- エレベーター到着/出発の光条エフェクト
- ゲームクリア/オーバー画面へのパーティクル演出（UI側なので2Dパーティクル or 3D空間に残す）

### 1.3 パーティクル実装の共通ルール（今後のために）

- 新エフェクトは `FxKind` 追加 → `build_fx_assets` で `EffectAsset` 構築 → `spawn_effect` または追従スポーンシステム、の3点セット
- **全エフェクトに `GameSettings` トグルを必須化**（`fx_*_enabled`、設定v15以降、Videoタブに追加）
- `SpawnerSettings::once` 以外を使う場合は `FxLifetime` と掃除系を必ずセットで実装（`despawn_expired_effects` が既にある）
- パーティクル数・品質は `GraphicsQuality` 連動を検討（Low で count 半減など。現状は未連動）
- テスト: `EffectAsset` 構築のスモークテストを `particles.rs` の `#[cfg(test)]` に追加する文化を推奨

---

## 2. 戦闘・ゲーム性（コードのみで完結）

### 2.1 ロックオン/エイム補助【L・要設計判断】
- **現状**: TPSカメラ（`camera.rs`）＋マウス照準。ロックオン機構なし
- **検討案**:
  - **ソフトロック**: 攻撃入力時に最も照準に近い敵へ剣の軌道/ダメージ判定を補正（`attack.rs` の `SwordAttack` 発生位置・方向を微調整）
  - **ハードロック**: 専用キーでカメラを敵に追従（`camera.rs` に追従モード追加）。UIにターゲットマーカーが必要 → 2Dデザイン依存を避けるなら簡易スプライト/テキストで仮実装
  - **エイム補助のみ**: カメラのマウス感度を敵方向に微補正（一番小さい実装）
- **依存**: なし（ドラゴンは `Dragon` コンポーネントで識別可能）
- **リスク**: TPSの操作性を壊しやすい。**トグル必須**（`lock_on_enabled` 等）＋デフォルトOFF推奨

### 2.2 リザルト画面の強化【M・今すぐ可能】
- **現状**: GameClear に TIME/BEST/NEW!、GameOver にタイム表示。被ダメージ・評価なし
- **実装案**:
  - `RunTimer` と同じく `RunStats` リソースを追加し、被ダメージ合計・最大コンボ・回避成功数・パリィ成功数をラン中に集計（`damage.rs`/`attack.rs`/`combat.rs` の既存イベントポイントにフック）
  - GameClear/GameOver に「DAMAGE TAKEN」「MAX COMBO」「PARRIES」等を表示
  - 評価（S/A/B/C）はクリアタイム＋被ダメージから算出。**バランスは要調整**
- **依存**: なし

### 2.3 チュートリアル再表示【S・今すぐ可能】
- **現状**: `SHOW_CONTROLS_TUTORIAL` で初回のみ表示、任意入力で消去（`tutorial.rs`）
- **実装案**:
  - 設定画面に「Controls Tutorial: Show/Hide」トグル or ポーズメニューに再表示ボタン
  - ポーズメニューは画像ボタン（`pause/select_*.png`）なので新規ボタンは素材待ち → **設定画面のDev/Controlsタブにトグルを置く方が現実的**
  - `GameSettings::show_controls_tutorial` を永続化し、InGame突入時に参照
- **依存**: なし

### 2.4 セーブ/ロード（到達地点）【M・今すぐ可能】
- **現状**: `best_time.txt` のみ永続化。到達地点なし
- **実装案**:
  - エレベーター到着・ドラゴン戦突入などのチェックポイントを `checkpoint.txt` に保存
  - タイトルの「Continue」があれば途中再開（**タイトルメニューは時計UIなので項目追加はUI改修が必要→中規模**）
  - 最低限「前回到達地点」を記録してデバッグ表示するだけでも可
- **依存**: なし（UI追加するなら2Dデザイン相談推奨）

### 2.5 その他の小粒ゲーム性【各S〜M】
- **コンボ継続ボーナス**: 一定コンボ維持で次の一撃ダメージ微増（`combo_attack_damage` に継続ボーナス項追加）
- **被弾回数カウント**: ノーヒット演出の布石（`RunStats` と共通基盤）
- **ドラゴンの行動バリエーション**: フェーズ2/3で新攻撃追加は `dragon/attack.rs` + `DragonAct` enum の拡張で可能（アニメは `PlaceholderAnimator` で代用継続）
- **難易度選択**: `GameSettings` に `difficulty` を追加し、ドラゴンHP/攻撃力をスケーリング。**バランス要検証**

---

## 3. オーディオ（Kの素材を待たずにコードでできること）

### 3.1 BGMのフェード・演出【S・今すぐ可能】
- **現状**: `start_bgm` で `looped()` 再生のみ。フェードイン/アウトなし
- **実装案**: `linear_fade_in`/`fade_in`（bevy_kira_audioの `AudioTween`）でタイトル→ゲーム開始時にフェードイン、GameOver/Clear遷移時にフェードアウト
- **依存**: なし（既存 `bgm.wav` で実装可）

### 3.2 ポーズ時の環境音制御【S・今すぐ可能】
- **現状**: ポーズBGMミュート実装済み（`bgm_pause_enabled`）。環境音（草原）は鳴り続ける仕様
- **実装案**: `ambient_pause_enabled` トグル追加で環境音もポーズ連動。ただし環境音は `audio.play()` のワンショットなので「止める」ではなく「鳴らさない」制御（`play_grass_card_ambience` に `pause_menu.open` チェック追加）
- **依存**: なし

### 3.3 SEのバリエーション自動生成【S・要判断】
- **現状**: SEは `assets/sound/*.wav` 38本。ドラゴン咆哮・登場ファンファーレなし
- **実装案**: 既存SEを `playback_rate`/`with_volume`/`with_panning` で変化させて「それっぽい」代替を作る（例: dragon_fire を低ピッチで咆哮風に）。**外部素材を勝手に作らないルールとの兼ね合いで要判断**。効果音のバリエーションは「既存素材の再生パラメータ変更」なので新素材ではないと解釈可能だが、ユーザー確認推奨
- **依存**: なし

### 3.4 ポジショナルオーディオ【L・要設計判断】
- **現状**: 調査済み。bevy_kira_audio の `SpatialAudioPlugin`/`with_emitter` は存在するが、`run_spatial_audio` が音量を絶対dB(0〜-60)で毎フレーム上書きするため `sfx_volume` 設定が効かなくなる
- **実装案**:
  - ドラゴンSE（footstep/fire/breath）に `with_emitter(dragon_entity)` を適用
  - 音量問題の回避策: `SpatialDampingCurve` を自前で拡張するか、spatial音は「距離減衰のみ・音量スライダー対象外」と割り切るか、kiraをフォーク/パッチするか
  - **UX回帰リスクがあるため、実装するなら設定トグル＋デフォルトOFFで**
- **依存**: なし（設計判断が先）

---

## 4. 技術・基盤（コードのみ）

### 4.1 パフォーマンス計測【M・今すぐ可能】
- **現状**: `FIXED_UPDATE_HZ=50`、`SHARED_GROUND_PROBE` で緩和済みだが実測なし
- **実装案**:
  - `bevy::diagnostic::FrameTimeDiagnosticsPlugin` 系 or `perf` モジュールにレイキャスト回数カウンタ追加（一時的な `#[cfg]` or Dev設定トグル）
  - `docs/maintenance/performance.md` に計測結果を記録する運用を確立
  - `cargo flamegraph` / `cargo bloat` の導入検討（ツールチェーン追加が必要なら要確認）
- **依存**: なし

### 4.2 ウィンドウ・描画設定の拡張【S〜M】
- **現状**: `apply_graphics_quality` で MSAA/シャドウ/カスケードを画質プリセット連動。`fullscreen` のみ
- **実装案**:
  - `window_mode` を `Fullscreen`/`Borderless`/`Windowed` の3択に拡張（`apply_window_mode` の改修）
  - `PresentMode`（Immediate/Mailbox/Fifo）・VSync・FPS上限の設定項目追加
  - `GameSettings` v15 で永続化
- **依存**: なし

### 4.3 ログ出力【S・今すぐ可能】
- **現状**: `info!`/`warn!` は stdout のみ
- **実装案**: `bevy::log` のファイル出力 or `tracing`/`simplelog` 導入。ローンチ時の不具合報告用に `kaken.log` を出力
- **依存**: クレート追加（`simplelog` 等）の是非を確認

### 4.4 アセット・リポジトリ管理【S・判断系】
- **`mainMap.glb` のGit管理**: 現在 `.gitignore` の `/assets/3d/map/*` で除外。Git LFS導入 or 別リポジトリ管理 or 「配布は手動」の明文化。**チーム合意が必要**
- **`tmp_anim/` の整理**: FBX→GLB変換作業場。変換済みファイルの退避先を決めて削除 or `.gitignore` 確認
- **`Cargo.lock` のGit管理**: 現在 `.gitignore`。バイナリ配布アプリなら **コミット推奨**（再現性のため）。チーム判断
- **`--no-default-features` ビルド検証**: `default = ["inspector"]` なので inspector 無効ビルドが壊れていないか `cargo check --no-default-features` で確認（5分で終わる検証タスク）

### 4.5 ドラゴンアニメ組み込み準備【済・手順書化推奨】
- **現状**: `dragon/animation.rs` の `AnimationGraph` + 7クリップ規約（idle/telegraph/breath/charge/tail_sweep/recover/stagger）は実装済み。GLBが来れば `assets/3d/dragon/animations/<name>.glb` に置くだけで動く設計
- **残タスク**: GLB到着時の手順を `docs/` に手順書として残す（命名規則・dragon.glbへの同梱要否・テスト方法）

---

## 5. 優先度マトリクス（開発班視点）

| 優先 | タスク | 工数 | 依存 | 理由 |
|---|---|---|---|---|
| ★★★ | パーティクル基盤拡張（1.1の共通ルール整備＋ParryRing/LandingRing等の小粒から） | M | なし | 見た目改善の費用対効果が最大。トグル文化に乗せやすい |
| ★★★ | ブレス炎上ジェット | L | ドラゴン色塗り | ボス戦の最大の見せ場。色塗り後に集中実装 |
| ★★ | リザルト画面強化（RunStats） | M | なし | デモの完成度に直結。基盤は小さい |
| ★★ | BGMフェード | S | なし | 即効性あり |
| ★★ | `--no-default-features` 検証＋tmp_anim/Cargo.lock判断 | S | なし | フェーズ3タスクの前倒し |
| ★ | ロックオン（ソフトのみ） | L | なし | UXリスク大。プロトタイプから |
| ★ | ポジショナルオーディオ | L | 設計判断 | 音量UX回帰リスク |
| ★ | セーブ/ロード・難易度選択 | M〜L | なし | 余力があれば |

---

## 6. 実装時の共通ルール（再掲・DEV_PLAN/AGENTS.md準拠）

- 新機能・新演出は **個別ON/OFF可能** にする（`GameSettings` + 設定UI + persistence バージョンアップ）
- 既存UX・ゲームバランスを壊さない。デフォルトは現行動作維持 or 安全側
- `cargo test` 全件成功を維持（現在106件）。`cargo check --all-targets` で警告を増やさない
- ポーズ対応: 新しいゲームロジックsystemは `pause_menu.open` の早期returnを忘れない
- コメント・ログは日本語。定数は `constants.rs`、アセットパスも同様に集約
- 外部素材（アニメ・モデル・SE・テクスチャ）が必要なものは **勝手に代替素材を作らない**。コード側の下準備だけ進める
