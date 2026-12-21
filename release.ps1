# kaken リリーススクリプト
# 使い方:
#   .\release.ps1                 # patch を上げてリリース (1.3.5 -> 1.3.6)
#   .\release.ps1 -Bump minor     # minor を上げる (1.3.5 -> 1.4.0)
#   .\release.ps1 -Bump major     # major を上げる (1.3.5 -> 2.0.0)
#   .\release.ps1 -Bump none      # バージョン据え置きでリリース
#   .\release.ps1 -SkipBuild      # ビルドしない (既存exeをそのままリリース)
#   .\release.ps1 -SkipCommit     # gitコミット/タグ/push を作らない
#   .\release.ps1 -SkipPush       # push しない (ローカルのコミット+タグのみ)
#
# GitHub Release は .github/workflows/release.yml が v* タグの push を
# 検知して自動作成する（kaken-windows-vX.Y.Z.zip を添付）。
# かつては末尾で `gh release create` していたが、CIと二重になる上、
# gh が PATH に無い環境では失敗していたため廃止した。
param(
    [ValidateSet('patch', 'minor', 'major', 'none')]
    [string]$Bump = 'patch',
    [switch]$SkipBuild,
    [switch]$SkipCommit,
    [switch]$SkipPush
)

$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

# Windows PowerShell 5.1 の Get-Content/Set-Content は BOM 無し UTF-8 を
# システムANSI(日本語環境ではCP932)として読み書きするため、日本語コメントを
# 含む Cargo.toml/Cargo.lock が文字化けする。明示的に UTF-8 で読み書きする。
$script:Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
function Read-Utf8File([string]$Path) {
    return [System.IO.File]::ReadAllText($Path, [System.Text.Encoding]::UTF8)
}
function Write-Utf8File([string]$Path, [string]$Content) {
    [System.IO.File]::WriteAllText($Path, $Content, $script:Utf8NoBom)
}

# --- 1. Cargo.toml の version を更新 -------------------------------------
$tomlPath = 'Cargo.toml'
$toml = Read-Utf8File $tomlPath
if ($toml -notmatch '(?m)^version\s*=\s*"(\d+)\.(\d+)\.(\d+)"') {
    throw "Cargo.toml に version = ""x.y.z"" が見つかりません"
}
$major = [int]$Matches[1]
$minor = [int]$Matches[2]
$patch = [int]$Matches[3]

if ($Bump -ne 'none') {
    switch ($Bump) {
        'major' { $major++; $minor = 0; $patch = 0 }
        'minor' { $minor++; $patch = 0 }
        'patch' { $patch++ }
    }
    $newVersion = "$major.$minor.$patch"
    # ^version にアンカーしているので [package] の行だけにマッチする
    # （依存クレートの `name = { version = "..." }` は行頭が name のため除外）。
    $toml = [regex]::Replace(
        $toml,
        '(?m)^version\s*=\s*"\d+\.\d+\.\d+"',
        "version = `"$newVersion`""
    )
    Write-Utf8File $tomlPath $toml
    Write-Host "[release] version -> $newVersion" -ForegroundColor Cyan
} else {
    $newVersion = "$major.$minor.$patch"
}

# Cargo.lock 側の自パッケージ version も同期（cargo build が更新するが念のため）
$lockPath = 'Cargo.lock'
if (Test-Path $lockPath) {
    $lock = Read-Utf8File $lockPath
    $lock = [regex]::Replace(
        $lock,
        '(name = "kaken"\s*\r?\nversion = ")\d+\.\d+\.\d+(")',
        "`${1}$newVersion`${2}"
    )
    Write-Utf8File $lockPath $lock
}

$tag = "v$newVersion"
Write-Host "[release] tag = $tag" -ForegroundColor Cyan

# --- 2. ビルド ------------------------------------------------------------
if (-not $SkipBuild) {
    Write-Host "[release] cargo build --profile maxperf ..." -ForegroundColor Cyan
    # maxperf = fat LTO + codegen-units=1（最高性能・低速）。
    # 日常の cargo build --release は thin LTO で高速なまま。
    # --no-default-features で inspector と embed-assets を切り、
    # assets 埋め込みのコンパイルコストを省く（成果物は CI が別途ビルドする）。
    cargo build --profile maxperf --no-default-features --locked
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
}

$exe = 'target\maxperf\kaken.exe'
if (-not (Test-Path $exe)) { throw "$exe が見つかりません" }

# --- 2.5 コード署名（任意）-------------------------------------------------
# KAKEN_SIGN_PFX / KAKEN_SIGN_THUMBPRINT 等が設定されている時だけ
# tools/sign-exe.ps1 で Authenticode 署名する。未設定ならスキップ。
& "$PSScriptRoot\tools\sign-exe.ps1" -ExePath $exe
if ($LASTEXITCODE -ne 0) { throw "sign-exe.ps1 failed" }

# --- 3. git コミット + タグ + push ---------------------------------------
if (-not $SkipCommit) {
    # 現在のブランチの全変更をまとめてコミット（バージョン更新 + 作業中の差分）
    git add -A
    # -Bump none で差分が無い場合でもリリース用コミットを残せるよう --allow-empty
    git commit --allow-empty -m "release $tag"
    if ($LASTEXITCODE -ne 0) { throw "git commit failed" }
    git tag $tag
    if ($LASTEXITCODE -ne 0) { throw "git tag failed (既に存在する可能性)" }
    Write-Host "[release] committed + tagged $tag" -ForegroundColor Green

    if (-not $SkipPush) {
        Write-Host "[release] git push ..." -ForegroundColor Cyan
        git push
        if ($LASTEXITCODE -ne 0) { throw "git push failed" }
        git push origin $tag
        if ($LASTEXITCODE -ne 0) { throw "git push tag failed" }
        Write-Host "[release] pushed" -ForegroundColor Green
    } else {
        Write-Host "[release] skip push" -ForegroundColor DarkGray
    }
} else {
    Write-Host "[release] skip commit/tag/push" -ForegroundColor DarkGray
}

# --- 4. GitHub Release ----------------------------------------------------
# release.yml (GitHub Actions) が v* タグ push で自動作成するため、
# ここでは何もしない。-SkipPush 時はリモートにタグが無いので CI は走らず、
# Release も作られない（その場合は手動で gh release create すること）。
if ($SkipPush) {
    Write-Host "[release] push をスキップしたため GitHub Release は作られません" -ForegroundColor DarkGray
    Write-Host "[release] 後で push するか: gh release create $tag $exe --title `"kaken $tag`"" -ForegroundColor DarkGray
} else {
    Write-Host "[release] GitHub Release は Actions が自動作成します (release.yml)" -ForegroundColor DarkGray
}
Write-Host "[release] done: $tag" -ForegroundColor Green
