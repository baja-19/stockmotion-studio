$ErrorActionPreference = 'Stop'
# PowerShell 5.1 dapat memperlambat unduhan saat progress bawaan aktif.
# Kemajuan unduhan ditampilkan oleh curl.exe --progress-bar di bawah.
$ProgressPreference = 'SilentlyContinue'
$base = 'https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1'
# SHA-256 berkas .gz asli dari rilis b6.1.1. Ubah bersama $base dan nama folder cache.
$sha = @{
  ffmpeg  = '8883a3dffbd0a16cf4ef95206ea05283f78908dbfb118f73c83f4951dcc06d77'
  ffprobe = 'f309e6223ad89d2fe54bccd420a7709b66fd27540674e92309578ed491a43c8d'
}
# Unduhan disimpan di luar folder aplikasi agar versi baru tidak mengunduh ulang.
$cache = Join-Path $env:LOCALAPPDATA 'StockMotion\ffmpeg-b6.1.1'
New-Item -ItemType Directory -Force "$PSScriptRoot\bin", $cache | Out-Null
foreach ($n in 'ffmpeg', 'ffprobe') {
  $out = "$PSScriptRoot\bin\$n.exe"
  if (Test-Path $out) { continue }
  $gz = Join-Path $cache "$n.gz"
  if ((Test-Path $gz) -and ((Get-FileHash $gz -Algorithm SHA256).Hash -ne $sha[$n])) { Remove-Item $gz }
  if (-not (Test-Path $gz)) {
    foreach ($ke in 1..3) {
      try {
        Write-Host "Mengunduh $n (percobaan $ke dari 3)..."
        # curl.exe menampilkan kemajuan, dan menyerah bila sambungan macet 60 detik.
        curl.exe -L --fail --progress-bar --connect-timeout 30 --speed-limit 1000 --speed-time 60 -o "$gz.part" "$base/$n-win32-x64.gz"
        if ($LASTEXITCODE -ne 0) { throw "Unduhan $n terputus (curl $LASTEXITCODE)." }
        $got = (Get-FileHash "$gz.part" -Algorithm SHA256).Hash
        if ($got -ne $sha[$n]) { throw "Checksum $n tidak cocok, berkas ditolak. Coba unduh ulang. Didapat: $got" }
        Move-Item "$gz.part" $gz -Force
        break
      } catch {
        if (Test-Path "$gz.part") { Remove-Item "$gz.part" }
        if ($ke -eq 3) { throw }
        Write-Host "$_ Mencoba lagi..."
        Start-Sleep -Seconds (5 * $ke)
      }
    }
  }
  $in = [IO.File]::OpenRead($gz); $zip = New-Object IO.Compression.GZipStream($in, [IO.Compression.CompressionMode]::Decompress)
  $f = [IO.File]::Create("$out.part"); $zip.CopyTo($f); $f.Close(); $zip.Close(); $in.Close()
  Move-Item "$out.part" $out -Force
}
