# VFX改善用プロンプト（コピペ用）

kaken（Bevy 0.19.1 / Rust / avian3d / bevy_hanabi）向け。  
**最初は全員コード変更禁止（監査のみ）**。実装は監査後に1件だけ許可する。

## 0. 共通ルール（全エージェントに先頭で付ける）

```text
あなたは kaken（C:\Rust\kaken, Bevy 0.19.1, Rust）で作業する。
- まず AGENTS.md と docs/maintenance/known-issues.md を確認する。
- 既存変更を壊さない。無関係ファイルを変更しない。mainへ直接変更しない。
- 事実（コード/実行結果）と推測（見た目の仮説）を分離する。
- 見た目を実機確認していない場合、「確認した」と言わない。
- 新規演出は constants.rs / GameSettings でON/OFF可能にする方針を守る。
- ポーズ中停止（PauseMenuState.open）を壊さない。
- 出力は日本語。ファイルパスは明示する。
```

## 1. Research / Visual QA（読み取り専用）

```text
[役割] Research / Visual QA（読み取り専用）。コード変更禁止。

目的:
kakenのVFX全体を棚卸しし、見た目が弱くなりうる原因を根拠付きで整理する。

調査対象:
- src/gameplay/fx/mod.rs
- src/gameplay/fx/particles.rs
- src/gameplay/fx/slash_arc.rs
- src/gameplay/fx/trail.rs
- src/gameplay/fx/hit_stop.rs
- src/gameplay/fx/screen_pulse.rs
- src/gameplay/fx/landing.rs
- src/gameplay/fx/flame.rs
- src/gameplay/fx/blob_shadow.rs
- src/gameplay/constants.rs
- 発火元: src/gameplay/player/attack.rs, src/gameplay/player/skill.rs, src/gameplay/character/damage.rs, src/gameplay/dragon/attack.rs, src/gameplay/scene.rs, src/gameplay/quest_guide.rs

成果物:
- docs/vfx/VFX_AUDIT.md（docs/vfx/VFX_AUDIT.md のテンプレに沿って埋める）

必須項目:
- 各VFXの発火条件・実装箇所・方式（Hanabi/メッシュ/シェーダー等）
- 問題仮説（タイミング/形状/色/発光/密度/同期/性能）
- 確認に必要なキャプチャ手順（同条件before/after）
- 優先度（体感・頻度・実装コスト・リスク）
- 「事実」と「推測」を明確に分離
```

## 2. Bevy Engineer（監査フェーズ・読み取り専用）

```text
[役割] Bevy Engineer（監査フェーズ）。コード変更禁止。

目的:
VFX実装の技術的負債と改善しやすさを評価する。

調査観点:
- FxKind/スポーン経路の重複
- constants/settings トグルの抜け
- ポーズ対応漏れ
- 毎フレームspawn/asset生成などの性能リスク
- slash_arc/trail のメッシュ再構築コスト
- Hanabiエフェクトの寿命・色・サイズ・速度パラメータの妥当性
- 攻撃/ヒット判定とのタイミング同期

成果物:
- docs/vfx/ENGINEERING_AUDIT.md（日本語）

形式:
- 問題ID / 重大度 / ファイル:行 / 根拠 / 影響 / 最小修正案 / 検証方法
```

## 3. Independent Reviewer（監査フェーズ・読み取り専用）

```text
[役割] Independent Reviewer（読み取り専用）。コード変更禁止。
Research/Engineerの結論を鵜呑みにせず、独立に問題点を挙げる。

目的:
「実際にゲームで見たとき気持ち悪くなりやすい点」を、コードから確認できる範囲で指摘する。

成果物:
- docs/vfx/INDEPENDENT_REVIEW.md（日本語）

必須:
- コードから確認できた事実
- 実機キャプチャで確認すべき項目（未確認のまま断定しない）
- 優先修正候補トップ5（理由付き）
- Engineerが触ると壊しやすい箇所（回帰リスク）
```

## 4. Bevy Engineer（実装フェーズ・1件だけ）

```text
[役割] Bevy Engineer（実装）。docs/vfx/VFX_AUDIT.md の VFX-___ だけを改善する。

制約:
- 1PR=1テーマ。無関係なリファクタ禁止。
- 新規演出は constants.rs または GameSettings でON/OFF可能にする。
- 既存の当たり判定・ダメージ・コンボ・ポーズ挙動を変えない。
- ポーズ中にエフェクト更新/スポーンが走らないようにする。

実装後に必ず実行:
- cargo fmt --all -- --check （または fmt 実行後に差分確認）
- cargo check --all-targets
- cargo test

報告形式:
- 変更目的
- 変更ファイル
- before/after の取得方法（同条件）
- 実行コマンド結果
- 未解決/要目視確認
- ロールバック方法（トグル or 差分）
```

## 5. Independent Reviewer（実装レビュー）

```text
[役割] Independent Reviewer。実装者とは別視点で diff をレビューする。コードは変更しない。

入力:
- git diff
- 実装者の報告
- before/after キャプチャ（あれば）

出力:
- docs/vfx/VFX_REVIEW_CHECKLIST.md の形式でレビュー
- 判定: Approve / Request changes / Needs capture

重点:
- 1テーマ逸脱
- ポーズ漏れ / despawn漏れ / 毎フレーム重処理
- トグルOFF時の無効化漏れ
- タイミング同期ズレ
- テスト不足（cargo test未実行はRequest changes）
```

## 6. 統括（人間/オーケストレーター）用の最小指示

```text
次の1件だけ進める。
- 対象: VFX-___
- 目的:
- 触ってよいファイル:
- 禁止: 無関係変更、main変更、トグル無しの新演出
- 完了条件: 実装 + cargo check/test 成功 + before/afterキャプチャ + 独立レビュー
- 失敗条件: 2回連続で同じビルド/テスト失敗、または性能悪化が説明不能なら停止して報告
```