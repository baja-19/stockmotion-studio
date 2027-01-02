// S-04 (worker mati, GPU gagal) dan S-06 (jeda, tutup, lanjut) pada mesin render asli.
// Butuh binari (SM_BIN), Chrome/Edge, dan FFmpeg. Jalankan: node tes/render.test.js
const fs = require('fs'), path = require('path'), os = require('os'), cp = require('child_process');
const root = path.join(__dirname, '..');
const bin = process.env.SM_BIN || path.join(root, 'src-tauri/target/release/stockmotion');
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'sm-render-'));
const code = path.join(dir, 'a.html');
fs.writeFileSync(code, '<canvas></canvas><script>const c=document.querySelector("canvas"),x=c.getContext("2d");window.motion={duration:8,setup(w,h){c.width=w;c.height=h},renderFrame(t){x.fillStyle="#123";x.fillRect(0,0,c.width,c.height);x.fillStyle="#fc0";x.fillRect(t*60,80,60,160);x.font="40px sans-serif";x.fillText(Math.round(t*10),20,40)}}</script>');

let failed = 0;
function test(name, fn) {
  try { fn(); console.log('LULUS ', name); }
  catch (e) { failed++; console.log('GAGAL ', name, '\n       ', e.message.split('\n')[0]); }
}
const ok = (cond, message) => { if (!cond) throw new Error(message); };
// 8 dtk x 10 FPS = 80 frame = 4 potongan @ 20 frame.
function render(name, extra = [], env = {}, cpu = true) {
  const out = path.join(dir, name), work = path.join(dir, name + '-kerja');
  fs.mkdirSync(out, { recursive: true });
  const r = cp.spawnSync(bin, ['cli', code, '--res', '640x360', '--fps', '10', '--durasi', '8', '--worker', '1', '--out', out, '--kerja', work, ...(cpu ? ['--cpu'] : []), ...extra], { env: { ...process.env, ...env }, encoding: 'utf8' });
  const video = fs.readdirSync(out).find((f) => f.endsWith('.mp4'));
  return { status: r.status, text: r.stdout + r.stderr, work, video: video && path.join(out, video) };
}
const frames = (video) => cp.execFileSync('ffmpeg', ['-v', 'error', '-i', video, '-f', 'framemd5', '-'], { encoding: 'utf8' }).split('\n').filter((l) => l && l[0] !== '#').map((l) => l.split(',').pop().trim());
const segments = (work) => (fs.existsSync(work) ? fs.readdirSync(work).filter((f) => f.startsWith('seg')) : []);

const reference = render('acuan');
test('render acuan: 80 frame', () => ok(reference.status === 0 && frames(reference.video).length === 80, reference.text));

test('S-06 jeda, proses ditutup, lanjut: tidak ada frame hilang atau ganda', () => {
  const first = render('jeda', ['--jeda-di', '45']);
  ok(first.text.includes('DIJEDA') && !first.video, first.text);
  ok(segments(first.work).length >= 2, 'potongan tidak tersimpan');
  const second = render('jeda');
  ok(second.status === 0, second.text);
  const a = frames(reference.video), b = frames(second.video);
  ok(b.length === 80, `jumlah frame ${b.length}`);
  ok(a.join() === b.join(), 'isi frame berbeda dari render tanpa jeda');
});

test('S-04 worker mati: dicoba ulang 2 kali lalu berhasil', () => {
  const r = render('ulang', [], { SM_FAIL_SEGMENT: '2' });
  ok(r.status === 0 && r.text.includes('2 percobaan ulang'), r.text);
  ok(frames(r.video).join() === frames(reference.video).join(), 'hasil berbeda setelah dicoba ulang');
});

test('S-04 worker tetap mati: potongan selesai disimpan dan dipakai saat coba lagi', () => {
  const r = render('mati', [], { SM_FAIL_SEGMENT: '3', SM_FAIL_AT: '2' });
  ok(r.status !== 0 && r.text.includes('2 dari 4 potongan sudah disimpan'), r.text);
  ok(segments(r.work).length === 2, 'potongan tersimpan: ' + segments(r.work));
  const stamp = segments(r.work).map((f) => fs.statSync(path.join(r.work, f)).mtimeMs);
  const again = render('mati', ['--jeda-di', '61']);
  ok(segments(again.work).slice(0, 2).map((f) => fs.statSync(path.join(again.work, f)).mtimeMs).join() === stamp.join(), 'potongan lama dirender ulang');
  const done = render('mati');
  ok(done.status === 0 && frames(done.video).join() === frames(reference.video).join(), done.text);
});

test('S-04 encoder GPU gagal: lanjut dengan CPU dan diberi tahu', () => {
  const r = render('gpu', [], { SM_FAKE_GPU: '1' }, false);
  ok(r.status === 0 && r.text.includes('Encoder GPU gagal, dilanjutkan dengan CPU'), r.text);
  ok(r.text.includes('libx264') && frames(r.video).length === 80, r.text);
});

test('F-02 GPU gagal di 50%: berhenti dan minta pilihan, potongan tetap ada', () => {
  const r = render('gpu50', [], { SM_GPU_FAIL_AT: '40' }, false);
  ok(r.status !== 0 && !r.video && r.text.includes('gagal di tengah render: 2 dari 4 potongan'), r.text);
  ok(segments(r.work).length === 2, `potongan tersisa ${segments(r.work).length}`);
});

test('F-02 pilih CPU: potongan GPU disimpan sampai hasil CPU jadi', () => {
  const paused = render('gpu50', ['--jeda-di', '45']);
  ok(paused.text.includes('DIJEDA') && segments(paused.work).length === 2, 'potongan GPU hilang sebelum hasil CPU jadi: ' + paused.text);
  const done = render('gpu50');
  ok(done.status === 0 && done.text.includes('dilanjutkan dengan CPU'), done.text);
  ok(frames(done.video).join() === frames(reference.video).join(), 'hasil tidak sama dengan render CPU penuh');
  ok(!fs.existsSync(done.work), 'folder kerja tidak dibersihkan');
});

test('F-03 disk kurang saat Lanjut: pesan sebelum render, potongan tetap ada', () => {
  render('disk', ['--jeda-di', '45']);
  const before = segments(path.join(dir, 'disk-kerja')).length;
  const r = render('disk', [], { SM_FREE_BYTES: '1000' });
  ok(before >= 2 && r.status !== 0 && !r.video && r.text.includes('Ruang disk kurang') && !r.text.includes('/80 '), r.text);
  ok(segments(r.work).length === before, 'potongan hilang');
});

test('F-03 disk kurang saat pindah ke CPU: pesan sebelum render, potongan GPU tetap ada', () => {
  render('pindah', [], { SM_GPU_FAIL_AT: '40' }, false);
  const before = segments(path.join(dir, 'pindah-kerja')).length;
  const r = render('pindah', [], { SM_FREE_BYTES: '1000' });
  ok(before === 2 && r.status !== 0 && !r.video && r.text.includes('Ruang disk kurang') && !r.text.includes('/80 '), r.text);
  ok(segments(r.work).length === before, 'potongan GPU hilang');
});

test('F-03 disk kurang sebelum Gabung: potongan disimpan, lalu bisa dilanjutkan', () => {
  const r = render('gabung', [], { SM_FREE_JOIN: '1000' });
  ok(r.status !== 0 && !r.video && r.text.includes('Ruang disk kurang') && segments(r.work).length === 4, r.text);
  const again = render('gabung');
  ok(again.status === 0 && frames(again.video).join() === frames(reference.video).join(), again.text);
});

test('W-04 crypto ikut seed: dua render identik, seed lain berbeda', () => {
  const acak = path.join(dir, 'acak.html');
  fs.writeFileSync(acak, '<canvas></canvas><script>const c=document.querySelector("canvas"),x=c.getContext("2d");const v=crypto.getRandomValues(new Uint32Array(32)),id=crypto.randomUUID();window.motion={duration:2,setup(w,h){c.width=w;c.height=h},renderFrame(t){x.fillStyle="#000";x.fillRect(0,0,c.width,c.height);x.fillStyle="#fff";v.forEach((n,i)=>x.fillRect(i*20,n%300,16,16));x.font="30px sans-serif";x.fillText(id,20,340)}}</script>');
  const hasil = (nama, seed) => {
    const out = path.join(dir, nama);
    const r = cp.spawnSync(bin, ['cli', acak, '--res', '640x360', '--fps', '5', '--durasi', '2', '--seed', seed, '--cpu', '--out', out, '--kerja', out + '-kerja'], { encoding: 'utf8' });
    ok(r.status === 0, r.stdout + r.stderr);
    return frames(path.join(out, fs.readdirSync(out).find((f) => f.endsWith('.mp4')))).join();
  };
  const a = hasil('w04a', '7');
  ok(a === hasil('w04b', '7'), 'dua render dengan seed sama berbeda');
  ok(a !== hasil('w04c', '8'), 'seed berbeda menghasilkan video yang sama');
});

// W-03 dan W-05: satu kode per kasus, dirender 1 detik.
function short(name, html) {
  const file = path.join(dir, name + '.html'), out = path.join(dir, name);
  fs.writeFileSync(file, html);
  const r = cp.spawnSync(bin, ['cli', file, '--res', '640x360', '--fps', '5', '--durasi', '1', '--cpu', '--out', out, '--kerja', out + '-kerja'], { encoding: 'utf8' });
  return { status: r.status, text: r.stdout + r.stderr, done: fs.existsSync(out) && fs.readdirSync(out).some((f) => f.endsWith('.mp4')) };
}
const draw = (extra, body = '') => `<canvas></canvas>${extra}<script>const c=document.querySelector("canvas"),x=c.getContext("2d");window.motion={duration:1,setup(w,h){c.width=w;c.height=h},renderFrame(t){x.fillStyle="#123";x.fillRect(0,0,c.width,c.height);x.fillStyle="#fc0";x.fillRect(t*100,80,60,60);${body}}}</script>`;
const CDN = 'https://cdnjs.cloudflare.com/ajax/libs';
for (const [name, html, url] of [
  ['w03-canvas', draw(`<script src="${CDN}/three.js/r128/three.min.js"></script>`), 'three.min.js'],
  ['w03-gsap', `<div id="a">x</div><script src="${CDN}/gsap/3.12.2/gsap.min.js"></script><script>gsap.to("#a",{x:300,duration:1});</script>`, 'gsap.min.js'],
  ['w03-font', draw('<link rel="stylesheet" href="https://fonts.googleapis.com/css?family=Roboto">'), 'fonts.googleapis.com'],
  ['w03-fetch', draw('<script>fetch("https://example.com/data.json").catch(()=>{});</script>'), 'example.com'],
  ['w03-nanti', draw('', 'if(t>0.7&&!window.z){window.z=new Image();z.src="https://example.com/akhir.png"}'), 'akhir.png'],
]) {
  test(`${name}: berkas dari internet menghentikan render dengan alamatnya`, () => {
    const r = short(name, html);
    ok(r.status !== 0 && !r.done && r.text.includes('Kode memuat berkas dari internet: https://') && r.text.includes(url), r.text);
  });
}
for (const [name, html, word] of [
  ['w05-worker', draw('<script>new Worker(URL.createObjectURL(new Blob(["setInterval(()=>0,9)"])));</script>'), 'Web Worker'],
  ['w05-video', draw('<video></video>'), 'video atau audio'],
  ['w05-audio', draw('<script>new Audio();</script>'), 'video atau audio'],
  ['w05-nanti', draw('', 'if(t>0.5&&!window.a){window.a=new AudioContext()}'), 'video atau audio'],
]) {
  test(`${name}: diperingatkan sebelum frame pertama`, () => {
    const r = short(name, html), at = r.text.indexOf('PERINGATAN: Kode memakai ' + word);
    ok(r.status === 0 && at >= 0 && at < r.text.indexOf('SELESAI') && r.text.slice(r.text.indexOf('SELESAI')).includes(word), r.text);
  });
}
test('W-05 kode biasa tidak diperingatkan', () => ok(!/PERINGATAN|tidak bisa dikendalikan/.test(reference.text), reference.text));

test('S-01 cek satu file dari baris perintah', () => {
  const r = cp.spawnSync(bin, ['cli', '--cek', reference.video], { encoding: 'utf8' });
  ok(r.status === 1 && /GAGAL\s+Resolusi\s+640×360/.test(r.stdout) && /LULUS\s+Jumlah frame\s+80 dari 80/.test(r.stdout) && r.stdout.includes('HASIL: Gagal'), r.stdout);
});

// CB-03: satu objek JSON per baris, untuk pengendali di Colab.
const lines = (r) => r.stdout.trim().split('\n').map((l) => JSON.parse(l));
const cli = (file, ...extra) => cp.spawnSync(bin, ['cli', file, '--res', '640x360', '--fps', '10', '--durasi', '2', '--cpu', '--out', path.join(dir, 'json'), ...extra], { encoding: 'utf8' });
test('CB-03 --json: mulai, progres, selesai', () => {
  fs.mkdirSync(path.join(dir, 'json'), { recursive: true });
  const r = cli(code, '--json', '--thread', '1');
  ok(r.status === 0, r.stdout + r.stderr);
  const all = lines(r), first = all[0], last = all[all.length - 1];
  ok(first.tipe === 'mulai' && first.total_frame === 20 && first.worker >= 1 && first.encoder && first.renderer, r.stdout);
  ok(all.some((l) => l.tipe === 'progres' && l.frame === 20 && l.total === 20 && 'fps' in l && 'sisa_detik' in l), r.stdout);
  ok(last.tipe === 'selesai' && fs.existsSync(last.path) && last.detik > 0, r.stdout);
});
test('CB-03 --json: galat kode tidak diulang, berkas hilang tidak diulang', () => {
  const bad = path.join(dir, 'rusak.html');
  fs.writeFileSync(bad, '<script>window.motion={duration:1,setup(){},renderFrame(){ tidakAda(); }}</script>');
  for (const file of [bad, path.join(dir, 'tidak-ada.html')]) {
    const r = cli(file, '--json'), last = lines(r).pop();
    ok(r.status === 1 && last.tipe === 'galat' && last.pesan && last.bisa_diulang === false, r.stdout + r.stderr);
  }
});

// K-02 hanya ada di mesin Linux (aplikasi Windows tidak memakainya). SM_NV12=1 memaksa jalur NV12 tanpa NVENC.
if (process.platform === 'linux') {
const yuvSsim = (a, b) => Number(/All:([0-9.]+)/.exec(cp.spawnSync('ffmpeg', ['-hide_banner', '-i', a, '-i', b, '-lavfi', 'ssim', '-f', 'null', '-'], { encoding: 'utf8' }).stderr)[1]);
test('K-02 NV12: 80 frame berurutan, BT.709 rentang TV, mirip jalur JPEG', () => {
  // Runner tanpa GPU: WebGL2 perangkat lunak harus diminta sendiri.
  const gl = { SM_BROWSER_ARGS: '--use-angle=swiftshader --enable-unsafe-swiftshader' };
  const r = render('nv12', [], { SM_NV12: '1', ...gl }, false), j = render('jpeg', [], { SM_NV12: '0', ...gl }, false);
  ok(r.status === 0 && r.text.includes('NV12 dari GPU'), r.text.split('\n').slice(-4).join(' | '));
  ok(!j.text.includes('NV12'), j.text);
  ok(frames(r.video).length === 80, 'jumlah frame ' + frames(r.video).length);
  const tag = cp.execFileSync('ffprobe', ['-v', 'error', '-select_streams', 'v:0', '-show_entries', 'stream=color_space,color_range', '-of', 'csv=p=0', r.video], { encoding: 'utf8' });
  ok(tag.trim() === 'tv,bt709', 'tag warna ' + tag);
  ok(yuvSsim(r.video, j.video) >= 0.98, 'SSIM ' + yuvSsim(r.video, j.video));
});
test('Encoder pada FPS lebih rendah: hasil tetap 10 FPS, 8 detik, 80 frame', () => {
  const r = render('laju', [], { SM_ENC_FPS: '5' });
  ok(r.status === 0, r.text);
  const v = cp.execFileSync('ffprobe', ['-v', 'error', '-select_streams', 'v:0', '-show_entries', 'stream=avg_frame_rate,duration', '-of', 'csv=p=0', r.video], { encoding: 'utf8' }).trim().split(',');
  ok(v[0] === '10/1' && Math.abs(Number(v[1]) - 8) < 0.05, 'laju dan durasi ' + v);
  ok(frames(r.video).length === 80, 'jumlah frame ' + frames(r.video).length);
});
test('K-02 NV12 tidak bisa dipakai: kembali ke JPEG dan disebutkan sebabnya', () => {
  const dua = path.join(dir, 'dua.html');
  fs.writeFileSync(dua, fs.readFileSync(code, 'utf8') + '<div>teks</div>');
  const out = path.join(dir, 'dua-hasil');
  const r = cp.spawnSync(bin, ['cli', dua, '--res', '640x360', '--fps', '10', '--durasi', '8', '--worker', '1', '--out', out, '--kerja', out + '-kerja'], { env: { ...process.env, SM_NV12: '1' }, encoding: 'utf8' });
  ok(r.status === 0 && r.stdout.includes('NV12 gagal, memakai JPEG'), r.stdout + r.stderr);
  ok(frames(path.join(out, fs.readdirSync(out).find((f) => f.endsWith('.mp4')))).length === 80, 'jumlah frame');
});
}

fs.rmSync(dir, { recursive: true, force: true });
console.log(failed ? `\n${failed} gagal` : '\nsemua lulus');
process.exit(failed ? 1 : 0);
