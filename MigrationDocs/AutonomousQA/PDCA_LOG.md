# PDCAログ

## PDCA-1: パリィ予測音が鳴らない（2026-12-30）

- **問題**: ユーザー報告「予測音がまだ鳴らない」（音量設定済み）
- **調査**:
  - `play_parry_cue` の呼び出し経路を確認 → `update_telegraph_markers` の
    グリント stage 1（攻撃 `glint_lead_secs`=0.20〜0.38s 前）で発火
  - `KAKEN_PARRY_CAPTURE=1` で実機実行 → 全5技で `[SFX] parry_cue play`
    がログ出力されることを確認（**呼び出しは正常に動作**）
  - wav 実体を ffprobe/ffmpeg で検査 → pcm_s16le 44.1kHz stereo 2.1s、
    有効音声は約0.14〜1.01s、mean -25.2dB / max -1.0dB（十分な音量）
  - bevy_kira_audio 0.26 の wav_loader → kira 0.12 symphonia 経由。
    標準PCM wav なのでデコード問題の可能性は低い
  - 音量チェーン: `sfx_volume = master(0.44) × sfx(0.542) ≈ 0.238`
    → 約 -12.5dB。他の正常なSEと同一経路
  - アセットロードエラーなし（ログに kira/asset エラーなし）
- **原因（推定）**: 再生自体は成功しているが、カメラシャッター音は
  中高域の短いトランジェントで、ドラゴン咆哮・ブレス・戦闘BGM・
  剣振り予告音(0.30s前)と時間的に重なり、SFX基準音量では
  **マスキングされて聞き取りにくい**。ユーザーのテスト時期的に
  stage-1 変更前のビルドだった可能性もあるが、確実にするには
  音量面での対策が必要。
- **実装**: `PARRY_CUE_EXTRA_GAIN_DB = 4.0`（constants.rs）を追加し、
  `play_parry_cue` で SFX 基準 +4dB（+3dB でクリップ防止キャップ）。
  テレグラフは「押すべきタイミング」の最重要情報なので、
  意図的に他SEより前に出す設計（AAAのtelegraph sound設計に倣う）。
- **変更ファイル**: `src/gameplay/constants.rs`, `src/gameplay/sound/playback.rs`
- **テスト**: cargo check クリーン。実際の聞こえ方は要ユーザー確認。
- **残課題**: 実機での可聴性確認。もし「全く無音」なら別原因
  （例: ユーザー環境の音声出力）の可能性を再調査。

## PDCA-2: 樽破壊パニック（Vertex buffer layout）再現確認（2026-12-30）

- **問題**: known-issues「タルを破壊するとパニックする（要再現確認）」
- **調査**: `KAKEN_PARRY_CAPTURE=1` 実行ログを全文検査 →
  `Vertex buffer`/`panic` 0件。ただしパリィキャプチャは
  木箱を破壊しないため**未破壊のまま**。破片デブリ.mp4 は
  12/27 の古いもので、今回の `BarrelDebrisFade` 改修後は未検証だった。
- **対応**: `breakable.rs` に `debris_fade_slides_fades_and_hides`
  テストを追加。破片フェード系（スライド・マテリアル複製・
  アルファ減衰・寿命終了時非表示・共有マテリアル非破壊）を
  ECS ごと検証 → **合格**。実機の GLTF 依存部分は引き続き
  ユーザーの実プレイでの確認が必要。
- **変更ファイル**: `src/gameplay/breakable.rs`（テスト追加のみ）

## PDCA-3: 新規システムのポーズ対応監査（2026-12-30）

- **調査**: `origin_glow.rs`, `parry_impact.rs`, `particles.rs`
  （DelayedEffect）, `breakable.rs`（debris fade/lifetime）の
  全更新システムを検査。
- **結果**: 全て `PauseMenuState.open` で早期 return 済み。
  AGENTS.md のポーズ規約に適合。**問題なし**。

## PDCA-4: OriginGlow リングの個別明滅（2026-12-30）

- **問題**: 3枚のジャイロリングが `ring_mat` を共有していたため、
  位相の違う回転をしていても明滅アルファが全リング同時 →
  「板が3枚重なっている」ような平坦な見え方になる可能性。
- **実装**: リングごとに独立マテリアルを割り当て、位相 `phase` を
  明滅シマーにも混ぜて各リングがばらけて瞬くようにした。
- **変更ファイル**: `src/gameplay/dragon/origin_glow.rs`
- **テスト**: cargo check クリーン、origin_glow テスト3件パス。

---

# 追加ミッション: キャプチャベース視覚PDCA（2026-12-30 深夜）

## PDCA-5: JUST回避スローモーションの未配線を修正

- **問題**: `combat.rs` の `ENABLE_SLOWMO_ON_JUST_DODGE = true` と
  `hit_stop.rs` の `JUST_DODGE_SLOWMO_SECS/SPEED`/`trigger_slow_mo` が
  全てデッドコード。JUST回避成功時は旧式の全停止
  （`HIT_STOP_ON_DODGE_SECS=0.18s`）のみ発動しており、
  白銀の城式スローモーションが実装済みなのに動いていなかった。
- **原因**: 定数コメントに「`ENABLE_SLOWMO_ON_JUST_DODGE=false` 時」と
  ある通り、スローモ/ヒットストップの分岐が設計されたが
  呼び出し側の配線が漏れていた。
- **実装**: `hit_stop.rs` に `trigger_just_dodge()` を追加。
  有効時は `trigger_slow_mo(0.34s, 0.22x)`、無効時は従来の
  `trigger_hit_stop(0.18s)`。`dragon/attack.rs` の2箇所
  （通常攻撃ゾーン・Swoop着地ダメージ）を置換。
- **変更ファイル**: `src/gameplay/fx/hit_stop.rs`, `src/gameplay/dragon/attack.rs`
- **テスト**: `just_dodge_uses_slow_mo_when_enabled` 追加。
  cargo test 244件全パス。
- **残課題**: 実機での体感確認（0.34s@0.22倍速が気持ちいいか）。
  長すぎ/短すぎなら `JUST_DODGE_SLOWMO_SECS/SPEED` を調整。

## PDCA-6: Charge突進の壁貫通防止（wall_safe_lunge_distance 配線）

- **問題**: `attack.rs` に `wall_safe_lunge_distance()`（進行方向へ
  レイを飛ばし壁の手前1.5mで止まる距離を返す）が実装済みだが
  **一度も呼ばれていなかった**。Charge の `DragonLunge.distance` は
  常に `CHARGE_LUNGE_DISTANCE=10.0` 固定 → 壁や柱を貫通する可能性。
- **実装**: `spawn_dragon_attacks` に `SpatialQuery` を足す案は
  システム引数17個で Bevy 上限16を超過するため断念。
  `update_dragon_lunge` 内でのクランプも、`SpatialQuery` の内部
  クエリ（Position等を読む）と `&mut Position` が B0001 競合するため断念。
  → **専用システム `clamp_dragon_lunge_distance` を新設**し、
  `spawn_dragon_attacks` 後・`update_dragon_lunge` 前に登録
  （タプル20上限対策で別 `add_systems` へ）。`elapsed==0.0` の
  初回ティックのみクランプするため以後はノーコスト。
- **設計判断**: 予兆マーカーは最大射程を示す上限表示のまま維持。
  実距離が縮むのはプレイヤーに不利にならない（予告より狭いだけ）。
- **変更ファイル**: `src/gameplay/dragon/attack.rs`, `src/gameplay/mod.rs`
- **テスト**: `dragon_battle_on_flat_ground` 統合テストに
  `run_system_once(clamp_dragon_lunge_distance)` を追加し実スケジュールと
  同順で検証 → パス。実機ドラゴンキャプチャで動作確認中。
- **残課題**: 壁際での実際の止まり方（1.5m手前クランプ）の目視確認。

## PDCA-7: コンパイラ警告の整理（17→8件）

- **問題**: 未使用 import・未使用変数・未使用再export の警告が蓄積。
- **実装**: `character.rs` の `pub use` から本当に未使用の9定数を除去
  （`super::` 経由で使われる `COMBAT_STAMINA_REGEN_PER_SEC` は残置）、
  `mod.rs` の `AttackBufferEvent` 再export除去、
  `handle_parry` の未使用 `vfx_events` パラメータ除去。
- **結果**: 警告 17→8件。残り8件は全て「GLBアニメ/ブレイク機能
  実装時に使う予定の意図的デッドコード」（AGENTS.md の残置方針に合致）。
- **変更ファイル**: `src/gameplay/character.rs`, `src/gameplay/mod.rs`,
  `src/gameplay/player/attack.rs`

## PDCA-8: キャプチャ成果物の定量評価と Artifacts 整備

- **実施**: `KAKEN_CAPTURE=1` の全成果物（screens/particles/movement/
  skill/attack/parry/dragon 各mp4）を `tools/analyze_capture.py` で
  定量解析。代表フレームを `Artifacts/_frames/` に抽出。
- **発見**:
  - `particles/*.mp4` は黒背景診断モードのため全体 lum≈0.4-13.9。
    guard/landing_ring/debris/dust は白画素ほぼ0 → Blend系の暗色
    エフェクトで「黒背景では不可視」は仕様通り。ゲーム内評価は不能。
  - `parry_bite.mp4` コマ分析で OriginGlow の金色成分を定量確認
    （gold≈22034 @ telegraph中）。
  - screens: battle lum=126.2/sat=0.09%、pause black=22.8% — 正常範囲。
- **成果物**: `Artifacts/{Before,After,Comparisons,Reports}/`、
  `CaptureManifest.md`、`VisualQualityReport.md` を作成。
- **正直な記録**: 本環境は画像非対応のため**全ての見た目評価は
  「評価不能」**。定量メトリクスとコード照合のみで判断した。

---

# 第2セッション: パフォーマンス計測・最適化＋視覚評価能力調査（2026-12-30 深夜）

## PDCA-9: 視覚評価能力の実測調査

- **実施**: `read` でPNGを開く→「model does not support images」。
  MCP サーバー一覧=空。ollama/transformers未導入。
- **結論**: 本環境では直接視覚評価は**不可能**。
  外部VLM/API導入はコスト・プライバシー上ユーザー許可が必要。
- **成果物**: `VISUAL_EVALUATION_PIPELINE.md` に調査結果と
  代替定量パイプラインを記録。見た目評価は「評価不能」を維持し、
  人間の目視が必要な項目を明示。

## PDCA-10: パフォーマンスベースライン確立＋最適化

- **計測基盤**: `KAKEN_FPS_LOG=1` が `show_perf_overlay=false` では
  早期returnで動かなかった → `perf.rs` を改修し、
  fps/frame_ms/cpu/proc_mem/gpu_alloc を0.25秒毎にログ出力。
  オーバーレイOFF時の追加コストはゼロ。
- **ベースライン**（dev, no-vsync, `KAKEN_COMBAT_SELFTEST=1` ボス戦）:
  FPS avg 101.9 / p5 75.9 / CPU 268% / mem 1186MiB（リークなし）
- **発見した無駄**: `probe_dragon_skinned_mesh_clearance` が
  PostUpdateで**毎フレーム**全ジョイント×8コーナーの
  グローバルトランスフォーム計算＋9本の地面レイを実行。
  リフトは単調増加なので 10Hz で十分 → `Local<Option<Timer>>` で間引き。
  `ensure_dragon_skinned_mesh_bounds` にも `is_empty()` 早期return追加。
- **After**: FPS avg 103.2 / p5 78.0（+1.3%/+2.8%）。
  有意なボトルネックではなかったが、毎フレームの無駄な重処理を
  確実に削減。リリースビルドでは相対効果が大きい可能性。
- **正直な評価**: 60fps目標に対し dev で102fpsと余裕があり、
  CPU最適化の伸びしろは小さい。メモリリークも観測されず。
- **変更ファイル**: `src/menu/hud/perf.rs`,
  `src/gameplay/dragon/presentation.rs`
- **成果物**: `PERFORMANCE_BASELINE.md`, `OPTIMIZATION_BACKLOG.md`

## PDCA-11: JUST回避スローモーションの実機検証経路

- **実施**: `KAKEN_PARRY_CAPTURE=1` で回避ショットを撮影し、
  `[HitStop] just-dodge slow-mo` ログと `[JUST回避]` ログを検索。
- **結果**: **0件**。パリィキャプチャの回避注入は
  `Attack` 状態開始時に `dodge_timer=DODGE_ACTIVE_SECS` をセットするが、
  着弾までにロール時間が減衰し JUST ウィンドウを外れるため、
  **ジャスト回避が成立しない**（通常回避扱い or 範囲外で無イベント）。
- **対応**: `trigger_just_dodge` に `info!` ログを追加し、
  実プレイでの発火をログで確認可能にした。
  ユニットテスト＋ログで配線は検証済み。**体感品質は要実機確認**。
- **残課題**: JUST回避を自動再現するキャプチャ経路がない。
  必要なら parry_capture に「着弾直前回避」のシナリオを追加する
  （バックログP3）。

## PDCA-12: ドラゴン コンボチェイン実装（Phase2/3）

- **問題**: `ENABLE_DRAGON_COMBO_CHAINS=true` が未使用のデッドコード。
  Phase2/3でも攻撃は単発のみで、ボス戦が単調になる要因の一つ。
- **設計**: Recover終了時にフェーズ2で30%/フェーズ3で45%の確率で
  クールダウンを無視した連続攻撃へ直行。**必ずテレグラフから
  始まる**ためプレイヤーへの予告は常にある（公平性維持）。
  Stagger（怯み）明けはチェインしない。技選択は既存の
  `select_attack_pattern`（距離/高さ/速度/直近技の重み付き）を再利用。
- **実装**: `begin_telegraph` ヘルパーに Idle→Telegraph と
  Recover→Telegraph の初期化を集約（重複ロジックの解消も兼ねる）。
  `combat.rs` のトグルでON/OFF可能（プロジェクト規約）。
- **変更ファイル**: `src/gameplay/dragon/behavior.rs`
- **テスト**: cargo check クリーン（警告8→7、
  ENABLE_DRAGON_COMBO_CHAINS の dead_code 解消）。
  `dragon_battle_on_flat_ground` 等の統合テストで実ループ検証。
- **残課題**: チェイン頻度・技の組み合わせバランスは
  実機での体感確認が必要。`COMBO_CHAIN_CHANCE_*` で調整可能。

## PDCA-13: ドラゴン コンボチェイン実機検証

- **実施**: `KAKEN_COMBAT_SELFTEST=1`（ビルド済みdebug exe）で
  フル3分戦闘を実行。
- **結果**: `[dragon::behavior] combo chain: ...` が **7回** 発火、
  panic 0件。Phase2/3到達後に Recover→Telegraph の直行が
  実際に発生していることをログで確認。
- **補足**: `KAKEN_DRAGON_CAPTURE` の強制シナリオは各技を
  個別再現するためフェーズ連動のチェインは出ない（HPを削らない）。
  チェインの見た目検証は selftest + 動画 or 実機が必要。
- **テスト**: cargo test 244件全パス維持。

## PDCA-14: B0004警告の根本原因調査（進行中）

- **判明した事実**:
  - B0004は `bevy_app::hierarchy` の
    `ValidateParentHasComponentPlugin` が発する。
    `bevy_transform` が `GlobalTransform`、
    `bevy_camera` が `InheritedVisibility` の2系統を検証する。
    警告文のコンポーネント名は debug feature 無しでは匿名。
  - 仕組み: `ChildOf` を持つ子への対象コンポーネント挿入時に
    親が未保有だとメッセージ化され、`Last` で再検査して警告。
    「親が後から保有すれば警告は出ない」設計。
  - selftest 1ランで **58〜61件** 発生。エンティティ世代が
    高頻度で再利用されており、短命エンティティが多い。
- **試行**: `KAKEN_DEBUG_HIERARCHY=1` の診断システム
  （`gameplay/hierarchy_debug.rs`）を追加。`Last` で
  ChildOf+GlobalTransform 持ち・親が GlobalTransform 無しの
  エンティティを列挙するが **0件** — GlobalTransform 単独では
  説明できない。`InheritedVisibility` も検査対象に追加して再計測中。
- **作成物**: `src/gameplay/hierarchy_debug.rs`（env ゲート付き、
  無効時はフラグ確認のみで実質ゼロコスト）

### PDCA-14 続報: B0004 根本原因を特定・修正

- **診断結果**: `KAKEN_DEBUG_HIERARCHY=1` の診断システムで
  マーカー検出を実施。警告の実体は **InheritedVisibility** 系で、
  「可視性(Visibility)を持つ子が、Visibility を持たない
  論理アンカーの下にぶら下がっている」パターンと判明。
- **発生源（selftest 1ランで70件）**:
  | 親エンティティ | 件数 | 子 |
  |---|---|---|
  | DragonAttack（火炎ブラスト等） | 54 | 炎カード/メッシュ |
  | BreakableCrystal | 14 | GLBクリスタルビジュアル |
  | Player（物理ルート） | 1 | プレイヤーモデルGLB |
  | HeldSword（剣ピボット） | 1 | 剣GLB |
- **影響**: 子は自身の Visibility を持つため描画自体はされるが、
  親に対する Visibility 継承/非表示伝播が機能していなかった
  （例: 炎ブラストを Hidden にしても炎カードが消えない可能性）。
- **修正**: 各アンカーの spawn bundle に `Visibility::Inherited` を追加
  - `dragon/attack.rs` 火炎ブラスト
  - `dragon/crystal.rs` クリスタルルート
  - `player/weapon.rs` HeldSword ピボット（本番＋テストヘルパー両方）
  - `scene.rs` プレイヤー物理ルート
- **残課題**: 同パターンの他アンカー（今後 GLB 子を持つ
  新規エンティティ等）は今後も警告が出得る。
  `hierarchy_debug.rs` は env ゲート付きで残置し、
  再発時に即座に発生源を特定できるようにした。

## PDCA-15: B0004 修正の検証＋dev-release 性能計測

- **検証**: `KAKEN_COMBAT_SELFTEST=1 KAKEN_DEBUG_HIERARCHY=1` で
  3分戦闘を再実行 → **B0004警告 58件→0件**、診断検出 0件、
  panic 0件。`cargo test` 244件全パス。
- **副次的発見（修正の副産物）**: Visibility を持たない親の下では
  子の可視性継承が切れていた。例えば火炎ブラストを Hidden に
  しても炎カードが消えない可能性があった — 今回の修正で
  親→子への非表示伝播も正しく機能するようになった。
- **性能（dev-release）**: 上記 PERFORMANCE_BASELINE.md 参照。
  CPU 144%（dev の半分）、60fps vsync 上限に対し余裕あり。
