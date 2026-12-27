# Silver Palace Comparison (Parry)

## 0. 調査方法と限界

- Kaken側: ソースコード確認（`src/gameplay/dragon/attack.rs`, `src/gameplay/player/attack.rs`, `src/gameplay/character/damage.rs`, `src/menu/hud/combat_gauges.rs`, `src/vfx/*`, `src/gameplay/fx/*`）。
- Silver Palace側: ユーザー指定の公開ページを参照先として整理。**この環境では動画フレーム単位の目視計測・スクリーンショット寸法計測は未実施**。
- したがって本書は「公開情報から確認できる設計原則」と「Kaken実装の事実」を分けて記載する。未確認の視覚寸法・ピクセル位置は推定しない。

参照先（ユーザー指定）:
- https://automaton-media.com/articles/reportjp/shiro-20260121-409565/
- https://gamewith.jp/gamedb/13482/articles/52612
- https://kamigame.jp/silverpalace/page/452561803457604139.html
- https://www.famitsu.com/article/202607/81168

## 1. 確認できるSilver Palaceの原則（公開情報ベース）

| 項目 | 確認できる内容 | 確度 |
|---|---|---|
| 予兆色 | 黄=パリィ可能、赤=回避、青=割り込み/特殊対応の色分けがある | 高（複数攻略/紹介で一貫） |
| パリィ | タイミング入力で被害軽減/無効化・反撃/有利化につながる | 高 |
| 回避 | 赤攻撃への回避、ジャスト回避で有利化 | 中〜高 |
| スタミナ/リソース | 防御行動にリソース管理がある | 中 |
| 成功演出 | 成功時に明確な手応え（視覚/音/スロー等）がある | 中（動画確認は未実施） |
| 予兆の見せ方 | 攻撃に先行する視覚テレグラフがある | 高 |

※ 「円形インジケータの正確な画面座標・敵頭上からのpx距離・収縮速度の数値」は未確認。

## 2. Kaken現状（確認済み）

| 項目 | Kaken実装 | 根拠 |
|---|---|---|
| 予兆形状 | 地面に置く円ディスク（`Circle::new(1.0)` をスケール）。帯状伸長あり | `dragon/attack.rs:spawn_telegraph_marker` |
| 予兆色 | 黄(Parryable), 青(Interruptible), 赤(Unparryable) | `telegraph_color` |
| 位置 | 攻撃ターゲット地面位置に吸着。敵頭上/敵ボーン追従ではない | `telegraph_target` -> `ground_disc_transform` |
| アニメーション | 脈動（終盤ほど高速）、黄は終盤収束、2段グリント | `update_telegraph_markers` |
| タイミング | Telegraph duration ベース。実着弾は攻撃実装ごとに異なる | dragon constants / attack.rs |
| 成功演出 | PARRY! popup、Hanabi複合、Explosion/Ring/ScreenPulse/HitStop/Shake/SE | `damage_detection` |
| 入力時演出 | RMB押下時にガードスパーク/リング（成功ではない） | `handle_parry` |
| 失敗演出 | Whiff: SE+結果表示。Blocked: 結果表示+被弾。視覚は弱め | `damage_detection` |
| HUD | タイミングバー/パリィプロンプト/結果デバッグあり | `menu/hud/combat_gauges.rs`, `combat_debug.rs` |

## 3. 比較表（要求項目）

| Category | Silver Palace Reference（確認済み原則/未確認含む） | Current Kaken | Required Improvement |
|---|---|---|---|
| Warning shape | 明確な予兆（色/形で対応行動を示す）。円形リング様に見える事例はあるが寸法は未確認 | 地面の塗り円ディスク | 敵攻撃に対応する輪郭/リング化。収縮リング等で「合わせ時」を明示 |
| Warning color | 黄=パリィ、赤=回避、青=割り込みの識別 | 同系統の3色あり | 色は概ね一致。色だけでなくアイコン/文言を併用 |
| Indicator position | 攻撃者/攻撃予兆の文脈で視認できる位置（正確な固定位置は未確認） | 地面ターゲット位置。敵頭上追従なし | 敵ボーン（胸/頭/武器）基準のワールド空間ビルボードを追加検討。地面危険範囲と分離 |
| Indicator size | 未確認（画面内で明確に読めるサイズ） | 半径は攻撃spec依存。カメラ距離で見え方が変わる | 最小/最大スクリーンサイズ制限。距離補正 |
| Glow and brightness | 成功/危険が読める強いコントラスト（詳細未確認） | 黄は終盤に明るくなる。unlit材 | 発光輪郭・外周グローを追加。背景に埋もれない縁取り |
| Animation | 予兆→発動が読めるアニメーション（詳細未確認） | 脈動 + 収束 + glint | 収縮リング（期限=着弾）を追加。グリントを「今押す」に統一 |
| Warning duration | 攻撃ごとに予備動作あり（数値未確認） | Bite 0.55 / Tail 0.8 / Breath 1.5 / Charge 1.0 / Swoop 0.9 | 実着弾と一致するよう調整。特にBreathの空白解消 |
| Attack synchronization | 予兆と攻撃モーション/着弾が一致していることが重要 | 概ね一致するがBreathは遅延あり。地面円でモーション同期は弱い | 攻撃フェーズイベントに紐づく予兆寿命・収縮を実装 |
| Success effect | 明確な成功フィードバック（詳細未確認） | 強い（popup/ring/explosion/hitstop/shake/sound） | 成功は十分強い。入力時演出との差別化が必要 |
| Sound feedback | 成功/失敗/予兆で聞き分け可能 | 成功SE/失敗SEあり。予兆音は限定的 | 予兆開始音・窓直前音・不可攻撃被弾音を整理 |
| Enemy reaction | パリィ成功で怯み/有利化 | 反射ダメージ+Break加算。大型スタッガーは条件付き | 成功時の敵リアクションを即時で分かりやすく |
| Player feedback | 成功/失敗が明確 | 成功は強い。失敗理由の視覚が弱い | "TOO EARLY/LATE" 相当の内部理由をデバッグ/練習UIへ |
| Overall readability | 高（色+タイミング+反応） | 中低（動けば成立するが学習コスト高） | 地面円+敵基準リング+入力/成功/失敗の3層分離 |

## 4. 位置合わせに関する重要所見

- ユーザー要望: 「Silver Palaceと同じような位置に出す」。
- 現状Kaken: **地面ターゲット位置**に出る。Silver Palaceの「敵攻撃の予兆をプレイヤーが読む」見せ方に対して、位置の意味がずれている。
- ただしSilver Palaceの正確な相対座標（敵頭上から何m等）は本監査では未計測。実装時は以下を基準に決めるべき:
  1. **敵の攻撃発生部位（頭/前脚/尻尾/ブレス口）近傍のワールド空間**
  2. **プレイヤーカメラから常に視認可能（ビルボード）**
  3. **地面危険範囲表示とは別レイヤー**（範囲=地面、タイミング=敵近傍リング）
  4. ドラゴンの巨大モデルに埋もれない最小サイズと深度/描画順

## 5. 結論

- 色分け（黄/青/赤）の方向性はSilver Palaceの原則と合っている。
- ただし **位置・タイミングの見せ方・成功/失敗の識別** は未到達。
- 最優先は「地面円だけ」から「敵攻撃文脈に紐づくタイミング表示」への拡張。
