// W-16 (ZIP jadi: skrip FFmpeg dan render contoh) dan W-17 (jendela asli terbuka lalu ditutup).
// Pakai: node tes/zip.test.js <folder hasil ekstrak> <versi>
// Skrip .bat dan jendela hanya diuji di Windows; di sistem lain hanya isi ZIP dan render.
const fs = require('fs'), path = require('path'), os = require('os'), cp = require('child_process');
const win = process.platform === 'win32';
// Windows PowerShell 5.1 gagal memuat Get-FileHash bila mewarisi PSModulePath milik PowerShell 7; klik ganda tidak mewarisinya.
for (const k of Object.keys(process.env)) if (k.toLowerCase() === 'psmodulepath') delete process.env[k];
const [app, version] = [path.resolve(process.argv[2] || ''), process.argv[3]];
const exe = path.join(app, 'bin', win ? 'StockMotion.exe' : 'stockmotion');
const tool = (name) => (win ? path.join(app, 'bin', name + '.exe') : name);
const out = fs.mkdtempSync(path.join(os.tmpdir(), 'sm zip hasil '));

let failed = 0;
async function test(name, fn) {
  try { await fn(); console.log('LULUS ', name); }
  catch (e) { failed++; console.log('GAGAL ', name, '\n       ', e.message.slice(0, 1500)); }
}
const ok = (cond, message) => { if (!cond) throw new Error(message); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const powershell = (script) => cp.execFileSync('powershell', ['-NoProfile', '-Command', script], { encoding: 'utf8' }).trim();
async function until(what, fn, seconds = 60) {
  const end = Date.now() + seconds * 1000;
  let last = '';
  while (Date.now() < end) {
    try { const v = await fn(); if (v) return v; } catch (e) { last = e.message; }
    await sleep(500);
  }
  throw new Error(`${what} tidak terjadi dalam ${seconds} detik. ${last}`);
}

(async () => {
  await test('isi ZIP lengkap', () => {
    for (const f of ['JALANKAN.bat', 'PASANG-FFMPEG.bat', 'CEK-VIDEO.bat', 'UJI-LAPTOP.bat', 'ambil-ffmpeg.ps1', 'BACA-DULU.md', 'contoh']) ok(fs.existsSync(path.join(app, f)), f + ' tidak ada');
    ok(fs.existsSync(exe), 'exe tidak ada');
  });

  if (win) await test('W-16 PASANG-FFMPEG.bat dari folder berspasi, FFmpeg dipakai ulang dari cache', () => {
    // Langkah sebelumnya di runner sudah mengisi cache, jadi folder baru tidak boleh mengunduh lagi.
    const r = cp.spawnSync('cmd', ['/d', '/c', 'PASANG-FFMPEG.bat'], { cwd: app, input: '\r\n', encoding: 'utf8' });
    const text = (r.stdout || '') + (r.stderr || '');
    ok(fs.existsSync(tool('ffmpeg')) && fs.existsSync(tool('ffprobe')), 'ffmpeg tidak terpasang: ' + text);
    ok(!text.includes('Mengunduh'), 'mengunduh ulang walau sudah ada di cache: ' + text);
  });

  for (const file of fs.readdirSync(path.join(app, 'contoh')).filter((f) => f.endsWith('.html'))) {
    await test(`W-16 render contoh/${file} dari ZIP`, () => {
      const dir = path.join(out, path.basename(file, '.html'));
      const r = cp.spawnSync(exe, ['cli', path.join('contoh', file), '--res', '640x360', '--fps', '10', '--durasi', '2', '--cpu', '--out', dir, '--kerja', dir + ' kerja'], { cwd: app, encoding: 'utf8', timeout: 600000 });
      ok(r.status === 0, `kode keluar ${r.status}: ${r.stdout}${r.stderr}`);
      const video = fs.readdirSync(dir).find((f) => f.endsWith('.mp4'));
      ok(video, 'tidak ada video');
      const info = cp.execFileSync(tool('ffprobe'), ['-v', 'error', '-count_frames', '-select_streams', 'v:0', '-show_entries', 'stream=codec_name,width,height,nb_read_frames', '-of', 'csv=p=0', path.join(dir, video)], { encoding: 'utf8' }).trim();
      ok(info === 'h264,640,360,20', 'isi video: ' + info);
    });
  }

  if (win && process.env.SM_SKIP_W17 !== '1') await test('W-17 jendela asli terbuka, antarmuka termuat, lalu tertutup', async () => {
    const { chromium } = require('playwright');
    const port = 9333;
    const child = cp.spawn(exe, [], { cwd: app, stdio: 'ignore', env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` } });
    let exit = null, browser;
    child.on('exit', (code) => { exit = code ?? -1; });
    try {
      browser = await until('WebView2 tersambung', () => { ok(exit === null, 'aplikasi keluar sendiri, kode ' + exit); return chromium.connectOverCDP(`http://127.0.0.1:${port}`); });
      const page = await until('halaman aplikasi', () => browser.contexts().flatMap((c) => c.pages()).find((p) => p.url().includes('tauri.localhost')));
      const errors = [];
      page.on('pageerror', (e) => errors.push(e.message));
      await page.waitForSelector('#render', { timeout: 30000 });
      ok((await page.title()) === `StockMotion Studio ${version}`, 'judul halaman: ' + (await page.title()));
      // Pratinjau datang dari server lokal mesin, jadi ini membuktikan antarmuka dan mesin tersambung.
      await until('pratinjau berisi canvas', async () => {
        for (const f of page.frames()) if (f.url().startsWith('http://127.0.0.1') && (await f.$('canvas'))) return true;
        return false;
      });
      // Pemakaian pertama membuka pemeriksaan sistem: browser dan FFmpeg dari ZIP harus ditemukan.
      await until('pemeriksaan sistem lulus', async () => {
        const text = await page.evaluate(() => document.getElementById('modal').textContent);
        return ['✓ Browser', '✓ FFmpeg', '✓ FFprobe'].every((s) => text.includes(s));
      });
      const title = await until('jendela berjudul', () => powershell(`(Get-Process -Id ${child.pid}).MainWindowTitle`));
      ok(title === `StockMotion Studio ${version}`, 'judul jendela: ' + title);
      ok(!errors.length, 'galat JavaScript: ' + errors.join(' | '));
      powershell(`(Get-Process -Id ${child.pid}).CloseMainWindow() | Out-Null`);
      await until('aplikasi tertutup', () => exit !== null, 30);
      ok(exit === 0, 'kode keluar ' + exit);
    } finally {
      if (exit === null) child.kill();
      if (browser) await browser.close().catch(() => {});
    }
  });

  if (win && process.env.SM_SKIP_W17 === '1') console.log('W-17 dijalankan terpisah melalui tes/window-smoke.ps1');
  console.log(failed ? `\n${failed} gagal` : '\nsemua lulus');
  process.exit(failed ? 1 : 0);
})();
