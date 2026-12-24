# COLD COLOSSEUM ドキュメント目次

Bevy 0.19 / Rust 2024 の3Dサードパーソン・シューティングアクションゲーム
「COLD COLOSSEUM (kaken)」の開発ドキュメント一覧。

## 計画・仕様

| ファイル | 内容 |
|---|---|
| [dev-plan.md](dev-plan.md) | 開発計画・フェーズ・バックログ・現状サマリ |
| [next-tasks.html](next-tasks.html) | 次に行う実機確認・調整・リリース作業のチェックリスト |
| [test.md](test.md) | テストの実行方法・結果・デバッグ環境変数・実機確認項目 |
| [wbs.md](wbs.md) | 作業分解構成（WBS）。`wbs.drawio` / `wbs.xlsx` が図版 |
| [differences.md](differences.md) | 仕様差分メモ |
| [final-report.md](final-report.md) | 最終レポート |

## 調査・考察

| ファイル | 内容 |
|---|---|
| [color-research.md](color-research.md) | 画面の色味と Blender 上の色味の違いの考察（AgXトーンマッピング、炎・空の色調整の記録） |
| [fire-vfx-research.md](fire-vfx-research.md) | ドラゴン ブレス炎の再構築調査。炎.blend実測・現行実装との差分・代替案比較・実装計画 |

## メンテナンス（`maintenance/`）

| ファイル | 内容 |
|---|---|
| [maintenance/project-audit.md](maintenance/project-audit.md) | 監査結果・完成度 |
| [maintenance/unused-code.md](maintenance/unused-code.md) | 未使用コード調査・警告削減の記録 |
| [maintenance/performance.md](maintenance/performance.md) | ビルド/実行性能の計測 |
| [maintenance/known-issues.md](maintenance/known-issues.md) | バグ・既知の問題（修正済み/未解決） |
| [maintenance/feature-roadmap.md](maintenance/feature-roadmap.md) | 今後の機能計画 |
| [maintenance/resume-progress.md](maintenance/resume-progress.md) | 作業再開メモ（中断時の再開地点） |
| [maintenance/codebase-build-analysis.md](maintenance/codebase-build-analysis.md) | コードベース/ビルド構成の分析 |
| [maintenance/code-signing.md](maintenance/code-signing.md) | コード署名・Defender/SmartScreen対策（manifest・signtool・証明書の用意方） |
| [maintenance/online-leaderboard.md](maintenance/online-leaderboard.md) | オンラインランキング（Supabase Edge Functions + Postgres）のセットアップ |
| [maintenance/security-audit.md](maintenance/security-audit.md) | セキュリティ監査・Windowsリリース品質レポート（2026-12） |
| [maintenance/player-visual-root-cause.md](maintenance/player-visual-root-cause.md) | プレイヤー見た目不整合（傾き・浮遊・変位不一致）の根本原因分析と恒久対策 |
| [maintenance/attack-combo-investigation.md](maintenance/attack-combo-investigation.md) | 通常攻撃コンボ接続問題の根本原因分析・恒久対策・コンバットデバッグHUD |
| [maintenance/silver-palace-parry.md](maintenance/silver-palace-parry.md) | 白銀の城式タイミングパリィへの再設計（黄色/赤テレグラフ・タップ式パリィ・反撃窓・JUST回避スローモーション） |
| [maintenance/foot-ik.md](maintenance/foot-ik.md) | 足IK（Two-Bone IK + Foot Planting）改善。根本原因・実装・調整定数 |
| [maintenance/jump-on-steps.md](maintenance/jump-on-steps.md) | 段差・高さ遷移時の水平ジャンプ不能バグ修正（コヨーテ/バッファ・登り中断） |

ルート直下: [THIRDPARTYNOTICES.md](../THIRDPARTYNOTICES.md)（依存・アセットのライセンス一覧）、[PRIVACY.md](../PRIVACY.md)（プライバシーポリシー）

## 運用メモ

- 状態マーカー: `[ ]` 未調査 / `[ ]` 調査済み / `[ ]` 修正予定 / `[ ]` 作業中 / `[x]` 修正済み / `[!]` 要判断・外部素材待ち
- ルートの `AGENTS.md` にコーディング規約・ECS設計上の注意・ビルド/テスト手順を集約
- 未使用アセットは `assets_quarantine/` に隔離（削除ではなく退避。git管理は継続）
- Mixamo FBX ソースは `tmp_anim/fbx_src/`（`tmp_anim/convert_all.py` が参照）
