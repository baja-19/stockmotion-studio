param(
  [Parameter(Mandatory = $true)][string]$AppDirectory
)

$ErrorActionPreference = 'Stop'
$exe = Join-Path $AppDirectory 'bin\StockMotion.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "StockMotion.exe tidak ditemukan: $exe" }
if (-not (Test-Path -LiteralPath (Join-Path $AppDirectory 'bin\ffmpeg.exe') -PathType Leaf)) {
  throw 'ffmpeg.exe tidak tersedia di paket hasil ekstrak'
}

# Tauri/WebView2 memerlukan FFmpeg berada di PATH, sama seperti saat JALANKAN.bat dipakai.
$env:PATH = "$(Join-Path $AppDirectory 'bin');$env:PATH"
$process = Start-Process -FilePath $exe -PassThru -WorkingDirectory $AppDirectory
$handleFound = $false

try {
  Write-Output "W-17 mulai StockMotion.exe PID $($process.Id)"
  for ($i = 0; $i -lt 60; $i++) {
    Start-Sleep -Milliseconds 500
    $current = Get-Process -Id $process.Id -ErrorAction SilentlyContinue
    if ($null -eq $current) { throw 'Aplikasi keluar sebelum jendela muncul' }
    $current.Refresh()
    if ($current.MainWindowHandle -ne [IntPtr]::Zero) {
      $handleFound = $true
      Write-Output "WINDOW_HANDLE=$($current.MainWindowHandle)"
      Write-Output "WINDOW_TITLE=$($current.MainWindowTitle)"
      if ($current.MainWindowTitle -notmatch '^StockMotion Studio ') {
        throw "Judul jendela tidak sesuai: $($current.MainWindowTitle)"
      }
      break
    }
  }

  if (-not $handleFound) { throw 'Jendela utama tidak muncul dalam 30 detik' }
  Write-Output 'LULUS W-17 jendela asli Tauri muncul dengan judul aplikasi'
}
finally {
  $current = Get-Process -Id $process.Id -ErrorAction SilentlyContinue
  if ($null -ne $current) {
    $current.Refresh()
    if ($current.MainWindowHandle -ne [IntPtr]::Zero) { [void]$current.CloseMainWindow() }
    if (-not $current.WaitForExit(5000)) {
      Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
    }
  }
}
Write-Output 'W-17 WINDOW SMOKE PASS'
