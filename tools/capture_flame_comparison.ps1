# Capture the dragon breath once per flame method for visual comparison.
#
# Usage (repo root):
#   cargo build
#   .\tools\capture_flame_comparison.ps1
#
# Output: captures/dragon_flame_<method>_breath.mp4
# KAKEN_FLAME_METHOD overrides settings.dragon_flame_method at startup,
# KAKEN_DRAGON_CAPTURE_BREATH_ONLY limits the capture to the breath act,
# and KAKEN_CAPTURE_TAG separates the output filenames per method.
# The game stays running after the capture, so the script watches for
# the encoded mp4 and then kills the process.

$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

$exe = '.\target\debug\kaken.exe'
if (-not (Test-Path $exe)) {
    throw "kaken.exe not found; run cargo build first: $exe"
}

# Same order as DragonFlameMethod::ALL (index = serialize byte value).
$methods = @(
    'layeredshader',
    'hanabiparticles',
    'hybridcards',
    'bakedglb',
    'flipbook',
    'packedtexture',
    'volumeraymarch',
    'stylizedvat'
)

$timeoutSec = 360

foreach ($method in $methods) {
    $tag = "flame_$method"
    $output = "captures\dragon_${tag}_breath.mp4"
    if (Test-Path $output) {
        Write-Host "[skip] $output already exists"
        continue
    }

    Write-Host "[capture] ${method} -> ${output}"
    $env:KAKEN_DRAGON_CAPTURE = '1'
    $env:KAKEN_DRAGON_CAPTURE_BREATH_ONLY = '1'
    $env:KAKEN_FLAME_METHOD = $method
    $env:KAKEN_CAPTURE_TAG = $tag

    $proc = Start-Process -FilePath $exe -PassThru
    $deadline = (Get-Date).AddSeconds($timeoutSec)
    $done = $false
    try {
        while ((Get-Date) -lt $deadline) {
            if (Test-Path $output) {
                # Brief grace period right after ffmpeg finishes.
                Start-Sleep -Seconds 3
                $done = $true
                break
            }
            if ($proc.HasExited) {
                Write-Warning "[capture] ${method}: game exited early (code $($proc.ExitCode))"
                break
            }
            Start-Sleep -Seconds 2
        }
    } finally {
        if (-not $proc.HasExited) {
            Stop-Process -Id $proc.Id -Force
        }
        Remove-Item Env:\KAKEN_DRAGON_CAPTURE -ErrorAction SilentlyContinue
        Remove-Item Env:\KAKEN_DRAGON_CAPTURE_BREATH_ONLY -ErrorAction SilentlyContinue
        Remove-Item Env:\KAKEN_FLAME_METHOD -ErrorAction SilentlyContinue
        Remove-Item Env:\KAKEN_CAPTURE_TAG -ErrorAction SilentlyContinue
    }

    if ($done) {
        Write-Host "[done] ${output}"
    } else {
        Write-Warning "[timeout] ${method}: ${output} was not produced within ${timeoutSec}s"
    }
}

Write-Host 'flame comparison capture finished.'
