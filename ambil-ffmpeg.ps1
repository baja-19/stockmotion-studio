$ErrorActionPreference = 'Stop'
$base = 'https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1'
New-Item -ItemType Directory -Force "$PSScriptRoot\bin" | Out-Null
foreach ($n in 'ffmpeg', 'ffprobe') {
  $out = "$PSScriptRoot\bin\$n.exe"
  if (Test-Path $out) { continue }
  Write-Host "Mengunduh $n..."
  Invoke-WebRequest "$base/$n-win32-x64.gz" -OutFile "$out.gz" -UseBasicParsing
  $in = [IO.File]::OpenRead("$out.gz"); $gz = New-Object IO.Compression.GZipStream($in, [IO.Compression.CompressionMode]::Decompress)
  $f = [IO.File]::Create("$out.part"); $gz.CopyTo($f); $f.Close(); $gz.Close(); $in.Close()
  Move-Item "$out.part" $out; Remove-Item "$out.gz"
}
