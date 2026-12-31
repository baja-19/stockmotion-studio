param(
  [Parameter(Mandatory = $true)][string]$AppDirectory
)

$ErrorActionPreference = 'Stop'
$exe = Join-Path $AppDirectory 'bin\StockMotion.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "StockMotion.exe tidak ditemukan: $exe" }
if (-not (Test-Path -LiteralPath (Join-Path $AppDirectory 'bin\ffmpeg.exe') -PathType Leaf)) {
  throw 'ffmpeg.exe tidak tersedia di paket hasil ekstrak'
}

# Periksa kontrol native WebView2 pada jendela tanpa memanggil UI Automation
# yang dapat menunggu bila provider aksesibilitas browser sedang sibuk.
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class StockMotionW17 {
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr hWnd, uint command);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder text, int maxCount);
}
'@

$env:PATH = "$(Join-Path $AppDirectory 'bin');$env:PATH"
$process = Start-Process -FilePath $exe -PassThru -WorkingDirectory $AppDirectory
$handleFound = $false
$webViewControlFound = $false
$rendererFound = $false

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

  # WRY_WEBVIEW adalah child control WebView yang dibuat Tauri/Wry.
  $child = [StockMotionW17]::GetWindow($current.MainWindowHandle, 5) # GW_CHILD
  $count = 0
  while ($child -ne [IntPtr]::Zero -and $count -lt 100) {
    $className = New-Object System.Text.StringBuilder 256
    [void][StockMotionW17]::GetClassName($child, $className, $className.Capacity)
    if ($className.ToString() -eq 'WRY_WEBVIEW') {
      $webViewControlFound = $true
      Write-Output "WEBVIEW_CONTROL=$child ($($className.ToString()))"
      break
    }
    $child = [StockMotionW17]::GetWindow($child, 2) # GW_HWNDNEXT
    $count++
  }
  if (-not $webViewControlFound) { throw 'Kontrol native WRY_WEBVIEW tidak ditemukan pada jendela utama' }

  # Pastikan WebView2 membuat browser process milik StockMotion dan renderer.
  for ($i = 0; $i -lt 30; $i++) {
    $browser = Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe' AND ParentProcessId=$($process.Id)" |
      Where-Object { $_.CommandLine -match '--webview-exe-name=stockmotion\.exe' -and $_.CommandLine -notmatch '--type=' } |
      Select-Object -First 1
    if ($null -ne $browser) {
      $renderer = Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe' AND ParentProcessId=$($browser.ProcessId)" |
        Where-Object { $_.CommandLine -match '--type=renderer' } |
        Select-Object -First 1
      if ($null -ne $renderer) {
        $rendererFound = $true
        Write-Output "WEBVIEW2_BROWSER_PID=$($browser.ProcessId)"
        Write-Output "WEBVIEW2_RENDERER_PID=$($renderer.ProcessId)"
        break
      }
    }
    Start-Sleep -Milliseconds 500
  }

  if (-not $rendererFound) { throw 'Proses renderer WebView2 milik StockMotion tidak muncul' }
  Write-Output 'LULUS W-17 jendela Tauri, kontrol WebView, dan renderer WebView2 termuat'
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
