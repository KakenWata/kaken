# build-registry.ps1 — リポジトリ内のプレビュー可能なアセットを走査し、
# video-viewer/data/assets.json と動画サムネイルを再生成する。
#
# 使い方（リポジトリルートから）:
#   powershell -File video-viewer/build-registry.ps1
#
# 動画サムネイル生成には PATH 上の ffmpeg が必要
# （なくても既存サムネイルは維持される）。
#
# 動作:
#   - captures/**/*.png|jpg|mp4 を走査（*_frames/ の生フレームは除外）。
#     captures/particles/ では同名 .mp4 がある静止画は動画側を優先する。
#   - ディレクトリ規約でカテゴリ自動判定:
#     captures/particles -> particles、captures/screens -> scenes、
#     captures/dragon_*.mp4 -> gameplay、captures/skill*.mp4 -> player-skills、
#     その他 -> other。
#   - assets.json に既にある手書きエントリの
#     description/tags/thumbnail/name は保持する。
#   - 新規ファイルには生成した id/name を付ける。
#   - サムネイルがない動画・画像は ffmpeg で生成する。

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot          # repo root
$viewer = $PSScriptRoot                            # video-viewer/
$registryPath = Join-Path $viewer "data\assets.json"
$thumbDir = Join-Path $viewer "thumbnails"
New-Item -ItemType Directory -Force -Path $thumbDir | Out-Null

# ---- load existing registry ----------------------------------------------
$existing = @{}
$existingByPath = @{}
if (Test-Path $registryPath) {
    foreach ($entry in (Get-Content $registryPath -Raw -Encoding UTF8 | ConvertFrom-Json).assets) {
        $existing[$entry.id] = $entry
        if ($entry.path) {
            $existingByPath[($entry.path -replace '\\', '/')] = $entry
        }
    }
}

# ---- scan captures/ --------------------------------------------------------
$assets = New-Object System.Collections.Generic.List[object]
$seenIds = @{}

function Get-Category([string]$rel) {
    $r = $rel -replace '\\', '/'
    if ($r -match '^captures/particles/') { return 'particles' }
    if ($r -match '^captures/screens/')    { return 'scenes' }
    if ($r -match '^captures/movement/')   { return 'player-movement' }
    if ($r -match '^captures/(parry|dodge)_') { return 'parry' }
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
    # 既知のキャプチャ名は日本語表示にする。未知のファイルは
    # ステムを区切り文字で割って先頭だけ大文字にしたフォールバック。
    $s = $stem -replace '^(\d+)_', ''
    switch -Regex ($s) {
        'dragon[_-]breath'     { return 'ドラゴン：ブレス' }
        'dragon[_-]charge'     { return 'ドラゴン：チャージ' }
        'dragon[_-]tail[_-]sweep' { return 'ドラゴン：尻尾払い' }
        'dragon[_-]bite'       { return 'ドラゴン：噛みつき' }
        'dragon[_-]swoop'      { return 'ドラゴン：急降下' }
        'hit[_-]ice'           { return 'ヒット：氷' }
        'hit[_-]player'        { return 'ヒット：プレイヤー' }
        '^skill$'              { return 'スキル' }
        'parry[_-]ring'        { return 'パリィリング' }
        '^guard$'              { return 'ガード' }
        'landing[_-]ring'      { return '着地リング' }
        '^debris$'             { return '破片' }
        '^breath$'             { return 'ブレス炎' }
        '^dust$'               { return '砂埃' }
        'title'                { return 'タイトル画面' }
        'battle'               { return 'バトルHUD' }
        'pause'                { return 'ポーズメニュー' }
        'settings'             { return '設定パネル' }
        'skill[_-]a'           { return 'スキルA：追尾する氷の剣' }
        'skill[_-]b'           { return 'スキルB：氷の波動' }
        '^walk$'               { return '歩行（足の接地確認）' }
        '^run$'                { return '走行（足の接地確認）' }
        '^jump$'               { return 'ジャンプ全体（離陸〜着地）' }
        '^land$'               { return '着地（接地瞬間の拡大確認）' }
    }
    return (($s -split '[_\- ]+' | ForEach-Object {
        if ($_.Length -eq 0) { return '' }
        $_.Substring(0,1).ToUpper() + $_.Substring(1)
    }) -join ' ')
}

$files = Get-ChildItem -Path (Join-Path $root 'captures') -Recurse -File |
    Where-Object {
        $relPath = $_.FullName.Substring($root.Length + 1) -replace '\\', '/'
        $keep = $true
        if ($relPath -match '(_frames|dragon_frames)/' -or
            $relPath -match '^captures/attack/') {
            # *_frames/ と captures/attack/ は動画化前の生フレーム連番
            # （中間生成物）なのでビューアには登録しない。
            $keep = $false
        } elseif ($relPath -match '^captures/particles/' -and
                  $_.Extension -in '.png', '.jpg', '.jpeg', '.gif', '.webp') {
            # 静止画は 01_hit_ice.png、動画は hit_ice.mp4 のように
            # 連番プレフィックスだけが違う命名なので、stem から番号を落として対応付ける。
            $videoStem = $_.BaseName -replace '^\d+_', ''
            $mp4 = Join-Path $_.DirectoryName ($videoStem + '.mp4')
            if (Test-Path $mp4) { $keep = $false }
        }
        $keep
    }

foreach ($f in $files) {
    $rel = $f.FullName.Substring($root.Length + 1) -replace '\\', '/'
    if ($existingByPath.ContainsKey($rel)) {
        $assets.Add($existingByPath[$rel])
        continue
    }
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
        description = "自動登録されたキャプチャアセット。"
        tags        = @()
    }
    # 動画・画像ともグリッド用に縮小サムネイルを生成する
    # （原寸PNGは数MBありモバイルで重いため）。
    $thumb = "thumbnails/$id.jpg"
    $entry.thumbnail = $thumb
    if ($type -eq 'video') {
        $entry['description'] = "ゲームプレイのキャプチャ動画（自動登録）。"
    }
    $assets.Add([pscustomobject]$entry)
}

# ---- preserve registry entries whose files are outside captures/ -----------
foreach ($k in $existing.Keys) {
    $e = $existing[$k]
    $existingRel = if ($e.path) { $e.path -replace '\\', '/' } else { '' }
    if ($existingRel -match '^captures/') { continue }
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
    # mjpeg エンコーダは full-range YUV (yuvj*) を要求するため format を明示。
    & ffmpeg -y -ss 1 -i $src -frames:v 1 -vf 'scale=640:-2,format=yuvj420p' $thumbPath -loglevel error
    if ($LASTEXITCODE -eq 0) { Write-Host "thumbnail: $thumbRel" }
}

# ---- record capture timestamps --------------------------------------------
# captures/ 配下のファイル更新日時を「リキャプチャ日時」として
# assets.json の captured_at に記録し、ビューアに表示する。
foreach ($a in $assets) {
    if (-not $a.path) { continue }
    $rel = $a.path -replace '\\', '/'
    if ($rel -notmatch '^captures/') { continue }
    $src = Join-Path $root ($rel -replace '/', '\')
    if (-not (Test-Path $src)) { continue }
    $mtime = (Get-Item $src).LastWriteTime
    $a | Add-Member -NotePropertyName captured_at `
        -NotePropertyValue $mtime.ToString('yyyy-MM-dd HH:mm') -Force
}

# ---- write registry --------------------------------------------------------
$out = [ordered]@{ assets = $assets }
$out | ConvertTo-Json -Depth 6 | Set-Content -Path $registryPath -Encoding UTF8
Write-Host "Wrote $($assets.Count) assets -> $registryPath"
