# Run one auto-capture suite, wait for its "finished" log marker, then kill the game.
# Bevy logs go to stderr, so stdout+stderr are merged into one file via cmd /c.
# Usage: .\tmp_anim\run_capture_suite.ps1 -EnvName KAKEN_CAPTURE -Marker 'sequence finished' -LogName run_capture.log
param(
    [Parameter(Mandatory=$true)][string]$EnvName,
    [Parameter(Mandatory=$true)][string]$Marker,
    [Parameter(Mandatory=$true)][string]$LogName,
    [int]$TimeoutSec = 1200,
    [int]$PostWaitSec = 8,
    # 追加で立てる環境変数（例: 'KAKEN_DRAGON_CAPTURE_BREATH_ONLY=1'）。
    # セミコロン区切りで複数指定可。終了時にまとめて除去する。
    [string]$ExtraEnv = ''
)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
$env:KAKEN_FX_PARTICLES = '1'
Set-Item -Path "Env:$EnvName" -Value '1'
$extraNames = @()
foreach ($pair in ($ExtraEnv -split ';' | Where-Object { $_ -match '=' })) {
    $k, $v = $pair -split '=', 2
    Set-Item -Path "Env:$k" -Value $v
    $extraNames += $k
}
$log = "captures\$LogName"
if (Test-Path $log) { Remove-Item $log -Force }
# cmd /c で stdout/stderr を1ファイルにまとめる（Bevyのログはstderr出力）。
$proc = Start-Process -FilePath 'cmd.exe' -PassThru `
    -ArgumentList '/c', ".\target\debug\kaken.exe > `"$log`" 2>&1"
$deadline = (Get-Date).AddSeconds($TimeoutSec)
$found = $false
try {
    while ((Get-Date) -lt $deadline) {
        if ((Test-Path $log) -and (Select-String -Path $log -Pattern $Marker -Quiet)) {
            $found = $true
            Start-Sleep -Seconds $PostWaitSec   # let ffmpeg finish encoding
            break
        }
        if ($proc.HasExited) { break }
        Start-Sleep -Seconds 3
    }
} finally {
    # cmd.exe を殺しても子の kaken.exe が残ることがあるので両方確認する。
    & taskkill /PID $proc.Id /T /F 2>$null | Out-Null
    Get-Process kaken -ErrorAction SilentlyContinue | Stop-Process -Force
    Remove-Item "Env:\$EnvName" -ErrorAction SilentlyContinue
    foreach ($k in $extraNames) { Remove-Item "Env:\$k" -ErrorAction SilentlyContinue }
}
Write-Host ("suite={0} marker_found={1} log={2}" -f $EnvName, $found, $log)
