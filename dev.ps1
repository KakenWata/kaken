# kaken 開発用スクリプト（デバッグ用の高速リリース）
# 使い方:
#   .\dev.ps1                    # dev-release プロファイルでビルドして起動
#   .\dev.ps1 -DragonTest        # ドラゴン戦テストモードで起動
#   .\dev.ps1 -BuildOnly         # ビルドのみ（起動しない）
#   .\dev.ps1 -Dev               # dev プロファイル（opt-level=1）で起動
#   .\dev.ps1 -Release           # dev-release でビルド確認後、release.ps1 でリリース
#   .\dev.ps1 -Release -Bump minor   # リリース時のバージョン上げ方を指定
#
# dev-release = release 継承 + LTO無し + codegen-units=256 + opt-level=2。
# 通常の cargo build --release（thin LTO・約7分）より大幅に速く、
# cargo run（dev・opt-level=1）より実行が軽い中間プロファイル。
param(
    [switch]$DragonTest,
    [switch]$BuildOnly,
    [switch]$Dev,
    [switch]$Release,
    [ValidateSet('patch', 'minor', 'major', 'none')]
    [string]$Bump = 'patch',
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$GameArgs
)

$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

if ($Dev) {
    $profile = 'dev'
    $cargoArgs = @('run')
} else {
    $profile = 'dev-release'
    $cargoArgs = @('run', '--profile', 'dev-release')
}
if (($BuildOnly -or $Release) -and $cargoArgs[0] -eq 'run') {
    $cargoArgs = @('build') + ($cargoArgs | Select-Object -Skip 1)
}

if ($DragonTest) {
    $env:KAKEN_DRAGON_TEST = '1'
    Write-Host "[dev] KAKEN_DRAGON_TEST=1 (dragon test arena)" -ForegroundColor Cyan
}

Write-Host "[dev] cargo $($cargoArgs -join ' ') ..." -ForegroundColor Cyan
& cargo @cargoArgs @GameArgs
if ($LASTEXITCODE -ne 0) { throw "cargo failed (exit $LASTEXITCODE)" }

if ($Release) {
    Write-Host "[dev] dev-release build OK -> release.ps1 -Bump $Bump" -ForegroundColor Green
    & "$PSScriptRoot\release.ps1" -Bump $Bump
    if ($LASTEXITCODE -ne 0) { throw "release.ps1 failed (exit $LASTEXITCODE)" }
} elseif (-not $Dev -and -not $BuildOnly) {
    Write-Host "[dev] exe: target\dev-release\kaken.exe" -ForegroundColor DarkGray
}
