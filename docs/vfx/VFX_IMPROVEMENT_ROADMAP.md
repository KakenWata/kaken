# VFX改善ロードマップ（テンプレート）

## 方針

- 1PR = 1エフェクト（または1レイヤー）。混ぜない。
- 先にキャプチャ基準を固定し、before/afterを同条件で比較する。
- 新規演出は `constants.rs` または設定で **ON/OFF可能** にする。
- `cargo test` を通し、ポーズ中停止・既存戦闘挙動を壊さない。

## 優先順位

| 順位 | VFX ID | 対象 | 理由（体感/頻度） | 触るファイル候補 | リスク | 状態 |
|---:|---|---|---|---|---|---|
| 1 | VFX-001 | 通常攻撃ヒット | 最頻出。手触りに直結 | `fx/particles.rs`, `character/damage.rs` | 中 | [ ] |
| 2 | VFX-003 | パリィ | 成功体験のピーク | `fx/particles.rs`, `character/damage.rs`, `player/root_motion.rs` | 中 | [ ] |
| 3 | VFX-007 | 斬撃弧 | 攻撃の視認性 | `fx/slash_arc.rs`, `constants.rs` | 低 | [ ] |
| 4 | VFX-008 | トレイル | 剣の速度感 | `fx/trail.rs` | 中 | [ ] |
| 5 | VFX-005 | スキル | 派手さの要 | `fx/particles.rs`, `player/skill.rs` | 中 | [ ] |
| 6 | VFX-009 | ドラゴンブレス | ボス戦の見どころ | `fx/particles.rs`, `fx/flame.rs`, `dragon/attack.rs` | 高 | [ ] |

## 実装ルール（各PR共通）

- [ ] 対象VFXのbeforeキャプチャ取得
- [ ] 変更は1テーマに限定
- [ ] 必要ならトグル追加（既定値は既存体験を壊さない）
- [ ] ポーズ中スポーン/更新停止を確認
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo check --all-targets`
- [ ] `cargo test`
- [ ] afterキャプチャ取得（同条件）
- [ ] 独立レビュー（実装者と別モデル）を通す
- [ ] docs更新（この表と監査票）

## PR記録

| 日付 | PR/ブランチ | VFX ID | 変更概要 | before/after | テスト | 判定 |
|---|---|---|---|---|---|---|
|  |  |  |  |  |  |  |
