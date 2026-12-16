# build-registry.ps1 — scan the repository for previewable assets and
# regenerate video-viewer/data/assets.json + video thumbnails.
#
# Usage (from repo root):
#   powershell -File video-viewer/build-registry.ps1
#
# Requires ffmpeg on PATH for video thumbnail generation (optional; videos
# without ffmpeg keep their existing thumbnail or none).
#
# Behavior:
#   - Scans captures/**/*.png|jpg|mp4 (skips *_frames/ raw-frame dirs).
#   - Maps directories to categories: captures/particles -> particles,
#     captures/screens -> scenes, captures/dragon_*.mp4 -> gameplay,
#     captures/skill*.mp4 -> player-skills, everything else -> other.
#   - Keeps hand-written entries already present in assets.json
#     (description/tags/thumbnail/name are preserved for known ids).
#   - Adds newly found files with generated ids/names.
#   - Generates thumbnails/<id>.jpg for videos that lack one (ffmpeg).

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot          # repo root
$viewer = $PSScriptRoot                            # video-viewer/
$registryPath = Join-Path $viewer "data\assets.json"
$thumbDir = Join-Path $viewer "thumbnails"
New-Item -ItemType Directory -Force -Path $thumbDir | Out-Null

# ---- load existing registry ----------------------------------------------
$existing = @{}
if (Test-Path $registryPath) {
    $existing = ((Get-Content $registryPath -Raw | ConvertFrom-Json).assets |
        ForEach-Object { @{ $_.id = $_ } })
}

# ---- scan captures/ --------------------------------------------------------
$assets = New-Object System.Collections.Generic.List[object]
$seenIds = @{}

function Get-Category([string]$rel) {
    $r = $rel -replace '\\', '/'
    if ($r -match '^captures/particles/') { return 'particles' }
    if ($r -match '^captures/screens/')    { return 'scenes' }
    if ($r -match '^captures/dragon_')    { return 'gameplay' }
    if ($r -match '^captures/skill')      { return 'player-skills' }
    return 'other'
}

function Get-Type([string]$ext) {
    switch ($ext) {
        { $_ -in '.mp4', '.webm', '.mov' } { return 'video' }
        { $_ -in '.png', '.jpg', '.jpeg', '.gif', '.webp' } { return 'image' }
        default { return 'file' }
    }
}

function Pretty-Name([string]$stem) {
    # frame_0001 -> skipped earlier; dragon_tail_sweep -> "Dragon Tail Sweep"
    $s = $stem -replace '^(\d+)_', ''
    return (($s -split '[_\- ]+' | ForEach-Object {
        if ($_.Length -eq 0) { return '' }
        $_.Substring(0,1).ToUpper() + $_.Substring(1)
    }) -join ' ')
}

$files = Get-ChildItem -Path (Join-Path $root 'captures') -Recurse -File |
    Where-Object { $_.FullName -notmatch '(_frames|dragon_frames)[\\/]' }

foreach ($f in $files) {
    $rel = $f.FullName.Substring($root.Length + 1) -replace '\\', '/'
    $ext = $f.Extension.ToLower()
    $type = Get-Type $ext
    if ($type -eq 'file') { continue }

    $stem = [IO.Path]::GetFileNameWithoutExtension($f.Name)
    $id = ($rel -replace '\.(mp4|webm|mov|png|jpe?g|gif|webp)$', '' -replace '[\\/]', '-' -replace '_', '-')
    if ($seenIds.ContainsKey($id)) { $id = "$id-2" }
    $seenIds[$id] = $true

    if ($existing.ContainsKey($id)) {
        $assets.Add($existing[$id])
        continue
    }

    $entry = [ordered]@{
        id          = $id
        name        = Pretty-Name $stem
        category    = Get-Category $rel
        type        = $type
        path        = $rel
        description = "Auto-registered capture asset."
        tags        = @()
    }
    # 動画・画像ともグリッド用に縮小サムネイルを生成する
    # （原寸PNGは数MBありモバイルで重いため）。
    $thumb = "thumbnails/$id.jpg"
    $entry.thumbnail = $thumb
    if ($type -eq 'video') {
        $entry['description'] = "Gameplay capture video (auto-registered)."
    }
    $assets.Add([pscustomobject]$entry)
}

# ---- preserve registry entries whose files are outside captures/ -----------
foreach ($k in $existing.Keys) {
    $e = $existing[$k]
    if (-not ($assets | Where-Object { $_.id -eq $k })) {
        $assets.Add($e)
    }
}

# ---- generate missing video thumbnails ------------------------------------
$ffmpeg = Get-Command ffmpeg -ErrorAction SilentlyContinue
foreach ($a in $assets) {
    if ($a.type -notin @('video', 'image')) { continue }
    $thumbRel = $a.thumbnail
    if (-not $thumbRel) { continue }
    $thumbPath = Join-Path $viewer ($thumbRel -replace '/', '\')
    if (Test-Path $thumbPath) { continue }
    if (-not $ffmpeg) { Write-Warning "ffmpeg not found; skipping thumbnail for $($a.id)"; continue }
    $src = Join-Path $root ($a.path -replace '/', '\')
    & ffmpeg -y -ss 1 -i $src -frames:v 1 -vf 'scale=640:-2' $thumbPath -loglevel error
    if ($LASTEXITCODE -eq 0) { Write-Host "thumbnail: $thumbRel" }
}

# ---- write registry --------------------------------------------------------
$out = [ordered]@{ assets = $assets }
$out | ConvertTo-Json -Depth 6 | Set-Content -Path $registryPath -Encoding UTF8
Write-Host "Wrote $($assets.Count) assets -> $registryPath"
