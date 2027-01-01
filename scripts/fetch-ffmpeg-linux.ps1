#requires -Version 5.1
<#
.SYNOPSIS
  Downloads the Linux x86_64 FFmpeg build used by the fnOS package.
.DESCRIPTION
  The binary comes from the imageio-ffmpeg 0.8.2 wheel on PyPI
  (ffmpeg-linux-x86_64-v9.0.2, GPLv3 build). The wheel is verified against its
  published SHA-256 before extraction. The binary is not committed to Git.
#>
param(
    [string]$WheelUrl = 'https://pypi.tuna.tsinghua.edu.cn/packages/5d/14/3b70aad546d18016d41ab45f41046ea0ab857a9b353fdf12f3f07a7a6f15/imageio_ffmpeg-0.8.2-py3-none-manylinux_2_28_x86_64.whl'
)
$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$destDir = Join-Path $root 'fnos\biliextract\app'
$dest = Join-Path $destDir 'ffmpeg'
$expectedWheelHash = '4749aa8d7c46c0c194373e97d0dba0b8cee66cd1c4fcea84a91ac37d46f79dc1'
$expectedBinaryHash = '0d709a0bed1a43f24cd2c420878c63afea4580671b6949ad19ed124572f3bc3d'

New-Item -ItemType Directory -Force -Path $destDir | Out-Null

if (Test-Path -LiteralPath $dest) {
    $existingHash = (Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($existingHash -eq $expectedBinaryHash) {
        Write-Host "FFmpeg already present: $dest"
        exit 0
    }
}

$tmp = Join-Path $env:TEMP ('biliextract-ffmpeg-linux-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
try {
    $wheel = Join-Path $tmp 'imageio_ffmpeg-0.8.2-py3-none-manylinux_2_28_x86_64.whl'
    Write-Host 'Downloading imageio-ffmpeg 0.8.2 Linux wheel (FFmpeg 9.0.2)...'
    Invoke-WebRequest -Uri $WheelUrl -OutFile $wheel -UseBasicParsing

    $wheelHash = (Get-FileHash -LiteralPath $wheel -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($wheelHash -ne $expectedWheelHash) {
        throw "Wheel SHA-256 mismatch: got $wheelHash"
    }

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [System.IO.Compression.ZipFile]::OpenRead($wheel)
    try {
        $entry = $zip.Entries |
            Where-Object { $_.FullName -match '^imageio_ffmpeg/binaries/ffmpeg-linux-x86_64-v[0-9.]+$' } |
            Select-Object -First 1
        if (-not $entry) { throw 'The Linux x86_64 ffmpeg binary was not found in the wheel.' }
        [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $dest, $true)
    }
    finally {
        $zip.Dispose()
    }

    $binaryHash = (Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($binaryHash -ne $expectedBinaryHash) {
        Remove-Item -LiteralPath $dest -Force -ErrorAction SilentlyContinue
        throw "Extracted FFmpeg SHA-256 mismatch: got $binaryHash"
    }
    Write-Host "Saved Linux FFmpeg 9.0.2 to $dest"
}
finally {
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
