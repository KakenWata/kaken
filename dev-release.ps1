# kaken dev リリーススクリプト（dev.ps1 から呼ばれる）
# 使い方:
#   .\dev-release.ps1                 # patch を上げて dev-vX.Y.Z タグでリリース
#   .\dev-release.ps1 -Bump minor     # minor を上げる
#   .\dev-release.ps1 -Bump none      # バージョン据え置きでリリース
#   .\dev-release.ps1 -SkipCommit     # gitコミット/タグ/push を作らない
#   .\dev-release.ps1 -SkipPush       # push しない（ローカルのコミット+タグのみ）
#
# release.ps1 との違い:
#   - ビルドは行わない（dev.ps1 が既に dev プロファイルでビルド済み）
#   - タグは dev-vX.Y.Z（v* ではないので本番リリースと区別される）
#   - GitHub Release は gh CLI で作成し、ローカルビルド成果物を添付する:
#       アセット埋め込みあり → exe 単体 / -NoEmbedAssets → exe+assets の zip
param(
    [ValidateSet('patch', 'minor', 'major', 'none')]
    [string]$Bump = 'patch',
    [switch]$NoEmbedAssets,
    [string]$ExePath = 'target\debug\kaken.exe',
    [switch]$SkipCommit,
    [switch]$SkipPush
)

$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

# Windows PowerShell 5.1 の Get-Content/Set-Content は BOM 無し UTF-8 を
# システムANSI(日本語環境ではCP932)として読み書きするため、日本語コメントを
# 含む Cargo.toml/Cargo.lock が文字化けする。明示的に UTF-8 で読み書きする。
$script:Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
function Read-Utf8File([string]$Path) {
    return [System.IO.File]::ReadAllText($Path, [System.Text.Encoding]::UTF8)
}
function Write-Utf8File([string]$Path, [string]$Content) {
    [System.IO.File]::WriteAllText($Path, $Content, $script:Utf8NoBom)
}

# --- 1. Cargo.toml の version を更新 -------------------------------------
$tomlPath = 'Cargo.toml'
$toml = Read-Utf8File $tomlPath
if ($toml -notmatch '(?m)^version\s*=\s*"(\d+)\.(\d+)\.(\d+)"') {
    throw "Cargo.toml に version = ""x.y.z"" が見つかりません"
}
$major = [int]$Matches[1]
$minor = [int]$Matches[2]
$patch = [int]$Matches[3]

if ($Bump -ne 'none') {
    switch ($Bump) {
        'major' { $major++; $minor = 0; $patch = 0 }
        'minor' { $minor++; $patch = 0 }
        'patch' { $patch++ }
    }
    $newVersion = "$major.$minor.$patch"
    # ^version にアンカーしているので [package] の行だけにマッチする
    # （依存クレートの `name = { version = "..." }` は行頭が name のため除外）。
    $toml = [regex]::Replace(
        $toml,
        '(?m)^version\s*=\s*"\d+\.\d+\.\d+"',
        "version = `"$newVersion`""
    )
    Write-Utf8File $tomlPath $toml
    Write-Host "[dev-release] version -> $newVersion" -ForegroundColor Cyan
} else {
    $newVersion = "$major.$minor.$patch"
}

# Cargo.lock 側の自パッケージ version も同期（cargo build が更新するが念のため）
$lockPath = 'Cargo.lock'
if (Test-Path $lockPath) {
    $lock = Read-Utf8File $lockPath
    $lock = [regex]::Replace(
        $lock,
        '(name = "kaken"\s*\r?\nversion = ")\d+\.\d+\.\d+(")',
        "`${1}$newVersion`${2}"
    )
    Write-Utf8File $lockPath $lock
}

$tag = "dev-v$newVersion"
Write-Host "[dev-release] tag = $tag" -ForegroundColor Cyan

# --- 2. git コミット + タグ + push ---------------------------------------
if (-not $SkipCommit) {
    # 現在のブランチの全変更をまとめてコミット（バージョン更新 + 作業中の差分）
    git add -A
    # -Bump none で差分が無い場合でもリリース用コミットを残せるよう --allow-empty
    git commit --allow-empty -m "dev release $tag"
    if ($LASTEXITCODE -ne 0) { throw "git commit failed" }
    git tag $tag
    if ($LASTEXITCODE -ne 0) { throw "git tag failed (既に存在する可能性)" }
    Write-Host "[dev-release] committed + tagged $tag" -ForegroundColor Green

    if (-not $SkipPush) {
        Write-Host "[dev-release] git push ..." -ForegroundColor Cyan
        git push
        if ($LASTEXITCODE -ne 0) { throw "git push failed" }
        git push origin $tag
        if ($LASTEXITCODE -ne 0) { throw "git push tag failed" }
        Write-Host "[dev-release] pushed" -ForegroundColor Green
    } else {
        Write-Host "[dev-release] skip push" -ForegroundColor DarkGray
    }
} else {
    Write-Host "[dev-release] skip commit/tag/push" -ForegroundColor DarkGray
}

# --- 2.5 コード署名（任意）-------------------------------------------------
# KAKEN_SIGN_* 環境変数が設定されている時だけ tools/sign-exe.ps1 で署名する。
if (Test-Path $ExePath) {
    & "$PSScriptRoot\tools\sign-exe.ps1" -ExePath $ExePath
    if ($LASTEXITCODE -ne 0) { throw "sign-exe.ps1 failed" }
}

# --- 3. GitHub Release（gh CLI でローカル成果物を添付）---------------------
# dev-v* タグは release.yml の対象外（v* のみ）なので、ここで gh を使って
# ローカルビルド成果物を直接リリースに添付する。
#   - アセット埋め込みあり: exe 単体で動くのでそのまま添付
#   - -NoEmbedAssets: 実行時に assets/ が必要なので exe+assets の zip にする
$zipPath = $null
if (-not $SkipCommit -and -not $SkipPush) {
    if (Get-Command gh -ErrorAction SilentlyContinue) {
        $asset = $null
        if ($NoEmbedAssets) {
            if (-not (Test-Path $ExePath)) { throw "$ExePath が見つかりません" }
            $zipPath = "kaken-windows-$tag.zip"
            $stage = 'dist-dev-release'
            Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
            New-Item -ItemType Directory -Path $stage | Out-Null
            Copy-Item $ExePath "$stage\kaken.exe"
            Copy-Item 'assets' "$stage\assets" -Recurse
            Compress-Archive -Path "$stage\*" -DestinationPath $zipPath
            Remove-Item $stage -Recurse -Force
            $asset = $zipPath
        } else {
            if (-not (Test-Path $ExePath)) { throw "$ExePath が見つかりません" }
            $asset = $ExePath
        }
        gh release create $tag $asset --title "kaken $tag" --notes "dev build ($tag)"
        if ($LASTEXITCODE -ne 0) { throw "gh release create failed" }
        Write-Host "[dev-release] GitHub Release created: $tag ($asset)" -ForegroundColor Green
        # zip はアップロード済みなので削除（exe は target/ 内なのでそのまま）
        if ($zipPath -and (Test-Path $zipPath)) { Remove-Item $zipPath -Force }
    } else {
        Write-Host "[dev-release] gh が見つからないため GitHub Release は作成されません" -ForegroundColor Yellow
        Write-Host "[dev-release] タグは push 済みです。後で手動作成してください" -ForegroundColor DarkGray
    }
} elseif ($SkipPush) {
    Write-Host "[dev-release] push をスキップしたため GitHub Release は作られません" -ForegroundColor DarkGray
} else {
    Write-Host "[dev-release] skip commit/tag/push" -ForegroundColor DarkGray
}
Write-Host "[dev-release] done: $tag" -ForegroundColor Green
