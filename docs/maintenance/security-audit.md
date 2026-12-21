# セキュリティ監査・Windowsリリース品質レポート

実施日: 2026-12-21 / 対象: kaken 1.3.31（COLD COLOSSEUM）

本書は Windows リリースのセキュリティ・再現性・配布品質に関する監査結果と、
実施した改善の記録である。**コード署名（Authenticode）は本タスクのスコープ外**
（`code-signing.md` 参照）。Defender 誤検知対策としては、マニフェスト整備・
正当なメタデータ・監査可能な依存関係・公式チャンネルでの配布を重視した。

---

## 1. 監査結果サマリ

| 領域 | 結果 | 主な対応 |
|---|---|---|
| プロセス起動（ffmpeg/ffprobe） | 軽微な問題を修正 | 一時ファイル名の一意化＋Drop時削除 |
| ネットワーク通信 | 問題なし（要件どおり最小限） | ureq タイムアウト追加 |
| ファイルI/O | 問題なし | 設定・ランキングはカレントDirのRON/バイナリ |
| 管理者権限 | 問題なし | マニフェスト `asInvoker` 済み |
| 自動起動・自己書換 | 該当機能なし | レジストリ等の永続化コードなし |
| 同梱DLL/実行ファイル | なし | ffmpeg は外部ツールとして別途必要 |
| 依存関係 | Cargo.lock が Git 未追跡だった | .gitignore 修正＋CI で `--locked` |
| CI/リリース | プロファイル不一致・チェックサム無し | release.yml を maxperf+locked+SHA256 に刷新、ci.yml 新設 |
| exe メタデータ | ProductName が "kaken" のみ | COLD COLOSSEUM に改善 |

---

## 2. 詳細監査

### 2.1 プロセス起動（`src/menu/video.rs`, `auto_capture.rs`, `dragon_capture.rs`）

- **用途**: `ffmpeg`/`ffprobe` を外部プロセスとして起動し、埋め込み動画
  （`include_bytes!`）を rawvideo パイプで再生する正当な機能。ゲームの
  コア機能であり削除対象ではない。
- **検出した問題（修正済み）**:
  - 一時動画ファイルが `%TEMP%\kaken_pause_load.mp4` 等の**予測可能な固定名**
    で書き込まれていた。共有TEMP内での事前作成・シンボリックリンク攻撃の
    余地があったため、PID入りの一意名に変更した。
  - 一時ファイルが**削除されず蓄積**していた。`VideoStream::drop` で
    ffmpeg 終了後に `remove_file` するようにした。
- **残課題（許容）**: ffmpeg の探索は `FFMPEG`/`FFPROBE` 環境変数 →
  `C:\ffmpeg\bin` → PATH の順。環境変数経由の差し替えは Windows アプリでは
  一般的な慣行であり、悪用には既にユーザー環境の制御が必要。動画入力は
  exe 埋め込みの自社素材のみで外部入力を受け付けないため、実害経路はない。

### 2.2 ネットワーク通信

- **通信先は1系統のみ**: `LEADERBOARD_API_URL`（`constants.rs`、既定は空文字）
  宛の HTTPS POST/GET。Firebase Cloud Functions 想定。**既定では一切通信しない**
  （`ONLINE_LEADERBOARD && !URL.is_empty()` の二重ゲート）。
- ゲームにマルチプレイヤー機能は存在しない。オンライン要素はランキング
  送信/取得のみであり、クライアント/サーバー対戦アーキテクチャはない。
- **修正**: ureq のデフォルト Agent にはタイムアウトがなく、応答しない
  サーバーでワーカースレッドが無期限ブロックされ得た。接続5秒/全体15秒の
  タイムアウト付き Agent を導入した。
- TLS は rustls + aws-lc-rs（証明書検証あり）。HTTP 平文フォールバックなし。
- 失敗時は `warn!` ログのみでローカルランキングにフォールバックする設計で、
  UI・ゲーム進行を阻害しない。

### 2.3 ファイルI/O

- `settings.dat`/`settings.ron`（設定）、`leaderboard.ron`（ランキング）は
  **カレントディレクトリ**に読み書きされる。exe 横に置く運用であり、
  ユーザーの文書フォルダ等には触れない。
- 破損ファイルは `unwrap_or_default` で安全にフォールバック。
- 書き込みは非アトミック（直接 `fs::write`）。クラッシュ時に設定が
  失われる可能性はあるが、セキュリティ上の問題ではなく信頼性の軽微な
  課題として記録する。

### 2.4 権限・永続化・同梱物

- マニフェストは `requestedExecutionLevel=asInvoker`（管理者権限を要求しない）。
- レジストリ Run キー等の自動起動登録コードなし。自己書換・DLLサイドロード
  に該当する実装なし。
- リポジトリ内に `.dll`/`.exe` の同梱物なし（`dxcompiler.dll`/`dxil.dll` は
  .gitignore 済みで未配置）。ffmpeg は**同梱せず**ユーザー環境のものを利用
  （ライセンス上もクリーンな構成）。

### 2.5 依存関係・ビルド再現性

- **Cargo.lock が `.gitignore` で除外され Git 未追跡だった**（バイナリ配布では
  必須）。`.gitignore` を修正し、以後 `--locked` でビルドする。
- `release.ps1` / `dev.ps1` / CI の全ビルドに `--locked` を付与。
- git 依存・パス依存なし。全依存は crates.io レジストリ由来。
- `Cargo.toml` の feature 構成は最小限（`embed-assets` 既定、`inspector` は
  オプション）。`bevy` の feature（2d/3d/ui/exr/hdr/bevy_scene/jpeg）は
  実使用に対応しており、削減は回帰リスクが高いため今回は見送り。

### 2.6 CI / GitHub Release

旧 `release.yml` の問題と対応:

| 問題 | 対応 |
|---|---|
| `cargo build --release`（開発用 thin LTO）で成果物を作っており、`release.ps1` が想定する maxperf と不一致 | `--profile maxperf --no-default-features --locked` に変更し exe+assets zip に統一 |
| `--locked` なし | 全ビルドに付与 |
| タグと Cargo.toml version の不整合を検出できない | `Verify tag matches` ステップ追加 |
| チェックサムなし | zip の SHA256 `.sha256` を生成・添付 |
| Release 作成がサードパーティ action | `gh release create --verify-tag` に置換（依存削減） |

新設 `.github/workflows/ci.yml`: `cargo fmt --check`（現状未適用のため
continue-on-error）、`cargo clippy --all-targets --locked`、
`cargo test --locked`、`rustsec/audit-check`（アドバイザリのみ）。

clippy の deny 相当 lint `eq_op`（`fx/flame.rs` の `0.0363/0.0363`）を
`1.0` に修正済み。残る約240件の警告は段階的整理対象。

### 2.7 exe メタデータ（Phase 3）

- `build.rs` の VERSIONINFO: FileDescription/ProductName を
  `kaken` → `COLD COLOSSEUM` に改善。FileVersion/ProductVersion は
  Cargo.toml 由来で自動同期済み。
- アイコン: `my_icon.ico` を build.rs で埋め込み済み。
- マニフェスト: `asInvoker`・DPI awareness・対応OS宣言済み。
  `assemblyIdentity name` を `Cognition.kaken` → `KakenWata.kaken`
  （GitHub org 名）に修正。
- CompanyName/LegalCopyright は開発者表記が未定のため未設定
  （虚偽の情報を書かない判断）。

---

## 3. サードパーティ・アセット（詳細は THIRDPARTYNOTICES.md）

- Cargo 依存はすべて crates.io の MIT/Apache-2.0 系。GPL コードの
  同梱・静的リンクはない（ffmpeg は外部プロセスで非同梱）。
- フォント: Orbitron / NotoSansJP（いずれも SIL OFL 1.1）。
- アニメーション: Mixamo 変換品（Mixamo ライセンス：プロジェクト内利用可、
  素材単体の再配布不可）。
- **要確認**: `assets/sound/*.wav`（44本）・BGM、3Dモデル、UI画像の
  一次ソースとライセンスが文書化されていない。配布前に出所を確認し、
  THIRDPARTYNOTICES.md を更新すること。

## 4. ユーザー向けドキュメント

- `PRIVACY.md`: 日本語プライバシーポリシー（通信・保存データの説明）。
- 動作要件: Windows 10/11 64bit、Vulkan または DirectX 12 対応 GPU。
  動画再生には別途 ffmpeg/ffprobe が必要（無くてもゲームは動作し、
  動画のみスキップされる）。

## 5. 残課題

- [ ] `cargo fmt` の一括適用（約420ファイル差分。作業ツリーが大きく
      変わるため別途実施推奨。適用後 ci.yml の continue-on-error を外す）
- [ ] clippy 警告約240件の段階的整理 → `-D warnings` 化
- [ ] `assets/sound` 等のライセンス出所確認
- [ ] 設定/ランキング書き込みのアトミック化（任意）
- [ ] Defender 誤検知が実際に出た場合は Microsoft に正規ファイルとして
      解析申請（https://www.microsoft.com/wdsi/filesubmission）
- [ ] コード署名（スコープ外。`code-signing.md` の手順で対応可能）
