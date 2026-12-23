$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
$env:KAKEN_DRAGON_CAPTURE = '1'
$env:KAKEN_DRAGON_CAPTURE_BREATH_ONLY = '1'
$env:KAKEN_FLAME_METHOD = 'layeredshader'
$env:KAKEN_FX_PARTICLES = '1'
$env:KAKEN_CAPTURE_TAG = 'flame_layeredshader_v2'
$out = 'captures\dragon_flame_layeredshader_v2_breath.mp4'
$proc = Start-Process -FilePath '.\target\debug\kaken.exe' -PassThru
$deadline = (Get-Date).AddSeconds(300)
try {
    while ((Get-Date) -lt $deadline) {
        if (Test-Path $out) { Start-Sleep -Seconds 3; break }
        if ($proc.HasExited) { Write-Host 'process exited early'; break }
        Start-Sleep -Seconds 2
    }
} finally {
    if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
}
Write-Host ('exists=' + (Test-Path $out))
