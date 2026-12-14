# kaken 開発用スクリプト
# 使い方:
#   .\dev.ps1                    # dev でビルド（最速）→ dev-vX.Y.Z タグでリリース
#   .\dev.ps1 -Bump minor        # リリース時のバージョン上げ方を指定
#   .\dev.ps1 -BuildOnly         # ビルドのみ（リリースしない）
#   .\dev.ps1 -DragonTest        # ドラゴン戦テストモードで起動（リリースなし）
#   .\dev.ps1 -Dev               # dev プロファイルで起動（リリースなし）
#   .\dev.ps1 -Release           # 本番リリース（release.ps1: maxperfビルド→vX.Y.Zタグ）
#   .\dev.ps1 -SkipPush          # dev リリースの push をスキップ（ローカルタグのみ）
#
# プロファイル:
#   dev          = opt-level=1。コンパイルが最速。デフォルトのビルドに使用。
#   dev-release  = release 継承 + LTO無し + codegen-units=256 + opt-level=2。
#                  実行が軽い中間プロファイル。ドラゴン戦テスト等の動作確認用。
#
# デフォルトは「dev でビルド（最速）→ dev-release.ps1 で dev-vX.Y.Z タグを切って push」。
# GitHub Release は release.yml が dev-v* タグを検知して自動作成する
# （dev タグの場合は CI が dev プロファイルでビルドする）。
# 本番リリース（vX.Y.Z タグ + maxperf バイナリ）は -Release または .\release.ps1。
param(
    [switch]$DragonTest,
    [switch]$BuildOnly,
    [switch]$Dev,
    [switch]$Release,
    [switch]$SkipPush,
    [ValidateSet('patch', 'minor', 'major', 'none')]
    [string]$Bump = 'patch',
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$GameArgs
)

$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

# 実行モード（ゲーム起動）かビルドモードかを決める。
# -Dev は dev プロファイルで起動、-DragonTest は dev-release で起動（実行が軽いため）。
# どちらもリリースは行わない。
# -BuildOnly はビルドだけ行い、リリースも起動もしない。
# それ以外（引数なしを含む）は最速の dev プロファイルでビルドする。
$runGame = -not $BuildOnly -and -not $Release -and ($Dev -or $DragonTest)
$doDevRelease = -not $runGame -and -not $BuildOnly -and -not $Release
$doRelease = -not $runGame -and -not $BuildOnly -and $Release

if ($Dev) {
    $cargoVerb = if ($runGame) { 'run' } else { 'build' }
    $cargoArgs = @($cargoVerb)
    $profile = 'dev'
} elseif ($DragonTest) {
    $cargoVerb = if ($BuildOnly) { 'build' } else { 'run' }
    $cargoArgs = @($cargoVerb, '--profile', 'dev-release')
    $profile = 'dev-release'
} else {
    # デフォルト / -BuildOnly / -Release: 最速の dev プロファイルでビルド
    # （-Release 時のリリースビルドは release.ps1 が maxperf で別途行う）
    $cargoArgs = @('build')
    $profile = 'dev'
}

if ($DragonTest) {
    $env:KAKEN_DRAGON_TEST = '1'
    Write-Host "[dev] KAKEN_DRAGON_TEST=1 (dragon test arena)" -ForegroundColor Cyan
}

Write-Host "[dev] cargo $($cargoArgs -join ' ') ..." -ForegroundColor Cyan
& cargo @cargoArgs @GameArgs
if ($LASTEXITCODE -ne 0) { throw "cargo failed (exit $LASTEXITCODE)" }

if ($doDevRelease) {
    Write-Host "[dev] dev build OK -> dev-release.ps1 -Bump $Bump" -ForegroundColor Green
    $devReleaseArgs = @('-Bump', $Bump)
    if ($SkipPush) { $devReleaseArgs += '-SkipPush' }
    & "$PSScriptRoot\dev-release.ps1" @devReleaseArgs
    if ($LASTEXITCODE -ne 0) { throw "dev-release.ps1 failed (exit $LASTEXITCODE)" }
} elseif ($doRelease) {
    Write-Host "[dev] dev build OK -> release.ps1 -Bump $Bump" -ForegroundColor Green
    & "$PSScriptRoot\release.ps1" -Bump $Bump
    if ($LASTEXITCODE -ne 0) { throw "release.ps1 failed (exit $LASTEXITCODE)" }
} elseif ($runGame) {
    Write-Host "[dev] exe: target\$profile\kaken.exe" -ForegroundColor DarkGray
} else {
    Write-Host "[dev] build only: target\$profile\kaken.exe" -ForegroundColor DarkGray
}
