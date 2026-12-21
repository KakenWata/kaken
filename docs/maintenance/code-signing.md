# コード署名・Windows Defender / SmartScreen 対策

unsigned の `kaken.exe` は SmartScreen で「Windows によって PC が保護されました」
または Defender のクラウド保護に検知されることがある。完全に消すには
**信頼されたコード署名証明書での Authenticode 署名**が必要。

## 実装済みの対策

- `kaken.exe.manifest` を build.rs が VERSIONINFO と同じ .rc に埋め込む
  （`requestedExecutionLevel=asInvoker`、PerMonitorV2 DPI awareness、
  Windows 10/11 対応OS宣言）。発行元不明・管理者権限要求なしの
  通常アプリとして正しく振る舞う。
- `tools/sign-exe.ps1` が signtool を自動検出して SHA256 + RFC3161
  タイムスタンプで署名・検証する。
- `release.ps1` / `dev-release.ps1` / `.github/workflows/release.yml`
  の3経路すべてから呼ばれる。証明書未設定なら自動でスキップする。

## 証明書の用意（いずれか）

| 方法 | 費用感 | SmartScreen効果 |
|---|---|---|
| OV/EV コード署名証明書（Sectigo 等） | EVは年数万円、OVは数万円 | 署名だけでは即座には信用されない。ダウンロード実績でレピュテーションが育つ |
| **Azure Trusted Signing** | 従量課金（安い） | Microsoft管理の信頼済み署名。新しめだが実績が増えている |
| 自己署名証明書 | 無料 | **効果なし**（ユーザーに証明書インストールを強いるだけ） |

## 署名の設定方法

### ローカル（release.ps1 / dev-release.ps1）

```powershell
$env:KAKEN_SIGN_PFX = "C:\certs\kaken.pfx"          # pfx ファイル
$env:KAKEN_SIGN_PASSWORD = "pfxのパスワード"          # 空なら省略可
# または証明書ストアの拇印:
$env:KAKEN_SIGN_THUMBPRINT = "A1B2C3..."
.\release.ps1
```

### GitHub Actions（v* タグのリリース）

リポジトリ Secrets に登録:

- `KAKEN_SIGN_PFX_B64` … .pfx をBase64化した文字列
  （`[Convert]::ToBase64String([IO.File]::ReadAllBytes("kaken.pfx"))`）
- `KAKEN_SIGN_PASSWORD` … pfx のパスワード

`.github/workflows/release.yml` の "Sign exe (optional)" ステップが
`tools/sign-exe.ps1` を呼ぶ。secrets 未設定ならスキップされる。

## それでもブロックされる場合

- **SmartScreen のレピュテーション**: 署名済みでも新しい発行者は
  「不明な発行元」で警告が出ることがある。Microsoft の
  [SmartScreen submission](https://www.microsoft.com/en-us/wdsi/filesubmission)
  からファイルを提出してレピュテーションを申請する。
- **Defender 誤検知**: https://www.microsoft.com/en-us/wdsi/filesubmission
  で誤検知申請（False positive submission）。exe に十分な
  VERSIONINFO（FileDescription/ProductName/CompanyName）を
  入れていると誤検知されにくい。必要なら build.rs の
  StringFileInfo に CompanyName/LegalCopyright を追加する。
- **配布形態**: exe+assets の zip より exe 単体（embed-assets あり）の
  方が改変検知・レピュテーション的に無難。
