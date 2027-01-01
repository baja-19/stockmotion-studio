// W-02: PowerShell 5.1, unduhan terputus, retry, checksum, dan cache lintas folder aplikasi.
// Hanya memakai server HTTP lokal dan gzip fixture kecil; tidak mengunduh atau memasang FFmpeg.
const fs = require('fs');
const path = require('path');
const os = require('os');
const crypto = require('crypto');
const http = require('http');
const zlib = require('zlib');
const { spawn } = require('child_process');

if (process.platform !== 'win32') {
  console.log('DILEWATI: tes W-02 membutuhkan Windows PowerShell dan curl.exe.');
  process.exit(0);
}

// Windows PowerShell 5.1 gagal memuat Get-FileHash bila mewarisi PSModulePath milik PowerShell 7; klik ganda tidak mewarisinya.
for (const k of Object.keys(process.env)) if (k.toLowerCase() === 'psmodulepath') delete process.env[k];
const root = path.join(__dirname, '..');
const source = fs.readFileSync(path.join(root, 'ambil-ffmpeg.ps1'), 'utf8');
const assert = (condition, message) => {
  if (!condition) throw new Error(message);
};
const hash = (data) => crypto.createHash('sha256').update(data).digest('hex');
const fixture = {
  ffmpeg: zlib.gzipSync(Buffer.from('StockMotion fake ffmpeg executable fixture')),
  ffprobe: zlib.gzipSync(Buffer.from('StockMotion fake ffprobe executable fixture')),
};
const checksums = { ffmpeg: hash(fixture.ffmpeg), ffprobe: hash(fixture.ffprobe) };
const requests = { ffmpeg: 0, ffprobe: 0 };
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'sm-w02-'));

function writeTestScript(folder, base, override = {}) {
  fs.mkdirSync(folder, { recursive: true });
  const script = source
    .replace(
      "$base = 'https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1'",
      "$base = '" + base + "'",
    )
    .replace(/ffmpeg\s*=\s*'[a-f0-9]{64}'/, "ffmpeg  = '" + (override.ffmpeg || checksums.ffmpeg) + "'")
    .replace(/ffprobe\s*=\s*'[a-f0-9]{64}'/, "ffprobe = '" + (override.ffprobe || checksums.ffprobe) + "'")
    // Persingkat jeda retry dalam tes; skrip yang diuji tetap memakai jeda produksi.
    .replace('Start-Sleep -Seconds (5 * $ke)', 'Start-Sleep -Milliseconds 10');
  assert(script.includes("$ProgressPreference = 'SilentlyContinue'"), 'ProgressPreference tidak dimatikan');
  assert(script.includes('--progress-bar'), 'progress unduhan curl tidak ditemukan');
  fs.writeFileSync(path.join(folder, 'ambil-ffmpeg.ps1'), script, 'utf8');
  return path.join(folder, 'ambil-ffmpeg.ps1');
}

function runPowerShell(script, localAppData) {
  return new Promise((resolve, reject) => {
    const child = spawn('powershell.exe', [
      '-NoLogo', '-NoProfile', '-NonInteractive',
      '-ExecutionPolicy', 'Bypass', '-File', script,
    ], {
      windowsHide: true,
      env: { ...process.env, LOCALAPPDATA: localAppData },
    });
    let stdout = '';
    let stderr = '';
    const timeout = setTimeout(() => {
      child.kill();
      reject(new Error('Tes PowerShell melewati batas 60 detik'));
    }, 60000);
    child.stdout.setEncoding('utf8').on('data', (s) => { stdout += s; });
    child.stderr.setEncoding('utf8').on('data', (s) => { stderr += s; });
    child.once('error', (error) => {
      clearTimeout(timeout);
      reject(error);
    });
    child.once('close', (code) => {
      clearTimeout(timeout);
      resolve({ code, stdout, stderr });
    });
  });
}

function exists(file) {
  return fs.existsSync(file);
}

async function main() {
  const server = http.createServer((req, res) => {
    const name = /\/(ffmpeg|ffprobe)-win32-x64\.gz$/.exec(req.url || '')?.[1];
    if (!name) {
      res.writeHead(404).end();
      return;
    }
    requests[name]++;
    const data = fixture[name];
    // Tiga permintaan pertama sengaja diputus di tengah. Eksekusi pertama harus gagal
    // tanpa menyimpan file parsial; eksekusi kedua harus dapat mengunduh ulang.
    if (name === 'ffmpeg' && requests[name] <= 3) {
      res.writeHead(200, { 'Content-Length': data.length });
      res.write(data.subarray(0, Math.max(1, Math.floor(data.length / 2))));
      setTimeout(() => res.destroy(), 30);
      return;
    }
    res.writeHead(200, { 'Content-Length': data.length });
    res.end(data);
  });

  await new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(0, '127.0.0.1', resolve);
  });

  const base = 'http://127.0.0.1:' + server.address().port;
  const localAppData = path.join(temp, 'localappdata');
  const app1 = path.join(temp, 'app-first');
  const script1 = writeTestScript(app1, base);

  try {
    const interrupted = await runPowerShell(script1, localAppData);
    assert(interrupted.code !== 0, 'unduhan yang tiga kali terputus seharusnya gagal');
    assert(requests.ffmpeg === 3, 'seharusnya 3 percobaan, diterima ' + requests.ffmpeg);
    const cache = path.join(localAppData, 'StockMotion', 'ffmpeg-b6.1.1');
    assert(!exists(path.join(cache, 'ffmpeg.gz')), 'berkas parsial masuk cache');
    assert(!exists(path.join(app1, 'bin', 'ffmpeg.exe')), 'exe parsial dibuat setelah koneksi putus');
    assert(!exists(path.join(cache, 'ffmpeg.gz.part')), 'berkas .part tertinggal setelah gagal');
    console.log('LULUS W-02: koneksi putus 3 kali tidak menghasilkan file/cache parsial');

    const recovered = await runPowerShell(script1, localAppData);
    assert(recovered.code === 0, 'unduh ulang gagal:\n' + recovered.stdout + '\n' + recovered.stderr);
    assert(requests.ffmpeg === 4, 'unduh ulang tidak meminta satu file ffmpeg penuh');
    assert(requests.ffprobe === 1, 'ffprobe tidak berhasil diunduh');
    assert(fs.readFileSync(path.join(app1, 'bin', 'ffmpeg.exe')).equals(zlib.gunzipSync(fixture.ffmpeg)), 'isi ffmpeg hasil ekstraksi salah');
    assert(fs.readFileSync(path.join(app1, 'bin', 'ffprobe.exe')).equals(zlib.gunzipSync(fixture.ffprobe)), 'isi ffprobe hasil ekstraksi salah');
    assert(exists(path.join(cache, 'ffmpeg.gz')) && exists(path.join(cache, 'ffprobe.gz')), 'cache gzip tidak lengkap');
    console.log('LULUS W-02: percobaan ulang setelah koneksi pulih dan checksum cocok');

    const app2 = path.join(temp, 'folder-versi-baru dengan spasi');
    const script2 = writeTestScript(app2, base);
    const beforeCacheHit = { ...requests };
    const cached = await runPowerShell(script2, localAppData);
    assert(cached.code === 0, 'pemakaian cache gagal:\n' + cached.stdout + '\n' + cached.stderr);
    assert(requests.ffmpeg === beforeCacheHit.ffmpeg && requests.ffprobe === beforeCacheHit.ffprobe,
      'folder aplikasi baru mengunduh ulang berkas yang sudah ada di cache');
    assert(fs.readFileSync(path.join(app2, 'bin', 'ffmpeg.exe')).equals(zlib.gunzipSync(fixture.ffmpeg)), 'cache ffmpeg tidak diekstrak ke folder kedua');
    console.log('LULUS W-02: folder aplikasi baru memakai cache tanpa unduhan ulang');

    const appBad = path.join(temp, 'app-bad-checksum');
    const scriptBad = writeTestScript(appBad, base, { ffmpeg: '0'.repeat(64) });
    const bad = await runPowerShell(scriptBad, path.join(temp, 'localappdata-bad'));
    assert(bad.code !== 0, 'checksum salah seharusnya ditolak');
    assert(!exists(path.join(appBad, 'bin', 'ffmpeg.exe')), 'exe dibuat walau checksum salah');
    assert(!exists(path.join(temp, 'localappdata-bad', 'StockMotion', 'ffmpeg-b6.1.1', 'ffmpeg.gz')),
      'gzip dengan checksum salah masuk cache');
    console.log('LULUS W-02: checksum salah ditolak dan tidak digunakan');
    console.log('\n4/4 tes W-02 lulus');
  } finally {
    await new Promise((resolve) => server.close(resolve));
    fs.rmSync(temp, { recursive: true, force: true });
  }
}

main().catch((error) => {
  console.error('GAGAL W-02:', error.stack || error.message || error);
  process.exitCode = 1;
});
