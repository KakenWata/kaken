# kaken exe 署名スクリプト（release.ps1 / dev-release.ps1 / CI から呼ぶ）
#
# 使い方:
#   .\tools\sign-exe.ps1 -ExePath target\maxperf\kaken.exe
#
# 証明書の指定（環境変数。どちらか一方）:
#   KAKEN_SIGN_PFX      : .pfx ファイルのパス
#   KAKEN_SIGN_PFX_B64 : .pfx をBase64化した文字列（CI用。tempに書き出して使う）
#   KAKEN_SIGN_PASSWORD: pfx のパスワード（未設定なら空パスワード扱い）
#   KAKEN_SIGN_THUMBPRINT: 証明書ストアの証明書 SHA1 拇印（ローカル用）
#
# どれも未設定なら何もせず終了する（未署名リリースを許容する設計）。
# signtool.exe は Windows SDK から自動検出する。
param(
    [Parameter(Mandatory = $true)]
    [string]$ExePath,
    [string]$TimestampUrl = 'http://timestamp.digicert.com'
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path $ExePath)) { throw "$ExePath が見つかりません" }

$pfxPath = $null
$thumbprint = $null
if ($env:KAKEN_SIGN_PFX_B64) {
    $pfxPath = Join-Path $env:TEMP ('kaken-sign-{0}.pfx' -f [guid]::NewGuid().ToString('N'))
    [System.IO.File]::WriteAllBytes($pfxPath, [Convert]::FromBase64String($env:KAKEN_SIGN_PFX_B64))
} elseif ($env:KAKEN_SIGN_PFX) {
    $pfxPath = $env:KAKEN_SIGN_PFX
}
if ($env:KAKEN_SIGN_THUMBPRINT) { $thumbprint = $env:KAKEN_SIGN_THUMBPRINT }

if (-not $pfxPath -and -not $thumbprint) {
    Write-Host "[sign] 署名設定なし（KAKEN_SIGN_PFX / KAKEN_SIGN_THUMBPRINT 未設定）。スキップします" -ForegroundColor DarkGray
    exit 0
}

# signtool の検出: PATH → Windows Kits の最新版
$signtool = Get-Command signtool.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
if (-not $signtool) {
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $candidate = Get-ChildItem $kits -Directory -ErrorAction SilentlyContinue |
        Sort-Object Name -Descending |
        ForEach-Object { Join-Path $_.FullName 'x64\signtool.exe' } |
        Where-Object { Test-Path $_ } |
        Select-Object -First 1
    $signtool = $candidate
}
if (-not $signtool) { throw 'signtool.exe が見つかりません（Windows SDK をインストールしてください）' }

$certArgs = @()
if ($pfxPath) {
    $certArgs += @('/f', $pfxPath)
    if ($env:KAKEN_SIGN_PASSWORD) { $certArgs += @('/p', $env:KAKEN_SIGN_PASSWORD) }
} else {
    $certArgs += @('/sha1', $thumbprint)
}

Write-Host "[sign] $ExePath (signtool: $signtool)" -ForegroundColor Cyan
& $signtool sign /fd sha256 /tr $TimestampUrl /td sha256 @certArgs $ExePath
if ($LASTEXITCODE -ne 0) { throw "signtool sign failed (exit $LASTEXITCODE)" }

& $signtool verify /pa /v $ExePath | Out-Null
if ($LASTEXITCODE -ne 0) { throw "signtool verify failed (exit $LASTEXITCODE)" }

if ($env:KAKEN_SIGN_PFX_B64 -and $pfxPath -and (Test-Path $pfxPath)) {
    Remove-Item $pfxPath -Force
}
Write-Host "[sign] 署名完了" -ForegroundColor Green
