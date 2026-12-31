$ErrorActionPreference = 'Stop'
$base = 'https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1'
# SHA-256 berkas .gz asli dari rilis b6.1.1. Ubah bersama $base.
$sha = @{
  ffmpeg  = '8883a3dffbd0a16cf4ef95206ea05283f78908dbfb118f73c83f4951dcc06d77'
  ffprobe = 'f309e6223ad89d2fe54bccd420a7709b66fd27540674e92309578ed491a43c8d'
}
New-Item -ItemType Directory -Force "$PSScriptRoot\bin" | Out-Null
foreach ($n in 'ffmpeg', 'ffprobe') {
  $out = "$PSScriptRoot\bin\$n.exe"
  if (Test-Path $out) { continue }
  Write-Host "Mengunduh $n..."
  Invoke-WebRequest "$base/$n-win32-x64.gz" -OutFile "$out.gz" -UseBasicParsing
  $got = (Get-FileHash "$out.gz" -Algorithm SHA256).Hash
  if ($got -ne $sha[$n]) { Remove-Item "$out.gz"; throw "Checksum $n tidak cocok, berkas ditolak. Coba unduh ulang. Didapat: $got" }
  $in = [IO.File]::OpenRead("$out.gz"); $gz = New-Object IO.Compression.GZipStream($in, [IO.Compression.CompressionMode]::Decompress)
  $f = [IO.File]::Create("$out.part"); $gz.CopyTo($f); $f.Close(); $gz.Close(); $in.Close()
  Move-Item "$out.part" $out; Remove-Item "$out.gz"
}
