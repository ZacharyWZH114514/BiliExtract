#requires -Version 5.1
<#
.SYNOPSIS
  Downloads the FFmpeg "essentials" Windows build and places ffmpeg.exe in assets/bin.
.DESCRIPTION
  The release build embeds assets/bin/ffmpeg.exe into BiliExtract.exe via include_bytes!.
  This script only fetches the muxer binary; it is not redistributed through this repository.
#>
$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$destDir = Join-Path $root 'assets\bin'
$dest = Join-Path $destDir 'ffmpeg.exe'
New-Item -ItemType Directory -Force -Path $destDir | Out-Null

$url = 'https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip'
$tmp = Join-Path $env:TEMP ("biliextract-ffmpeg-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null

try {
    $zip = Join-Path $tmp 'ffmpeg.zip'
    Write-Host 'Downloading FFmpeg essentials build...'
    Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing
    Write-Host 'Extracting ffmpeg.exe...'
    Expand-Archive -LiteralPath $zip -DestinationPath (Join-Path $tmp 'extract') -Force
    $exe = Get-ChildItem (Join-Path $tmp 'extract') -Recurse -Filter 'ffmpeg.exe' |
        Select-Object -First 1
    if (-not $exe) { throw 'ffmpeg.exe was not found in the downloaded archive.' }
    Copy-Item -LiteralPath $exe.FullName -Destination $dest -Force
    & $dest -hide_banner -version | Select-Object -First 1
    Write-Host "Saved to $dest"
}
finally {
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
