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
#   - GitHub Release は release.yml が dev-v* タグの push を検知して自動作成する
#     （dev タグの場合は CI が dev プロファイルでビルドする）
param(
    [ValidateSet('patch', 'minor', 'major', 'none')]
    [string]$Bump = 'patch',
    [switch]$SkipCommit,
    [switch]$SkipPush
)

$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

# --- 1. Cargo.toml の version を更新 -------------------------------------
$tomlPath = 'Cargo.toml'
$toml = Get-Content $tomlPath -Raw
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
    Set-Content $tomlPath $toml -NoNewline
    Write-Host "[dev-release] version -> $newVersion" -ForegroundColor Cyan
} else {
    $newVersion = "$major.$minor.$patch"
}

# Cargo.lock 側の自パッケージ version も同期（cargo build が更新するが念のため）
$lockPath = 'Cargo.lock'
if (Test-Path $lockPath) {
    $lock = Get-Content $lockPath -Raw
    $lock = [regex]::Replace(
        $lock,
        '(name = "kaken"\s*\r?\nversion = ")\d+\.\d+\.\d+(")',
        "`${1}$newVersion`${2}"
    )
    Set-Content $lockPath $lock -NoNewline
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

# --- 3. GitHub Release ----------------------------------------------------
# release.yml が dev-v* タグ push で自動作成する（dev プロファイルでビルド）。
# -SkipPush 時はリモートにタグが無いので CI は走らない。
if ($SkipPush) {
    Write-Host "[dev-release] push をスキップしたため GitHub Release は作られません" -ForegroundColor DarkGray
} else {
    Write-Host "[dev-release] GitHub Release は Actions が自動作成します (release.yml)" -ForegroundColor DarkGray
}
Write-Host "[dev-release] done: $tag" -ForegroundColor Green
