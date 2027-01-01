#requires -Version 5.1
<#
.SYNOPSIS
  Builds the unsigned BiliExtract fnOS package (.fpk).
.DESCRIPTION
  Prerequisites on PATH: Rust with the x86_64-unknown-linux-musl target,
  cargo-zigbuild, Zig 0.13.x, and fnpack 1.3.x. The script cross-compiles the
  server, fetches the bundled Linux FFmpeg if needed, and runs fnpack.
  The output is dist\BiliExtract-v<version>-fnos-x86.fpk and is unsigned,
  for local installation only.
#>
param(
    [switch]$SkipBuild,
    [switch]$SkipFfmpeg,
    [string]$FnpackPath = 'fnpack'
)
$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$project = Join-Path $root 'fnos\biliextract'
$app = Join-Path $project 'app'
$serverDest = Join-Path $app 'biliextract-server'
$ffmpegDest = Join-Path $app 'ffmpeg'

$manifest = Get-Content -LiteralPath (Join-Path $project 'manifest') -Encoding utf8
$versionMatch = [regex]::Match(($manifest -join "`n"), '(?m)^\s*version\s*=\s*(\S+)\s*$')
if (-not $versionMatch.Success) { throw 'Could not read version from fnos/biliextract/manifest.' }
$version = $versionMatch.Groups[1].Value

if (-not $SkipBuild) {
    Push-Location $root
    try {
        Write-Host 'Cross-compiling biliextract-server for x86_64-unknown-linux-musl...'
        & cargo zigbuild --no-default-features --bin biliextract-server --target x86_64-unknown-linux-musl --release
        if ($LASTEXITCODE -ne 0) { throw 'cargo zigbuild failed.' }
        $builtServer = Join-Path $root 'target\x86_64-unknown-linux-musl\release\biliextract-server'
        if (-not (Test-Path -LiteralPath $builtServer)) {
            throw "Cross-compiled server was not found at $builtServer"
        }
        Copy-Item -LiteralPath $builtServer -Destination $serverDest -Force
    }
    finally {
        Pop-Location
    }
}
elseif (-not (Test-Path -LiteralPath $serverDest)) {
    throw 'fnos/biliextract/app/biliextract-server is missing; run without -SkipBuild first.'
}

if (-not $SkipFfmpeg -and -not (Test-Path -LiteralPath $ffmpegDest)) {
    & (Join-Path $PSScriptRoot 'fetch-ffmpeg-linux.ps1')
    if ($LASTEXITCODE -ne 0) { throw 'fetch-ffmpeg-linux.ps1 failed.' }
}
if (-not (Test-Path -LiteralPath $ffmpegDest)) {
    throw 'fnos/biliextract/app/ffmpeg is missing; run fetch-ffmpeg-linux.ps1 first.'
}

# Keep the license bundle inside the package in sync with the repository root.
$licenses = Join-Path $app 'licenses'
New-Item -ItemType Directory -Force -Path $licenses | Out-Null
Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination (Join-Path $licenses 'LICENSE-MITNC-1.1.txt') -Force
Copy-Item -LiteralPath (Join-Path $root 'THIRD_PARTY_NOTICES.md') -Destination (Join-Path $licenses 'THIRD_PARTY_NOTICES.md') -Force

if (Test-Path -LiteralPath $FnpackPath) {
    $fnpack = $FnpackPath
}
else {
    $command = Get-Command $FnpackPath -ErrorAction SilentlyContinue
    if (-not $command) { throw "fnpack was not found: $FnpackPath. Pass -FnpackPath." }
    $fnpack = $command.Source
}

$dist = Join-Path $root 'dist'
$packDir = Join-Path $dist 'fnos-pack'
New-Item -ItemType Directory -Force -Path $packDir | Out-Null
$oldFpk = Join-Path $packDir 'biliextract.fpk'
if (Test-Path -LiteralPath $oldFpk) { Remove-Item -LiteralPath $oldFpk -Force }

Push-Location $packDir
try {
    & $fnpack build --nosign --directory $project
    if ($LASTEXITCODE -ne 0) { throw 'fnpack build failed.' }
}
finally {
    Pop-Location
}

$builtFpk = Join-Path $packDir 'biliextract.fpk'
if (-not (Test-Path -LiteralPath $builtFpk)) { throw 'fnpack did not produce biliextract.fpk.' }
$target = Join-Path $dist ("BiliExtract-v{0}-fnos-x86.fpk" -f $version)
Move-Item -LiteralPath $builtFpk -Destination $target -Force
Write-Host "Built unsigned fnOS package: $target"
