# VFX監査テンプレート（kaken）

> 目的: パーティクル/VFXの「見た目が弱い」原因を、コード根拠と実機確認項目に分けて棚卸しする。  
> 注意: **この段階では実装を変えない**。見た目を未確認のまま断定しない（事実/推測を分離）。

## 0. 監査メタ情報

- 日時:
- ブランチ / コミット:
- 担当AI（モデル名）:
- 参照したコード:
  - `src/gameplay/fx/mod.rs`
  - `src/gameplay/fx/particles.rs`
  - `src/gameplay/fx/slash_arc.rs`
  - `src/gameplay/fx/trail.rs`
  - `src/gameplay/fx/hit_stop.rs`
  - `src/gameplay/fx/screen_pulse.rs`
  - `src/gameplay/fx/landing.rs`
  - `src/gameplay/fx/flame.rs`
  - `src/gameplay/fx/blob_shadow.rs`
  - `src/gameplay/constants.rs`
  - 発火元: `src/gameplay/player/attack.rs`, `src/gameplay/player/skill.rs`, `src/gameplay/character/damage.rs`, `src/gameplay/dragon/attack.rs`, `src/gameplay/scene.rs`
- 実機確認: 未実施 / 実施（条件を記載）

## 1. 監査サマリ（先に結論）

- 最優先で直すべきVFX（3件）:
  1. 
  2. 
  3. 
- 主な原因カテゴリ（該当を残す）:
  - [ ] 発生タイミング/アニメ同期
  - [ ] 形状/テクスチャ/マテリアル品質
  - [ ] 色・発光・透明度・ブレンド
  - [ ] 量/寿命/速度/重力などパラメータ
  - [ ] カメラ/ヒットストップ等の演出連携不足
  - [ ] 性能制約による表現不足
  - [ ] 設定トグル/状態分岐の不整合

## 2. VFX棚卸し表

| ID | エフェクト | 発火条件/場所（ファイル:関数） | 実装方式 | 現状（事実） | 問題仮説（推測） | ユーザー体感への影響 | 優先度 | 要キャプチャ |
|---|---|---|---|---|---|---|---|---|
| VFX-001 | 通常攻撃ヒット（敵） | `character/damage.rs` / `FxKind::HitIce` | Hanabi `spawn_effect` |  |  |  | 高/中/低 |  |
| VFX-002 | 通常攻撃ヒット（プレイヤー） | `character/damage.rs` / `FxKind::HitPlayer` | Hanabi |  |  |  |  |  |
| VFX-003 | パリィ | `character/damage.rs`, `player/root_motion.rs` / `FxKind::Parry` | Hanabi複合 |  |  |  |  |  |
| VFX-004 | ガード | `parry_capture.rs` / `FxKind::Guard` | Hanabi |  |  |  |  |  |
| VFX-005 | スキル | `player/skill.rs` / `FxKind::Skill` | Hanabi |  |  |  |  |  |
| VFX-006 | 着地/砂埃 | `scene.rs`, `character/damage.rs` / `FxKind::Dust`,`LandingRing` | Hanabi + landing |  |  |  |  |  |
| VFX-007 | 斬撃弧 | `fx/slash_arc.rs` / `sync_slash_arcs` | メッシュ+テクスチャ |  |  |  |  |  |
| VFX-008 | 剣トレイル/ダッシュ軌跡 | `fx/trail.rs` / `update_trails` | 動的リボンメッシュ |  |  |  |  |  |
| VFX-009 | ドラゴンブレス炎 | `dragon/attack.rs` / `FxKind::Breath,FlameEmber` | Hanabi + flame |  |  |  |  |  |
| VFX-010 | テレグラフ/予兆 | `dragon/attack.rs` / `FxKind::TelegraphGlint` | Hanabi |  |  |  |  |  |
| VFX-011 | 破壊/破片 | `breakable.rs` / `FxKind::Debris` | Hanabi mesh particle |  |  |  |  |  |
| VFX-012 | 霧 | `scene.rs` / `FxKind::Fog` | Hanabi |  |  |  |  |  |
| VFX-013 | クエスト誘導 | `quest_guide.rs`, `elevator/guide.rs` | パーティクル/ガイド |  |  |  |  |  |
| VFX-014 | 画面演出 | `fx/hit_stop.rs`, `fx/screen_pulse.rs`, `camera.rs` | 時間停止/画面効果 |  |  |  |  |  |

> 必要に応じて行を追加。IDは固定し、コミット/PRから参照する。

## 3. 個別詳細（1エフェクト1セクション）

### VFX-XXX: <名前>

- 発火条件:
- 実装箇所:
  - 生成:
  - 更新:
  - 描画/アセット:
  - 設定トグル（constants/settings）:
- 現状（事実）:
  - 
- 問題仮説（推測）:
  - 
- 根拠（コード/ログ/数値）:
  - 
- 改善案（小さく試せる順）:
  1. 
  2. 
  3. 
- 性能リスク:
  - スポーン頻度:
  - パーティクル/メッシュ数:
  - 毎フレーム処理:
- 検証方法:
  - 手順:
  - 成功条件:
  - 取り直すキャプチャ:

## 4. トグル/設定の監査

`constants.rs` / `GameSettings` のVFX関連設定を確認する。

| 設定 | 場所 | 既定値 | 効果 | 問題/メモ |
|---|---|---:|---|---|
| `SWORD_SLASH_ARC_FX` | `constants.rs` | true | 斬撃弧ON/OFF |  |
| `VFX_HERO_CORE` | `constants.rs` | true | Hero Core層 |  |
| `VFX_HANABI_DECOR` | `constants.rs` | true | Hanabi装飾層 |  |
| `VFX_JUICE` | `constants.rs` | true | ヒットストップ/シェイク等 |  |
| `settings.fx_hit_particles_enabled` | settings |  | ヒット粒子 |  |
| `settings.fx_mesh_particles_enabled` | settings |  | 破片メッシュ粒子 |  |
| `settings.dragon_flame_method` | settings |  | 炎方式 |  |

確認観点:
- [ ] OFF時にスポーン/更新が本当に止まるか（無駄な処理が残っていないか）
- [ ] ポーズ中に新規スポーン/時間進行が止まるか
- [ ] `GameSettings` の保存/読込で意図せず既定値に戻らないか

## 5. キャプチャ計画（比較用）

保存先: `docs/vfx/captures/before/` `docs/vfx/captures/after/`

| シナリオID | 内容 | 固定条件 | 取得物 | 指標 |
|---|---|---|---|---|
| CAP-001 | 通常攻撃3コンボ | 同マップ/同カメラ距離/同解像度 | 動画/連番スクショ | 視認性、同期、残像の自然さ |
| CAP-002 | パリィ成功 | 敵攻撃を固定手順で再現 | 動画/スクショ | 発光、輪郭、タイミング |
| CAP-003 | スキル発動 | 同位置 | 動画/スクショ | 密度、色、収束/拡散 |
| CAP-004 | ドラゴンブレス | 同位置/同フェーズ | 動画/スクショ | 炎の量感、煙、火の粉、FPS |
| CAP-005 | 破壊物破壊 | 木箱 | スクショ | 破片の量/速度/消え方 |

## 6. 性能メモ（実測値のみ記入）

| シナリオ | FPS/frametime | CPU/GPU所見 | パーティクル/エンティティ所見 | メモ |
|---|---:|---|---|---|
|  |  |  |  |  |

## 7. 次の1件（実装に進む前の決定）

- 選んだVFX ID:
- 変更しないこと:
- 変更すること（1つだけ）:
- 成功条件（見た目）:
- 成功条件（性能/回帰）:
- レビュー担当（実装者と別モデル）:
