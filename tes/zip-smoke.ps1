param(
  [Parameter(Mandatory = $true)][string]$Version,
  [Parameter(Mandatory = $true)][string]$DestinationRoot
)

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$archiveName = "StockMotion-Studio-v$Version-windows-x64.zip"
$archive = Join-Path $repo "dist\$archiveName"
$checksumFile = "$archive.sha256"

function Assert([bool]$Condition, [string]$Message) {
  if (-not $Condition) { throw $Message }
}

Assert (Test-Path -LiteralPath $archive -PathType Leaf) "ZIP rilis tidak ditemukan: $archive"
Assert (Test-Path -LiteralPath $checksumFile -PathType Leaf) "File checksum ZIP tidak ditemukan: $checksumFile"
Assert (-not (Test-Path -LiteralPath $DestinationRoot)) "Folder uji sudah ada; tidak akan ditimpa: $DestinationRoot"

$checksumLine = (Get-Content -LiteralPath $checksumFile -Raw).Trim()
$expectedHash = ($checksumLine -split '\s+')[0].ToLowerInvariant()
$actualHash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
Assert ($expectedHash -match '^[0-9a-f]{64}$') 'Format SHA-256 ZIP tidak valid'
Assert ($actualHash -eq $expectedHash) "Checksum ZIP tidak cocok. Diharapkan $expectedHash, diperoleh $actualHash"
Write-Output "LULUS W-16 checksum ZIP: $actualHash"

New-Item -ItemType Directory -Path $DestinationRoot -Force | Out-Null
Expand-Archive -LiteralPath $archive -DestinationPath $DestinationRoot
$package = Join-Path $DestinationRoot "StockMotion-Studio-v$Version-windows-x64"
$exe = Join-Path $package 'bin\StockMotion.exe'

foreach ($relative in @(
  'JALANKAN.bat',
  'PASANG-FFMPEG.bat',
  'CEK-VIDEO.bat',
  'UJI-LAPTOP.bat',
  'ambil-ffmpeg.ps1',
  'BACA-DULU.md',
  'bin\StockMotion.exe',
  'contoh\gelombang.html'
)) {
  Assert (Test-Path -LiteralPath (Join-Path $package $relative) -PathType Leaf) "File paket tidak ada: $relative"
}
Write-Output 'LULUS W-16 ekstrak ZIP ke folder dengan spasi dan file inti ditemukan'

# Jalankan installer FFmpeg dari hasil ekstraksi ZIP, bukan dari folder repo.
# Cache LOCALAPPDATA yang dibuat pada langkah CI sebelumnya seharusnya digunakan.
try {
  $downloadOutput = (& (Join-Path $package 'ambil-ffmpeg.ps1') 2>&1 | Out-String)
}
catch {
  throw ("Skrip FFmpeg dari ZIP gagal: " + $_ + [Environment]::NewLine + $downloadOutput)
}
$bin = Join-Path $package 'bin'
$ffmpeg = Join-Path $bin 'ffmpeg.exe'
$ffprobe = Join-Path $bin 'ffprobe.exe'
Assert (Test-Path -LiteralPath $ffmpeg -PathType Leaf) 'ffmpeg.exe tidak terpasang di folder hasil ekstrak'
Assert (Test-Path -LiteralPath $ffprobe -PathType Leaf) 'ffprobe.exe tidak terpasang di folder hasil ekstrak'
$env:PATH = "$bin;$env:PATH"
# Tampung seluruh output sebelum mengambil baris pertama. Select-Object -First 1
# langsung pada proses native dapat menutup pipe terlalu cepat dan mengubah exit code.
$ffmpegOutput = & $ffmpeg -version 2>&1
$ffmpegExit = $LASTEXITCODE
$ffmpegVersion = ([string](@($ffmpegOutput)[0])).Trim()
Assert ($ffmpegExit -eq 0 -and $ffmpegVersion -match 'ffmpeg version') "FFmpeg dari paket tidak dapat dijalankan (exit $ffmpegExit): $ffmpegVersion"
Write-Output "LULUS W-16 FFmpeg dari ZIP: $ffmpegVersion"

$outDir = Join-Path $DestinationRoot 'hasil render dari paket'
$workDir = Join-Path $DestinationRoot 'kerja render dari paket'
New-Item -ItemType Directory -Path $outDir -Force | Out-Null
$sample = Join-Path $package 'contoh\gelombang.html'

# Render kecil agar smoke test cepat, tetapi memakai binary dan contoh yang benar-benar ada di ZIP.
$renderOutput = (& $exe cli $sample --res 640x360 --fps 5 --durasi 2 --worker 1 --cpu --out $outDir --kerja $workDir 2>&1 | Out-String)
$renderExit = $LASTEXITCODE
Assert ($renderExit -eq 0) ("StockMotion.exe cli gagal merender contoh dari ZIP (exit $renderExit): " + $renderOutput)
Assert ($renderOutput -match 'SELESAI') ("CLI tidak mengonfirmasi render selesai: " + $renderOutput)

$video = Get-ChildItem -LiteralPath $outDir -Filter '*.mp4' -File | Select-Object -First 1
Assert ($null -ne $video) 'Render dari ZIP tidak menghasilkan MP4'
$probeOutput = (& $ffprobe -v error -select_streams v:0 -count_frames -show_entries stream=width,height,nb_read_frames -of json $video.FullName | Out-String)
Assert ($LASTEXITCODE -eq 0) "ffprobe gagal memeriksa MP4 dari ZIP: $probeOutput"
$probe = $probeOutput | ConvertFrom-Json
$stream = @($probe.streams)[0]
Assert ($null -ne $stream) 'Stream video tidak ditemukan dalam MP4'
Assert ([int]$stream.width -eq 640 -and [int]$stream.height -eq 360) "Resolusi hasil ZIP salah: $($stream.width)x$($stream.height)"
Assert ([int]$stream.nb_read_frames -eq 10) "Jumlah frame hasil ZIP salah: $($stream.nb_read_frames), diharapkan 10"
Write-Output "LULUS W-16 render ZIP: $($video.Name), 640x360, 10 frame"
Write-Output 'W-16 ZIP SMOKE PASS'
