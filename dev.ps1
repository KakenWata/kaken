# kaken 開発用スクリプト
# 使い方:
#   .\dev.ps1                    # dev でビルド（最速）→ dev-vX.Y.Z リリース
#   .\dev.ps1 -Bump minor        # リリース時のバージョン上げ方を指定
#   .\dev.ps1 -NoEmbedAssets     # assets/ の exe 埋め込みをOFF（ビルド高速化・exe縮小）
#                                 #   → リリースは exe+assets の zip になる
#                                 #   （埋め込みありの場合は exe 単体をリリース）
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
# デフォルトは「dev でビルド（最速）→ dev-release.ps1 で dev-vX.Y.Z タグを切って push」
# → gh CLI で GitHub Release を作成し、ローカルビルド成果物を添付する。
#   - アセット埋め込みあり（デフォルト）: exe 単体を添付
#   - -NoEmbedAssets: exe + assets/ の zip を添付
# 本番リリース（vX.Y.Z タグ + CIビルドの zip）は -Release または .\release.ps1。
param(
    [switch]$DragonTest,
    [switch]$BuildOnly,
    [switch]$Dev,
    [switch]$Release,
    [switch]$NoEmbedAssets,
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

# -NoEmbedAssets: embed-assets feature を切る（--no-default-features で無効化）。
# assets/ の埋め込みをやめるとコンパイルが速く exe も小さくなるが、
# 実行時に assets/ フォルダが必要になり、リリースは zip 形式になる。
$featureArgs = @()
if ($NoEmbedAssets) {
    $featureArgs = @('--no-default-features')
    Write-Host "[dev] NoEmbedAssets: assets 埋め込みOFF (--no-default-features)" -ForegroundColor Yellow
}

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

# Cargo.lock を唯一の依存バージョンとして固定する（再現性のため）。
$cargoArgs += '--locked'

# プロファイル → 成果物ディレクトリ（dev は target\debug に出力される）
$exeDir = if ($profile -eq 'dev') { 'debug' } else { $profile }
$exePath = "target\$exeDir\kaken.exe"

if ($DragonTest) {
    $env:KAKEN_DRAGON_TEST = '1'
    Write-Host "[dev] KAKEN_DRAGON_TEST=1 (dragon test arena)" -ForegroundColor Cyan
}

Write-Host "[dev] cargo $($cargoArgs -join ' ') $($featureArgs -join ' ') ..." -ForegroundColor Cyan
& cargo @cargoArgs @featureArgs @GameArgs
if ($LASTEXITCODE -ne 0) { throw "cargo failed (exit $LASTEXITCODE)" }

if ($doDevRelease) {
    Write-Host "[dev] dev build OK -> dev-release.ps1 -Bump $Bump" -ForegroundColor Green
    $devReleaseArgs = @('-Bump', $Bump, '-ExePath', $exePath)
    if ($NoEmbedAssets) { $devReleaseArgs += '-NoEmbedAssets' }
    if ($SkipPush) { $devReleaseArgs += '-SkipPush' }
    & "$PSScriptRoot\dev-release.ps1" @devReleaseArgs
    if ($LASTEXITCODE -ne 0) { throw "dev-release.ps1 failed (exit $LASTEXITCODE)" }
} elseif ($doRelease) {
    Write-Host "[dev] dev build OK -> release.ps1 -Bump $Bump" -ForegroundColor Green
    & "$PSScriptRoot\release.ps1" -Bump $Bump
    if ($LASTEXITCODE -ne 0) { throw "release.ps1 failed (exit $LASTEXITCODE)" }
} elseif ($runGame) {
    Write-Host "[dev] exe: $exePath" -ForegroundColor DarkGray
} else {
    Write-Host "[dev] build only: $exePath" -ForegroundColor DarkGray
}
