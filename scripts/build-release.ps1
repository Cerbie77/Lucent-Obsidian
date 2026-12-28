# Lucent Obsidian release: the size-optimized exe (profile `dist`: opt-level "z", thin LTO, stripped), its NSIS
# installer LucentObsidian_<version>_x64-setup.exe and the installer's SHA-256.
#
#   powershell -ExecutionPolicy Bypass -File lucent-optimized\scripts\build-release.ps1
#
# -Sign also writes <setup>.sig (minisign, `npx tauri signer sign` with TAURI_SIGNING_PRIVATE_KEY[_PASSWORD] set, the
# same key as the Tauri Lucent) and latest.json, the feed of the in-app updater (an asset of the latest release).
# The same file, as latest.json of the Lucent repository's latest release, moves Lucent 2.x to Lucent Obsidian.
param(
    [switch]$SkipBuild,
    [switch]$Sign,
    [string]$Notes = "",
    [string]$MakeNsis = "",
    [string]$Repo = "Cerbie77/Lucent-Obsidian"
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$manifest = Join-Path $root "Cargo.toml"

$meta = cargo metadata --format-version 1 --no-deps --manifest-path $manifest | ConvertFrom-Json
$version = ($meta.packages | Where-Object name -eq "lucent-app").version
$target = $meta.target_directory

if (-not $SkipBuild) {
    cargo build --profile dist -p lucent-app --manifest-path $manifest
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
}
$exe = Join-Path $target "dist\lucent-obsidian.exe"
if (-not (Test-Path $exe)) { throw "$exe not found" }

# Optional Authenticode signing helper (runs automatically when SIGNTOOL_PFX_B64 is set).
function Invoke-AuthenticodeSign([string]$FilePath) {
    if (-not $env:SIGNTOOL_PFX_B64) { return }
    $signtool = Get-Command signtool -ErrorAction SilentlyContinue
    if (-not $signtool) {
        $signtool = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | Select-Object -First 1
    }
    if (-not $signtool) { Write-Warning "SIGNTOOL_PFX_B64 set but signtool.exe not found; skipping Authenticode signing."; return }
    $pfx = Join-Path ([IO.Path]::GetTempPath()) ("lucent-sign-" + [Guid]::NewGuid().ToString("N") + ".pfx")
    try {
        [IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($env:SIGNTOOL_PFX_B64))
        $ts = if ($env:SIGNTOOL_TIMESTAMP_URL) { $env:SIGNTOOL_TIMESTAMP_URL } else { "http://timestamp.digicert.com" }
        $signArgs = @("sign", "/f", $pfx, "/fd", "SHA256", "/tr", $ts, "/td", "SHA256")
        if ($env:SIGNTOOL_PFX_PASSWORD) { $signArgs += @("/p", $env:SIGNTOOL_PFX_PASSWORD) }
        $signArgs += $FilePath
        & $signtool.FullName @signArgs
        if ($LASTEXITCODE -ne 0) { throw "Authenticode signing failed for $FilePath" }
        Write-Host "authenticode signed $FilePath"
    } finally {
        Remove-Item -Force $pfx -ErrorAction Ignore
    }
}
Invoke-AuthenticodeSign $exe

if (-not $MakeNsis) {
    $found = Get-Command makensis -ErrorAction SilentlyContinue
    $MakeNsis = if ($found) { $found.Source } else { Join-Path $env:LOCALAPPDATA "tauri\NSIS\makensis.exe" }
}
if (-not (Test-Path $MakeNsis)) { throw "makensis not found (install NSIS 3 or pass -MakeNsis)" }

$outDir = Join-Path $target "dist\bundle\nsis"
New-Item -ItemType Directory -Force $outDir | Out-Null
$setup = Join-Path $outDir "LucentObsidian_${version}_x64-setup.exe"
& $MakeNsis /V2 /INPUTCHARSET UTF8 "/DVERSION=$version" "/DEXE=$exe" "/DOUTFILE=$setup" (Join-Path $root "packaging\nsis\installer.nsi")
if ($LASTEXITCODE -ne 0) { throw "makensis failed" }
Invoke-AuthenticodeSign $setup

$hash = (Get-FileHash $setup -Algorithm SHA256).Hash.ToLower()
Set-Content -Path "$setup.sha256" -Value "$hash  $(Split-Path $setup -Leaf)" -Encoding ascii -NoNewline

if ($Sign) {
    if (Get-Command tauri -ErrorAction SilentlyContinue) {
        tauri signer sign $setup
    } else {
        npx --yes @tauri-apps/cli signer sign $setup
    }
    if ($LASTEXITCODE -ne 0) { throw "signing failed (install Tauri CLI or set TAURI_SIGNING_PRIVATE_KEY)" }
    $name = Split-Path $setup -Leaf
    $feed = [ordered]@{
        version  = $version
        notes    = $Notes
        pub_date = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
        platforms = [ordered]@{
            "windows-x86_64" = [ordered]@{
                url       = "https://github.com/$Repo/releases/download/v$version/$name"
                signature = (Get-Content -Raw "$setup.sig").Trim()
                sha256    = $hash
            }
        }
    }
    # No BOM (Windows PowerShell's utf8 writes one, which the updater's JSON parser refuses).
    [IO.File]::WriteAllText((Join-Path $outDir "latest.json"), ($feed | ConvertTo-Json -Depth 4))
}

$exeKb = [math]::Round((Get-Item $exe).Length / 1KB)
$setupKb = [math]::Round((Get-Item $setup).Length / 1KB)
Write-Host "exe        $exe ($exeKb KB)"
Write-Host "installer  $setup ($setupKb KB)"
Write-Host "SHA-256    $hash"
