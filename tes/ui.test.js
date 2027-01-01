// Kriteria lulus PRD v6 (S-02 sampai S-05) pada antarmuka asli, dengan backend tiruan.
// Butuh: Playwright + Chromium. Uji "pratinjau = hasil render" juga butuh binari (SM_BIN) dan FFmpeg.
// Jalankan: cd tes && npm ci && npm run ui (versi Playwright terkunci di package-lock.json)
const { chromium } = require('playwright');
const http = require('http'), fs = require('fs'), path = require('path'), os = require('os'), cp = require('child_process');
const root = path.join(__dirname, '..');
const runtime = fs.readFileSync(path.join(root, 'src-tauri/src/runtime.js'));
const boot = '<meta charset="utf-8"><style>html,body{margin:0;width:100%;height:100%;overflow:hidden}canvas{display:block}</style><script src="/runtime.js"></script>';
let doc = '';
const server = http.createServer((q, r) => {
  const url = q.url.split('?')[0];
  if (url === '/runtime.js') return r.end(runtime);
  // Kebijakan yang sama dengan server.rs, agar blokir berkas luar ikut teruji.
  if (url === '/doc') { r.setHeader('content-type', 'text/html'); r.setHeader('content-security-policy', `default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval' http://${q.headers.host}; style-src 'unsafe-inline'; img-src data: blob:; font-src data:`); return r.end('<!doctype html>' + boot + doc); }
  const file = path.join(root, 'ui', url === '/' ? 'index.html' : url);
  if (!fs.existsSync(file)) { r.statusCode = 404; return r.end(); }
  r.setHeader('content-type', { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css' }[path.extname(file)] || 'application/octet-stream');
  fs.createReadStream(file).pipe(r);
});

// Backend tiruan. Keadaan diatur dari tes lewat window.__state.
function fake(origin) {
  const S = window.__state = { lastId: 100, calls: [], jobs: [], assets: [], reason: '', ffmpeg: true, confirm: true, verdict: null };
  const handlers = {};
  window.__emit = (name, payload) => (handlers[name] || []).forEach((f) => f({ payload }));
  const answers = {
    load: () => ({ checked: true, draft: null, outDir: '/tmp/hasil' }),
    save: (a) => fetch('/__code', { method: 'POST', body: a.settings.code }).then(() => origin + '/doc'),
    validate: (a) => S.reason || (a.settings.code.trim() ? '' : 'Editor masih kosong.'),
    ffmpeg_ok: () => S.ffmpeg,
    system_check: () => S.checks || [],
    jobs: () => S.jobs, assets: () => S.assets, collections: () => [], presets: () => ({}), schedule_get: () => ({ startAt: 0, after: '' }),
    monitor: () => ({ ramTotal: 16e9, ramUsed: 4e9, ramApp: 2e8, cpu: 5, gpu: -1, gpuEncode: -1, diskFree: 50e9 }),
    enqueue: () => ++S.lastId,
    checklist: () => [], quality: () => '', asset_url: () => '', verdict: () => S.verdict,
    job_get: () => ({ code: '<canvas></canvas>\n<script>\nrusak\n</script>', name: 'job', preset: 'bebas', width: 1920, height: 1080, fps: 30, duration: 10, outDir: '/lama' }),
    shorten_names: (a) => { S.assets.forEach((x) => { if (a.ids.includes(x.id)) x.name = 'pendek.mp4'; }); return a.ids.length; },
    export_csv: (a) => { if (S.assets.some((x) => a.ids.includes(x.id) && x.name.length > 30)) throw 'x.mp4: nama file lebih dari 30 karakter'; return a.ids.length; },
  };
  window.__TAURI__ = {
    core: { invoke: async (cmd, args) => { S.calls.push([cmd, args]); return answers[cmd] ? answers[cmd](args || {}) : null; } },
    event: { listen: async (name, fn) => { (handlers[name] = handlers[name] || []).push(fn); } },
    dialog: { open: async () => '/folder/baru', save: async () => '/tmp/m.csv', confirm: async () => S.confirm },
  };
}

const results = [];
async function test(name, fn) {
  try { await fn(); results.push([true, name]); console.log('LULUS ', name); }
  catch (e) { results.push([false, name]); console.log('GAGAL ', name, '\n       ', process.env.SM_VERBOSE ? e.message : e.message.split('\n')[0]); }
}
const ok = (cond, message) => { if (!cond) throw new Error(message); };

(async () => {
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const origin = `http://127.0.0.1:${server.address().port}`;
  // SM_CHANNEL=msedge memakai Edge yang sudah terpasang, tanpa mengunduh Chromium.
  const browser = await chromium.launch({ channel: process.env.SM_CHANNEL || undefined });
  const open = async () => {
    const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
    page.errors = [];
    page.on('pageerror', (e) => page.errors.push(e.message));
    await page.route('**/__code', (route) => { doc = route.request().postData() || ''; route.fulfill({ body: '' }); });
    await page.addInitScript(fake, origin);
    await page.goto(origin + '/');
    await page.waitForSelector('.cm-content');
    await page.waitForTimeout(300);
    return page;
  };
  const calls = (page, cmd) => page.evaluate((c) => window.__state.calls.filter((x) => x[0] === c).map((x) => x[1]), cmd);
  const type = async (page, code) => { await page.click('.cm-content'); await page.keyboard.press('Control+A'); await page.keyboard.press('Delete'); await page.keyboard.insertText(code); };
  let page = await open();

  await test('W-03 pratinjau menjelaskan pustaka CDN yang diblokir', async () => {
    const url = 'https://cdn.invalid/three.min.js';
    await type(page, `<script src="${url}"></script><canvas></canvas>`);
    await page.waitForFunction(() => {
      const bar = document.getElementById('errbar');
      return bar && !bar.hidden && bar.textContent.includes('Kode memuat berkas dari internet: https://cdn.invalid');
    }, null, { timeout: 5000 });
    const message = await page.locator('#errbar').innerText();
    ok(message.includes('Render berjalan tanpa internet'), message);
    ok(message.includes(new URL(url).origin), message);
  });

  await test('W-05 pratinjau memperingatkan video/audio sebelum Render diklik', async () => {
    await type(page, '<canvas></canvas><video></video><audio></audio>');
    await page.waitForFunction(() => !document.getElementById('risk').hidden && document.getElementById('risk').textContent.includes('video atau audio'), null, { timeout: 5000 });
    const message = await page.locator('#risk').innerText();
    ok(message.includes('video atau audio') && message.includes('tidak bisa dikendalikan'), message);
    ok(await page.isEnabled('#render'), 'peringatan seharusnya tidak otomatis memblokir Render');
  });

  await test('W-05 pratinjau memperingatkan Web Worker sebelum Render diklik', async () => {
    const code = '<canvas></canvas><script>const u=URL.createObjectURL(new Blob(["setInterval(()=>{},1000)"],{type:"text/javascript"}));try{const w=new Worker(u);w.terminate()}catch(e){}</script>';
    await type(page, code);
    await page.waitForFunction(() => !document.getElementById('risk').hidden && document.getElementById('risk').textContent.includes('Web Worker'), null, { timeout: 5000 });
    const message = await page.locator('#risk').innerText();
    ok(message.includes('Web Worker') && message.includes('waktunya tidak bisa dikendalikan'), message);
    ok(await page.isEnabled('#render'), 'peringatan seharusnya tidak otomatis memblokir Render');
  });

  await test('S-02 editor berwarna dan error bertanda baris tampil dalam 2 detik', async () => {
    ok(await page.locator('.cm-content span[class]').count() > 3, 'tidak ada pewarnaan sintaks');
    await type(page, '<canvas></canvas>\n<script>\nwindow.motion = { renderFrame() { takAda(); } };\n</script>');
    const from = Date.now();
    await page.waitForSelector('#errbar:not([hidden])', { timeout: 2000 });
    await page.waitForSelector('.cm-errline', { timeout: Math.max(1, 2000 - (Date.now() - from)) });
    ok(await page.getByRole('button', { name: /Lompat ke baris \d+/ }).count() === 1, 'tombol lompat tidak ada');
  });

  await test('S-02 panel pengaturan terlihat utuh atau bisa digulir sendiri di 1280x720', async () => {
    await page.click('#expert');
    await page.click('#advanced summary'); await page.click('#sched summary');
    const m = await page.evaluate(() => { const s = document.querySelector('#settings .scroll'), r = document.getElementById('render').getBoundingClientRect(); return { over: s.scrollHeight > s.clientHeight, flow: getComputedStyle(s).overflowY, top: r.top, bottom: r.bottom, right: r.right, page: document.documentElement.scrollHeight }; });
    ok(!m.over || m.flow === 'auto', 'panel meluap tanpa gulir');
    ok(m.top >= 0 && m.bottom <= 720 && m.right <= 1280, 'tombol Render di luar layar');
    ok(m.page <= 720, 'halaman ikut tergulir');
    await page.locator('#setsched').scrollIntoViewIfNeeded();
    ok(await page.locator('#setsched').isVisible(), 'bagian bawah panel tidak terjangkau');
  });

  await test('R1 sekali klik: tidak ada tombol Estimasi, Render langsung masuk antrean', async () => {
    await type(page, '<canvas></canvas><script>window.motion={renderFrame(){}}</script>');
    ok(await page.locator('#estimate').count() === 0, 'tombol Estimasi masih ada');
    await page.click('#render');
    await page.waitForTimeout(100);
    ok((await calls(page, 'enqueue')).length === 1, 'tidak masuk antrean');
    await page.keyboard.press('Control+e');
    await page.waitForTimeout(3000);
    ok((await calls(page, 'estimate')).length === 0, 'estimasi masih dipanggil');
  });

  await test('S-02 tombol Render nonaktif dengan alasan di dekatnya', async () => {
    await page.evaluate(() => { window.__state.reason = 'Durasi harus 0 sampai 600 detik'; });
    await page.fill('#duration', '900'); await page.press('#duration', 'Tab');
    await page.waitForSelector('#render:disabled');
    ok((await page.textContent('#why')).includes('600 detik'), 'alasan tidak tertulis');
    const gap = await page.evaluate(() => document.getElementById('render').getBoundingClientRect().top - document.getElementById('why').getBoundingClientRect().bottom);
    ok(gap >= 0 && gap < 16, 'alasan jauh dari tombol');
    const before = (await calls(page, 'enqueue')).length;
    await page.keyboard.press('Control+Enter');
    ok((await calls(page, 'enqueue')).length === before, 'Ctrl+Enter tetap merender');
    await page.evaluate(() => { window.__state.reason = ''; });
    await page.fill('#duration', '10'); await page.press('#duration', 'Tab');
    await page.waitForSelector('#render:enabled');
  });

  await test('S-02 posisi geser dibulatkan ke frame render', async () => {
    await page.evaluate(() => { const s = document.getElementById('scrub'); s.value = 1.234; s.dispatchEvent(new Event('input')); });
    ok((await page.textContent('#time')).includes('frame 37'), 'waktu: ' + await page.textContent('#time'));
  });

  await test('R3 tombol Render berubah seketika dan tidak bisa diklik dua kali', async () => {
    await page.evaluate(() => { window.__state.calls.length = 0; });
    const seen = await page.evaluate(() => { const b = document.getElementById('render'); const from = performance.now(); b.click(); const r = [b.textContent, b.disabled, performance.now() - from]; b.click(); return r; });
    ok(seen[0] === 'Menambahkan…' && seen[1] && seen[2] < 300, String(seen));
    await page.keyboard.press('Control+Enter');
    await page.waitForSelector('#render:enabled', { timeout: 2000 });
    ok((await calls(page, 'enqueue')).length === 1, 'masuk antrean ' + (await calls(page, 'enqueue')).length + ' kali');
    ok(await page.textContent('#render') !== 'Menambahkan…', 'label tidak kembali');
  });

  await test('F-08 bukan video loop: dikirim bersama job dan baris loop disembunyikan', async () => {
    await page.evaluate(() => { const p = document.getElementById('preset'); p.value = 'adobe'; p.dispatchEvent(new Event('change')); });
    ok((await page.textContent('#adobe')).includes('Loop mulus'), 'baris loop tidak ada');
    await page.check('#notLoop');
    ok(!(await page.textContent('#adobe')).includes('Loop mulus'), 'baris loop masih ada');
    await page.waitForSelector('#render:enabled');
    await page.evaluate(() => { window.__state.calls.length = 0; });
    await page.click('#render'); await page.waitForTimeout(700);
    ok((await calls(page, 'enqueue'))[0].settings.notLoop === true, 'pilihan tidak terkirim');
  });

  await test('F-09 ProRes di atas 3,9 GB: diperingatkan sebelum render dan bisa dibatalkan', async () => {
    const pick = (id, v) => page.evaluate(([i, x]) => { const e = document.getElementById(i); e.value = x; e.dispatchEvent(new Event('change')); }, [id, v]);
    await pick('preset', 'adobe'); await pick('format', 'mov-prores422'); await pick('duration', '60');
    await page.waitForSelector('#render:enabled');
    await page.evaluate(() => { window.__state.calls.length = 0; window.__asked = ''; window.__TAURI__.dialog.confirm = async (m) => { window.__asked = m; return window.__state.confirm; }; window.__state.confirm = false; });
    await page.click('#render'); await page.waitForTimeout(700);
    ok((await page.evaluate(() => window.__asked)).includes('3,9 GB'), 'tidak ada peringatan');
    ok((await calls(page, 'enqueue')).length === 0, 'tetap masuk antrean setelah Batal');
    await page.evaluate(() => { window.__state.confirm = true; });
    await page.click('#render'); await page.waitForTimeout(700);
    ok((await calls(page, 'enqueue')).length === 1, 'tidak masuk antrean setelah setuju');
  });

  await test('W-03 pratinjau menyebut alamat berkas dari internet, bukan hanya error turunannya', async () => {
    await type(page, '<canvas></canvas><script src="https://cdnjs.cloudflare.com/ajax/libs/gsap/3.12.2/gsap.min.js"></script><script>gsap.to({}, {});</script>');
    await page.waitForFunction(() => document.getElementById('errbar').textContent.includes('Kode memuat berkas dari internet: https://cdnjs'), null, { timeout: 4000 });
    await page.waitForTimeout(500);
    ok((await page.textContent('#errbar')).includes('dari internet'), 'pesan tertimpa error lain');
  });

  await test('W-05 Web Worker: diperingatkan di pratinjau dan ditanya sebelum render', async () => {
    await type(page, '<canvas></canvas><script>new Worker(URL.createObjectURL(new Blob(["1"])));window.motion={renderFrame(){}};</script>');
    await page.waitForSelector('#risk:not([hidden])', { timeout: 4000 });
    ok((await page.textContent('#risk')).includes('Web Worker'), 'peringatan salah');
    await page.waitForSelector('#render:enabled');
    await page.evaluate(() => { window.__state.calls.length = 0; window.__asked = ''; window.__state.confirm = false; window.__TAURI__.dialog.confirm = async (m) => { window.__asked = m; return window.__state.confirm; }; });
    await page.click('#render'); await page.waitForTimeout(700);
    ok((await page.evaluate(() => window.__asked)).includes('Web Worker'), 'tidak ditanya');
    ok((await calls(page, 'enqueue')).length === 0, 'tetap masuk antrean setelah Batal');
    await page.evaluate(() => { window.__state.confirm = true; });
    await page.click('#render'); await page.waitForTimeout(700);
    ok((await calls(page, 'enqueue')).length === 1, 'tidak masuk antrean setelah setuju');
    await type(page, '<canvas></canvas><script>window.motion={renderFrame(){}};</script>');
    await page.waitForSelector('#risk', { state: 'hidden' });
  });

  await page.close(); page = await open();
  const job = (id, status, actions, message = '') => ({ id, name: 'job' + id, status, actions, message, output: '/tmp/hasil/ombak.mp4' });
  await test('S-03 tombol sesuai keadaan job dan perintahnya', async () => {
    const table = [['antre', ['ubah', 'naik', 'batal'], 'Antre', 'Ubah,↑,Batal'], ['kalibrasi', ['batal'], 'Kalibrasi', 'Batal'], ['render', ['jeda', 'batal'], 'Render', 'Jeda,Batal'],
      ['jeda', ['lanjut', 'batal'], 'Dijeda', 'Lanjut,Batal'], ['gabung', ['batal'], 'Gabung & verifikasi', 'Batal'], ['gagal', ['coba', 'log'], 'Gagal', 'Coba lagi,Salin log'], ['selesai', ['buka', 'aset'], 'Selesai', 'Buka folder,Lihat aset'], ['tanya', ['gpu', 'cpu', 'batal'], 'Menunggu persetujuan', 'Coba GPU lagi,Pakai CPU,Batal']];
    await page.evaluate((list) => { window.__state.jobs = list; window.__emit('jobs'); }, table.map((t, i) => job(i + 1, t[0], t[1])));
    await page.waitForSelector('.job[data-status="selesai"]');
    for (const [status, , label, buttons] of table) {
      const row = page.locator(`.job[data-status="${status}"]`);
      ok(await row.locator('.state').textContent() === label, 'label ' + status);
      ok((await row.locator('.row').first().locator('button').allTextContents()).join() === buttons, `tombol ${status}: ${await row.locator('button').allTextContents()}`);
    }
    await page.locator('.job[data-status="gagal"] button', { hasText: 'Coba lagi' }).click();
    ok((await calls(page, 'control')).at(-1).action === 'lanjut', 'Coba lagi tidak mengantre ulang');
    await page.locator('.job[data-status="tanya"] button', { hasText: 'Pakai CPU' }).click();
    ok((await calls(page, 'control')).at(-1).action === 'cpu', 'F-02 Pakai CPU');
    await page.locator('.job[data-status="selesai"] button', { hasText: 'Buka folder' }).click();
    ok((await calls(page, 'job_reveal')).at(-1).id === 7, 'Buka folder');
    await page.locator('.job[data-status="selesai"] button', { hasText: 'Lihat aset' }).click();
    ok(await page.isVisible('#aset') && await page.inputValue('#search') === 'ombak.mp4', 'Lihat aset');
    await page.click('.tab[data-tab="studio"]');
  });

  const moving = (selector) => page.$$eval(selector, (all) => all.filter((x) => x.offsetParent && x.getAnimations().some((a) => a.playState === 'running')).length);
  const show = (list) => page.evaluate((l) => { window.__state.jobs = l; window.__emit('jobs'); }, list);
  const report = (id, more) => page.evaluate((x) => window.__emit('progress', x), { id, p: { done: 1548, total: 3600, fps: 12.4, elapsed: 125, eta: 166, workers: 3, encoder: 'hevc_amf', sequential: false, warnings: [], measured: true, ...more } });
  await test('R3 tiap tahap yang berjalan punya penanda bergerak', async () => {
    for (const [status, label] of [['antre', 'Menyiapkan'], ['kalibrasi', 'Kalibrasi'], ['render', 'Merender'], ['gabung', 'Gabung & verifikasi'], ['selesai', 'Memeriksa kualitas']]) {
      await show([{ ...job(21, status, []), checking: status === 'selesai' }]);
      await page.waitForSelector(`.job[data-status="${status}"] .stage`);
      ok((await page.textContent('.job .stage')).includes(label), `${status}: ${await page.textContent('.job .stage')}`);
      ok(await moving('.job .icon.spin') === 1, `${status}: spinner diam`);
      if (status !== 'selesai') ok(await moving('.job .pbar b') === 1, `${status}: bar diam`);
    }
    await show([job(21, 'selesai', [])]);
    await page.waitForSelector('.job .icon.ok');
    ok(await moving('.job .icon, .job .pbar b') === 0, 'job selesai masih bergerak');
  });

  await test('R2 teks sisa waktu di tiap keadaan', async () => {
    await show([job(22, 'render', [])]);
    await page.waitForSelector('#eta22');
    ok(await page.textContent('#eta22') === 'Menghitung sisa waktu…', await page.textContent('#eta22'));
    await report(22, { done: 0, fps: 0, measured: false, warnings: ['Worker menggambar tanpa GPU (CPU saja).'] });
    await page.waitForSelector('.job[data-status="render"] small.warn');
    ok((await page.textContent('#eta22')).includes('±02:46 (perkiraan awal)'), await page.textContent('#eta22'));
    await report(22, {});
    const text = await page.textContent('.job');
    ok(text.includes('Merender · 43%') && text.includes('1548/3600 frame · 12,4 fps · berjalan 02:05 · sisa ±02:30–03:11, selesai sekitar ') && text.includes('H.265 (GPU AMD) · 3 worker'), text);
    ok((await page.textContent('#qsummary')).includes('Merender 43%'), await page.textContent('#qsummary'));
    await report(22, { done: 3599, eta: 0 });
    ok((await page.textContent('#eta22')).includes('sisa ±00:01'), await page.textContent('#eta22'));
    await show([job(22, 'jeda', ['lanjut'], 'Dijeda di 43%')]);
    await page.waitForSelector('.job[data-status="jeda"]');
    ok((await page.textContent('.job .stage')).includes('Dijeda di'), 'tidak ada keterangan jeda');
  });

  await test('R3 antrean dilipat tetap menampilkan persen; gerak dikurangi tetap terlihat', async () => {
    await show([job(23, 'render', [])]);
    await report(23, {});
    await page.click('#qtoggle');
    ok(await page.isVisible('#qsummary') && (await page.textContent('#qsummary')).includes('43%'), await page.textContent('#qsummary'));
    ok(await moving('#qbusy') === 1, 'penanda ringkasan diam');
    await page.click('#qtoggle');
    await page.emulateMedia({ reducedMotion: 'reduce' });
    const names = await page.$$eval('.job .icon.spin, .job .pbar b', (all) => all.map((x) => getComputedStyle(x).animationName));
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    ok(names.length === 2 && names.every((n) => n === 'pulse'), names.join());
  });

  await test('R1 render berurutan yang ditemukan saat render diteruskan ke pratinjau', async () => {
    await page.click('#render'); await page.waitForTimeout(700);
    const id = await page.evaluate(() => window.__state.lastId);
    await show([job(id, 'render', [])]);
    await report(id, { sequential: true });
    await page.waitForFunction(() => sequential === true);
  });

  await test('S-04 disk kurang: kebutuhan, ruang tersedia, dan Ganti folder', async () => {
    await page.evaluate((j) => { window.__state.jobs = [j]; window.__emit('jobs'); }, job(9, 'gagal', ['coba', 'log'], 'Ruang disk kurang: butuh sekitar 8.0 GB, tersedia 1.2 GB.'));
    await page.getByRole('button', { name: 'Ganti folder' }).click();
    await page.waitForTimeout(100);
    ok((await calls(page, 'job_update')).at(-1).settings.outDir === '/folder/baru', 'folder job tidak diganti');
  });

  await test('S-04 kode error di job: tombol Lompat ke baris', async () => {
    await page.evaluate((j) => { window.__state.jobs = [j]; window.__emit('jobs'); }, job(10, 'gagal', ['coba', 'log'], 'Kode error: takAda is not defined (baris 3)'));
    await page.locator('.job button', { hasText: 'Lompat ke baris 3' }).click();
    await page.waitForSelector('.cm-errline');
  });

  await test('S-04 encoder GPU gagal: pengguna diberi tahu', async () => {
    await page.evaluate(() => window.__emit('notice', 'Encoder GPU gagal, dilanjutkan dengan CPU'));
    await page.waitForSelector('.toast.warn');
  });

  await test('S-04 FFmpeg tidak ada: penjelasan dan tombol Periksa ulang', async () => {
    await page.evaluate(() => { window.__state.ffmpeg = false; });
    await page.click('#ffagain', { force: true }).catch(() => {});
    await page.evaluate(() => document.getElementById('ffagain').click());
    await page.waitForSelector('#ffbar:not([hidden])');
    ok((await page.textContent('#ffbar')).includes('PASANG-FFMPEG'), 'cara memasang tidak dijelaskan');
    ok(await page.isDisabled('#render'), 'Render masih aktif');
    await page.evaluate(() => { window.__state.ffmpeg = true; });
    await page.click('#ffagain');
    await page.waitForSelector('#ffbar', { state: 'hidden' });
    await page.waitForSelector('#render:enabled');
  });

  const asset = (id, name) => ({ id, name, path: '/x/' + name, thumb: '', info: '1920×1080', size: 1e6, created: 0, renderSeconds: 1, ai: true, title: '', keywords: '', category: '', status: 'siap', reason: '', missing: false, collection: '', tags: '', verdict: 'gagal' });
  await test('U-01 pemeriksaan sistem: tombol perbaikan sesuai yang gagal', async () => {
    await page.evaluate(() => { window.__state.checks = [
      { name: 'Browser (Chrome/Edge)', ok: false, detail: 'tidak ada' }, { name: 'FFmpeg', ok: false, detail: 'tidak ada' },
      { name: 'Encoder GPU', ok: false, detail: 'pakai CPU' }, { name: 'Ruang disk', ok: false, detail: '1 GB' }]; });
    await page.evaluate(() => systemCheck());
    await page.waitForSelector('#mbody button');
    const labels = await page.locator('#mbody button').allTextContents();
    ok(labels.join('|') === 'Unduh Microsoft Edge|Buka folder pemasang|Ganti folder hasil|Periksa ulang', labels.join('|'));
    await page.click('#mbody >> text=Buka folder pemasang');
    ok((await calls(page, 'open_fix')).some((a) => a.what === 'ffmpeg'), 'open_fix tidak dipanggil');
    await page.click('#mclose');
  });

  await test('S-05 aset muncul otomatis dalam 5 detik setelah render selesai', async () => {
    await page.click('.tab[data-tab="aset"]');
    await page.evaluate((a) => { window.__state.assets = [a]; window.__emit('jobs'); }, asset(1, 'ombak.mp4'));
    await page.waitForSelector('.card b:text("ombak.mp4")', { timeout: 5000 });
    ok(await page.textContent('.card .badge') === 'Gagal', 'label pemeriksaan tidak tampil');
  });

  await test('S-05 penghitung judul 70 karakter dan keyword tanpa duplikat', async () => {
    await page.evaluate(() => { window.__state.verdict = { state: 'peringatan', items: [{ name: 'Durasi', state: 'lulus', detail: '10 dtk' }, { name: 'Sambungan loop', state: 'peringatan', detail: 'jauh' }] }; });
    await page.click('.card b');
    await page.waitForSelector('#verdict li');
    await page.fill('#atitle', 'x'.repeat(100));
    ok(await page.textContent('#tcount') === '70/70', await page.textContent('#tcount'));
    await page.fill('#akeys', 'laut, Laut , ombak,, laut'); await page.press('#akeys', 'Tab');
    ok(await page.inputValue('#akeys') === 'laut, ombak', await page.inputValue('#akeys'));
  });

  await test('S-05 hapus hanya setelah konfirmasi', async () => {
    await page.evaluate(() => { window.__state.confirm = false; });
    await page.click('#adelete'); await page.waitForTimeout(100);
    ok((await calls(page, 'asset_delete')).length === 0, 'terhapus tanpa konfirmasi');
    await page.evaluate(() => { window.__state.confirm = true; });
    await page.click('#adelete'); await page.waitForTimeout(100);
    ok((await calls(page, 'asset_delete')).length === 1, 'tidak terhapus setelah konfirmasi');
  });

  await test('S-05 nama pendek ditawarkan sebelum CSV ditulis', async () => {
    await page.evaluate((a) => { window.__state.assets = [a]; window.__state.confirm = false; window.__emit('jobs'); }, asset(2, 'n'.repeat(40) + '.mp4'));
    await page.waitForSelector('.card input[type=checkbox]');
    await page.check('.card input[type=checkbox]');
    await page.evaluate(() => { const ask = window.__TAURI__.dialog; window.__asked = ''; ask.confirm = async (m) => { window.__asked = m; return true; }; });
    await page.click('#csv'); await page.waitForTimeout(300);
    ok((await calls(page, 'shorten_names')).length === 1, 'nama pendek tidak ditawarkan');
    ok((await calls(page, 'export_csv')).length === 2, 'CSV tidak ditulis ulang setelah nama dipendekkan');
    ok((await page.textContent('#note')).includes('1 baris'), await page.textContent('#note'));
  });

  await test('tidak ada galat JavaScript di antarmuka', async () => ok(!page.errors.length, page.errors.join('; ')));
  await page.close();

  const bin = process.env.SM_BIN || path.join(root, 'src-tauri/target/release/stockmotion');
  if (!fs.existsSync(bin)) console.log('DILEWATI pratinjau = hasil render (binari tidak ada, isi SM_BIN)');
  else for (const [label, code] of [
    ['kode dengan renderFrame', '<canvas></canvas><script>const c=document.querySelector("canvas"),x=c.getContext("2d");window.motion={duration:2,setup(w,h){c.width=w;c.height=h},renderFrame(t){x.fillStyle="#123";x.fillRect(0,0,c.width,c.height);x.fillStyle="#fc0";x.fillRect(t*140,40,40,100)}}</script>'],
    ['kode requestAnimationFrame', '<canvas></canvas><script>const c=document.querySelector("canvas"),x=c.getContext("2d");c.width=320;c.height=180;let n=0;(function f(){n++;x.fillStyle="#123";x.fillRect(0,0,320,180);x.fillStyle="#0cf";x.fillRect(n*9,40,40,100);requestAnimationFrame(f)})()</script>'],
  ]) await test(`S-02 frame pratinjau sama dengan hasil render (${label})`, async () => {
    // Sama seperti aplikasi dan mesin render: HTML tanpa renderFrame ditata pada dasar 1080 lalu diperkecil.
    const [w, h, scale] = code.includes('renderFrame') ? [320, 180, 1] : [1920, 1080, 1 / 6];
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'sm-ui-'));
    fs.writeFileSync(path.join(dir, 'a.html'), code);
    cp.execFileSync(bin, ['cli', path.join(dir, 'a.html'), '--res', '320x180', '--fps', '10', '--durasi', '2', '--format', 'png-seq', '--cpu', '--presisi', '--out', dir], { stdio: 'pipe' });
    const frames = fs.readdirSync(dir).find((f) => f.endsWith(' frames'));
    doc = code;
    const p = await browser.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: scale });
    await p.goto(`${origin}/doc?w=${w}&h=${h}&seed=1`);
    // Di aplikasi pratinjau berada dalam iframe dan memanggil frame 0 saat dimuat.
    await p.evaluate(() => window.__motion.seek(0));
    // Geser langsung dari awal ke frame 13, lalu 15, seperti di aplikasi.
    for (const n of [13, 15]) {
      await p.evaluate((t) => new Promise((done) => { addEventListener('message', function m(e) { if (e.data?.done !== undefined) { removeEventListener('message', m); done(); } }); postMessage({ seek: t, fps: 10, step: false }, '*'); }), n / 10);
      await p.screenshot({ path: path.join(dir, 'p.png') });
      const rendered = path.join(dir, frames, `frame${String(n + 1).padStart(5, '0')}.png`);
      const out = cp.spawnSync('ffmpeg', ['-v', 'info', '-i', path.join(dir, 'p.png'), '-i', rendered, '-lavfi', '[0]format=rgb24[a];[1]format=rgb24[b];[a][b]psnr', '-f', 'null', '-']).stderr.toString();
      const psnr = /average:(\S+)/.exec(out)?.[1];
      if (process.env.SM_VERBOSE) { fs.copyFileSync(path.join(dir, 'p.png'), os.tmpdir() + '/sm-p.png'); fs.copyFileSync(rendered, os.tmpdir() + '/sm-r.png'); }
      ok(psnr === 'inf' || Number(psnr) > 40, `frame ${n}: PSNR ${psnr}`);
    }
    await p.close(); fs.rmSync(dir, { recursive: true });
  });

  await browser.close(); server.close();
  const failed = results.filter((r) => !r[0]).length;
  console.log(`\n${results.length - failed} lulus, ${failed} gagal`);
  process.exit(failed ? 1 : 0);
})();
