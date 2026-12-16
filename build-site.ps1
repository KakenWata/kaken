# build-site.ps1 — Vercelデプロイ用の site/ を再生成する。
#
# video-viewer/ の中身に加え、data/assets.json が参照する
# captures/・assets/ 配下のメディアだけを site/ へコピーする
# （生フレーム連番など未参照ファイルは含めない）。
#
# Usage (from repo root):
#   powershell -ExecutionPolicy Bypass -File build-site.ps1

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$viewer = Join-Path $root "video-viewer"
$site = Join-Path $root "site"

# site/ を作り直す
if (Test-Path $site) { Remove-Item -Recurse -Force $site }
New-Item -ItemType Directory -Force -Path $site | Out-Null

# ビューア本体（index.html / style.css / script.js / data / thumbnails）
Copy-Item -Recurse -Force (Join-Path $viewer "*" ) $site

# assets.json が参照するメディアのみコピー
$registry = Get-Content (Join-Path $viewer "data\assets.json") -Raw -Encoding UTF8 |
    ConvertFrom-Json
$paths = $registry.assets |
    Where-Object { $_.path } |
    ForEach-Object { $_.path } |
    Sort-Object -Unique

foreach ($rel in $paths) {
    $src = Join-Path $root ($rel -replace '/', '\')
    if (-not (Test-Path $src)) {
        Write-Warning "missing asset: $rel"
        continue
    }
    $dst = Join-Path $site ($rel -replace '/', '\')
    New-Item -ItemType Directory -Force -Path (Split-Path $dst) | Out-Null
    Copy-Item -Force $src $dst
}

Write-Host "site/ rebuilt: $($paths.Count) media files"
