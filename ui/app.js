const { invoke, event, dialog } = window.__TAURI__;
const call = invoke || window.__TAURI__.core.invoke;
const $ = (id) => document.getElementById(id);
const el = (tag, props = {}, ...kids) => { const e = Object.assign(document.createElement(tag), props); e.append(...kids); return e; };

const TEMPLATES = {
  'Gelombang (loop)': `<canvas id="c"></canvas>
<script>
const c = document.getElementById('c'), x = c.getContext('2d');
let W, H;
window.motion = {
  duration: 10,
  setup(w, h) { W = c.width = w; H = c.height = h; },
  renderFrame(t) {
    const f = t / 10;
    x.fillStyle = '#0b1020'; x.fillRect(0, 0, W, H);
    for (let k = 0; k < 7; k++) {
      x.beginPath(); x.moveTo(0, H);
      for (let i = 0; i <= 120; i++) x.lineTo(i / 120 * W, H * (.3 + k * .09) + Math.sin(i / 120 * 9 + f * Math.PI * 2 * (k % 3 + 1) + k) * H * .06);
      x.lineTo(W, H); x.fillStyle = 'hsla(' + (190 + k * 22) + ',80%,55%,.45)'; x.fill();
    }
  }
};
</script>`,
  'Cincin berputar (CSS)': `<title>Cincin berputar</title><style>
body { background: #0b1020; display: grid; place-items: center; }
div { position: absolute; border-radius: 50%; border: 1.2vmin solid transparent; animation: putar linear infinite; }
@keyframes putar { to { transform: rotate(360deg); } }
</style>
<div style="width:70vmin;height:70vmin;border-top-color:#5eead4;animation-duration:5s"></div>
<div style="width:52vmin;height:52vmin;border-top-color:#f472b6;animation-duration:2.5s"></div>
<div style="width:34vmin;height:34vmin;border-top-color:#fbbf24;animation-duration:2s"></div>`,
};
const SIZES = { '720p': [1280, 720], '1080p': [1920, 1080], '4K UHD': [3840, 2160], 'DCI 4K': [4096, 2160], '8K UHD': [7680, 4320] };
const FORMATS = { 'mp4-h264': 'MP4 H.264', 'mov-h264': 'MOV H.264', 'mov-prores422': 'MOV ProRes 422 HQ', 'mov-prores4444': 'MOV ProRes 4444', 'mp4-h265': 'MP4 H.265', 'mp4-av1': 'MP4 AV1', 'webm-vp9': 'WebM VP9', gif: 'GIF', 'png-seq': 'Urutan PNG', 'jpg-thumb': 'Thumbnail JPG' };
Object.assign(TEMPLATES, EXTRA_TEMPLATES);
Object.keys(SIZES).forEach((k) => $('size').add(new Option(k)));
[23.98, 24, 25, 29.97, 30, 50, 59.94, 60, 120, 144].forEach((f) => $('fps').add(new Option(f)));
Object.entries(FORMATS).forEach(([v, l]) => $('format').add(new Option(l, v)));
Object.keys(TEMPLATES).forEach((k) => $('template').add(new Option(k)));

const NUM = ['duration', 'fps', 'seed', 'subframes', 'rangeFrom', 'rangeTo', 'speed'], TEXT = ['name', 'preset', 'size', 'ratio', 'format', 'mode'], CHECK = ['gpu', 'fast', 'supersample', 'dither', 'alpha', 'aiCode'];
let st = { code: TEMPLATES['Gelombang (loop)'], name: 'gelombang', preset: 'bebas', size: '1080p', ratio: '16:9', fps: 30, duration: 10, seed: 1, format: 'mp4-h264', mode: 'seimbang', subframes: 1, rangeFrom: 0, rangeTo: 0, gpu: true, fast: true, supersample: false, dither: false, alpha: false, aiCode: true, outDir: '', speed: 1, projectDir: '' };
let previewScale = 1, awaiting = 0, costs = [];
let planned = false, url = '', t = 0, playing = false, timer, lastProgress = {};

function dims() {
  const [w, h] = SIZES[st.size];
  return st.ratio === '9:16' ? [h, w] : st.ratio === '1:1' ? [h, h] : st.ratio === '4:5' ? [h * 4 / 5 | 0, h] : [w, h];
}
function settings() { const [width, height] = dims(); return { ...st, width: width - width % 2, height: height - height % 2 }; }
const hasContract = () => /motion\s*=|\.renderFrame\s*=/.test(st.code);
const dur = (s) => (s < 90 ? `${Math.ceil(s)} dtk` : s < 5400 ? `${(s / 60).toFixed(1)} mnt` : `${(s / 3600).toFixed(1)} jam`);
const size = (b) => (b > 1e9 ? `${(b / 1e9).toFixed(2)} GB` : `${(b / 1e6).toFixed(0)} MB`);
const say = (text, cls = '') => { $('status').classList.remove('stale'); $('status').replaceChildren(el('span', { className: cls, textContent: text })); };

const CATEGORIES = ['Animals', 'Buildings and Architecture', 'Business', 'Drinks', 'The Environment', 'States of Mind', 'Food', 'Graphic Resources', 'Hobbies and Leisure', 'Industry', 'Landscapes', 'Lifestyle', 'People', 'Plants and Flowers', 'Culture and Religion', 'Science', 'Social Issues', 'Sports', 'Technology', 'Transport', 'Travel'];
$('acat').add(new Option('—', ''));
CATEGORIES.forEach((c, i) => $('acat').add(new Option(`${i + 1}. ${c}`, String(i + 1))));
const picked = new Set();
function sync() {
  const tooBig = Math.max(...dims()) > 3840; if (tooBig) st.supersample = false; $('supersample').disabled = tooBig;
  NUM.concat(TEXT).forEach((k) => { $(k).value = st[k]; });
  CHECK.forEach((k) => { $(k).checked = st[k]; });
  Editor.set(st.code);
}
function changed() { clearTimeout(paramTimer); paramTimer = setTimeout(showParams, 400); nameHint(); planned = false; plan = null; loopResult = null; sequential = false; staleEstimate(); validate(); Editor.mark(0); adobe(); clearTimeout(timer); timer = setTimeout(reload, 700); errorBar(); }
async function reload() {
  url = await call('save', { settings: settings() });
  t = 0; $('scrub').value = 0; frame();
}
function frame() {
  if (!url || $('studio').hidden) return;
  const [w, h] = dims();
  const base = (hasContract() ? 720 : 1080) * (hasContract() ? previewScale : 1);
  const k = base / Math.min(w, h), lw = Math.round(w * k), lh = Math.round(h * k);
  const fit = Math.min($('stage').clientWidth / lw, $('stage').clientHeight / lh);
  const f = el('iframe', { src: `${url}?seed=${st.seed}&w=${lw}&h=${lh}&speed=${st.speed}`, title: 'Pratinjau' });
  f.setAttribute('sandbox', 'allow-scripts');
  Object.assign(f.style, { width: lw + 'px', height: lh + 'px', transform: `scale(${fit})` });
  Object.assign($('box').style, { width: lw * fit + 'px', height: lh * fit + 'px' });
  $('box').replaceChildren(f, guides());
  awaiting = 0; costs = [];
  f.onload = () => seek(t);
  $('time').textContent = `${t.toFixed(2)} / ${st.duration} dtk`;
  shownAt = 0;
}
/* Waktu pratinjau dibulatkan ke frame render, jadi gambar di posisi geser sama dengan hasilnya. */
let sequential = false, shownAt = 0;
const frameTime = (v) => Math.min(Math.round(v * st.fps), Math.max(0, Math.round(st.duration * st.fps) - 1)) / st.fps;
const stateful = () => !hasContract() || sequential;
const seek = (v) => {
  const at = frameTime(v); shownAt = at;
  $('box').firstChild?.contentWindow.postMessage({ seek: at, fps: st.fps, step: sequential }, '*');
  $('time').textContent = `${at.toFixed(2)} / ${st.duration} dtk · frame ${Math.round(at * st.fps)}`;
};
const showError = (text) => { errorBar(text); const m = /\(baris (\d+)\)/.exec(text); if (m) Editor.mark(Number(m[1])); };
window.addEventListener('message', (e) => { if (e.data?.error) showError(String(e.data.error)); });
window.addEventListener('resize', frame);

$('scrub').oninput = () => { stopPlaying(); const v = Number($('scrub').value); const back = stateful() && frameTime(v) < shownAt; t = v; back ? frame() : seek(t); };
function stopPlaying() {
  if (!playing) return;
  playing = false; $('play').textContent = 'Putar';
  if (previewScale < 1) { previewScale = 1; frame(); }
}
/* Frame berikutnya baru diminta setelah yang lama selesai digambar, agar antarmuka tetap tanggap.
   Bila terlalu berat saat diputar, resolusi pratinjau diturunkan sementara. */
window.addEventListener('message', (e) => {
  if (e.data?.done === undefined || e.source !== $('box').firstChild?.contentWindow) return;
  awaiting = 0;
  if (!playing || !hasContract()) return;
  costs.push(e.data.done);
  if (costs.length >= 20) {
    const average = costs.reduce((a, b) => a + b) / costs.length; costs = [];
    if (average > 30 && previewScale > 0.4) { previewScale *= 0.7; frame(); }
  }
});
document.addEventListener('visibilitychange', () => { if (document.hidden) stopPlaying(); });
$('play').onclick = () => {
  if (playing) return stopPlaying();
  playing = true; $('play').textContent = 'Jeda';
  let prev = performance.now();
  const tick = (now) => {
    if (!playing) { $('play').textContent = 'Putar'; return; }
    t += (now - prev) / 1000; prev = now;
    if (t >= st.duration) { t = 0; if (stateful()) frame(); }
    $('scrub').value = t; if (!awaiting || now - awaiting > 1000) { awaiting = now; seek(t); } requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
};

function setCode(code, name, projectDir = '') {
  const title = /<title>([^<]+)<\/title>/i.exec(code)?.[1];
  remember(); st.projectDir = projectDir; st.code = code; st.name = (name || title || st.name).replace(/[^\p{L}\p{N} _.-]/gu, '').trim();
  sync(); changed();
}
Editor.init($('code'), (code) => { st.code = code; changed(); });
NUM.forEach((k) => { $(k).onchange = () => { st[k] = Number($(k).value); $('scrub').max = st.duration; changed(); }; });
TEXT.forEach((k) => { $(k).onchange = () => {
  st[k] = $(k).value;
  if (k === 'preset') {
    if (st.preset === 'adobe') Object.assign(st, { size: '4K UHD', fps: 30, format: 'mp4-h264', ratio: st.ratio === '9:16' ? '9:16' : '16:9' });
    if (st.preset === 'master') Object.assign(st, { size: '8K UHD', fps: 144, format: 'mp4-h265' });
    if (st.preset === 'youtube') Object.assign(st, { ratio: '16:9', format: 'mp4-h264' });
    if (st.preset === 'reels') Object.assign(st, { ratio: '9:16', size: '1080p', fps: 30, format: 'mp4-h264' });
    sync();
  }
  changed();
}; });
CHECK.forEach((k) => { $(k).onchange = () => { st[k] = $(k).checked; changed(); }; });
['size', 'ratio'].forEach((k) => $(k).addEventListener('change', sync));
$('template').onchange = () => { const k = $('template').value; if (k) setCode(TEMPLATES[k], k); $('template').value = ''; };
$('open').onclick = async () => {
  const p = await dialog.open({ filters: [{ name: 'Animasi', extensions: ['html', 'htm', 'js', 'svg'] }] });
  if (p) { const code = await call('read_file', { path: p }); setCode(code, /<title>([^<]+)<\/title>/i.exec(code)?.[1] || p.split(/[\\/]/).pop().replace(/\.\w+$/, '')); }
};
$('paste').onclick = async () => { try { setCode(await navigator.clipboard.readText()); } catch { say('Tekan Ctrl+V di editor untuk menempel.', 'warn'); } };
$('clear').onclick = () => setCode('');
$('outdir').onclick = async () => { const d = await dialog.open({ directory: true }); if (d) { st.outDir = d; changed(); } };

/* Alasan datang dari aturan yang sama dengan saat render. */
let reason = '', hasFfmpeg = true, asked = 0;
async function validate() {
  const turn = ++asked;
  const why = hasFfmpeg ? await call('validate', { settings: settings() }) : 'FFmpeg belum terpasang.';
  if (turn !== asked) return;
  reason = why; $('why').textContent = why;
  $('render').disabled = !!why; $('estimate').disabled = !!why || working;
}
async function checkFfmpeg() {
  hasFfmpeg = await call('ffmpeg_ok');
  $('ffbar').hidden = hasFfmpeg;
  await validate();
}
$('ffagain').onclick = async () => { await checkFfmpeg(); if (hasFfmpeg) toast('FFmpeg ditemukan.'); else toast('FFmpeg masih belum ditemukan.', 'warn'); };

/* Estimasi lama tetap terlihat tetapi ditandai usang, lalu dihitung ulang setelah pengaturan diam. */
let estimateTimer, working = false;
function staleEstimate() {
  clearTimeout(estimateTimer);
  if (!$('status').querySelector('.estimate')) return $('status').replaceChildren();
  if (!$('status').classList.contains('stale')) {
    $('status').classList.add('stale');
    $('status').prepend(el('b', { className: 'stale-note warn', textContent: 'Estimasi usang: pengaturan sudah berubah.' }));
  }
  estimateTimer = setTimeout(() => { if (!reason && !rendering && !working) runEstimate(); }, 2500);
}
function runEstimate() {
  const asked = JSON.stringify(settings());
  return busy('Kalibrasi: merender frame sampel dari seluruh durasi…', async () => {
    const p = await call('estimate', { settings: JSON.parse(asked) });
    showPlan(p); planned = true;
    if (asked !== JSON.stringify(settings())) staleEstimate();
  });
}

async function busy(label, fn) {
  working = true;
  const buttons = [$('loop'), $('estimate')];
  buttons.forEach((b) => { b.disabled = true; }); say(label);
  try { await fn(); } catch (e) { showError(String(e)); }
  buttons.forEach((b) => { b.disabled = false; });
  working = false; validate();
}
let plan = null, loopResult = null;
/* Pemeriksaan preset Adobe sebelum render. */
function adobe() {
  const s = settings(), long = Math.max(s.width, s.height), short = Math.min(s.width, s.height);
  const rows = [
    ['Format', ['mp4-h264', 'mov-h264', 'mov-prores422'].includes(s.format)],
    ['Resolusi', long <= 4096 && short >= 1080],
    ['FPS', [23.98, 24, 25, 29.97, 30, 50, 59.94, 60].includes(s.fps)],
    ['Durasi 5–60 dtk', s.duration >= 5 && s.duration <= 60 && !(s.rangeTo > s.rangeFrom)],
    ['Ukuran ≤ 3,9 GB', plan ? plan.bytes <= 3.9e9 : null],
    ['Loop mulus', loopResult === null ? null : loopResult < 0.5],
  ];
  $('adobe').hidden = s.preset !== 'adobe';
  $('adobe').replaceChildren(el('b', { textContent: 'Cek Adobe:' }), ...rows.map(([name, ok]) => el('span', { className: ok === false ? 'bad' : ok ? 'good' : 'warn', textContent: `${ok === false ? '✗' : ok ? '✓' : '?'} ${name}` })),
    el('span', { className: 'warn', textContent: s.aiCode ? 'Centang label AI di portal' : '' }));
}
function showPlan(p) {
  plan = p; sequential = p.sequential; adobe();
  const s = settings();
  $('status').classList.remove('stale');
  $('status').replaceChildren(el('span', { className: 'estimate', textContent: `${p.frames} frame · ±${dur(p.low)}–${dur(p.high)} · selesai sekitar ${new Date(Date.now() + p.seconds * 1000).toLocaleTimeString('id', { hour: '2-digit', minute: '2-digit' })} · ukuran ±${size(p.bytes)} · disk perlu ±${size(p.disk)}${diskFree ? `, tersedia ${size(diskFree)}` : ''} · ${p.workers} worker · ${p.encoder} · ${s.width}×${s.height}` }),
    el('small', { textContent: `${p.stages} · GPU gambar: ${p.gpuRenderer}` }),
    ...p.warnings.map((w) => el('span', { className: 'warn', textContent: w })),
    ...(diskFree && p.disk > diskFree ? [el('span', { className: 'bad', textContent: `Ruang disk kurang: butuh ${size(p.disk)}, tersedia ${size(diskFree)}.` }), el('button', { textContent: 'Ganti folder', onclick: () => $('outdir').click() })] : []));
}
$('estimate').onclick = () => { remember(); return runEstimate(); };
$('loop').onclick = () => busy('Mengecek loop…', async () => { const c = await call('loop_check', { settings: settings() }); loopResult = c; adobe(); say(c < 0.5 ? `Loop mulus (piksel berbeda ${c.toFixed(2)}%)` : `Loop belum mulus: ${c.toFixed(1)}% piksel berbeda`, c < 0.5 ? '' : 'warn'); });
$('render').onclick = async () => { if (reason) return toast(reason, 'warn'); try { remember(); if (editing) { await call('job_update', { id: editing, settings: settings() }); stopEditing(); await jobs(); return; } await call('enqueue', { settings: settings() }); if (!planned) say('Masuk antrean. Estimasi muncul setelah kalibrasi singkat.'); await jobs(); } catch (e) { say(String(e), 'err'); } };

const STATUS = { antre: 'Antre', kalibrasi: 'Kalibrasi', render: 'Render', jeda: 'Dijeda', tanya: 'Menunggu persetujuan', gabung: 'Gabung & verifikasi', gagal: 'Gagal', selesai: 'Selesai', batal: 'Dibatalkan' };
const BUTTONS = { atas: ['⤒', 'Prioritaskan'], naik: ['↑', 'Naikkan'], turun: ['↓', 'Turunkan'], ubah: ['Ubah'], jeda: ['Jeda'], lanjut: ['Lanjut'], gpu: ['Coba GPU lagi', 'Lanjut dari potongan yang tersimpan'], cpu: ['Pakai CPU', 'Render ulang dari awal dengan CPU. Potongan GPU disimpan sampai hasilnya jadi'], batal: ['Batal'], coba: ['Coba lagi'], log: ['Salin log'], buka: ['Buka folder'], aset: ['Lihat aset'], hapus: ['Hapus'] };
let rendering = false, diskFree = 0;
async function jobAction(job, action) {
  if (action === 'atas' || action === 'naik' || action === 'turun') await call('job_move', { id: job.id, how: action === 'atas' ? 'puncak' : action });
  else if (action === 'ubah') return editJob(job.id);
  else if (action === 'log') { try { await navigator.clipboard.writeText(`${job.name}\n${job.message}`); toast('Log disalin.'); } catch { toast('Tidak bisa menyalin.', 'warn'); } return; }
  else if (action === 'buka') return call('job_reveal', { id: job.id }).catch((e) => toast(String(e), 'err'));
  else if (action === 'aset') { $('search').value = job.output.split(/[\\/]/).pop(); $('coll').value = ''; return tab('aset'); }
  else await call('control', { id: job.id, action: action === 'coba' ? 'lanjut' : action });
  return jobs();
}
async function changeFolder(job) {
  const dir = await dialog.open({ directory: true });
  if (!dir) return;
  const saved = await call('job_get', { id: job.id });
  await call('job_update', { id: job.id, settings: { ...saved, outDir: dir } });
  return jobs();
}
/* S-04: tindakan yang sesuai dengan penyebab kegagalan. */
function fixes(job) {
  const out = [], line = /\(baris (\d+)\)/.exec(job.message)?.[1];
  if (job.message.includes('Ruang disk kurang')) out.push(el('button', { textContent: 'Ganti folder', onclick: () => changeFolder(job) }));
  if (line) out.push(el('button', { textContent: `Lompat ke baris ${line}`, onclick: async () => { await editJob(job.id); tab('studio'); $('studio').classList.remove('no-ed'); Editor.mark(Number(line)); document.querySelector('.cm-errline')?.scrollIntoView({ block: 'center' }); } }));
  return out;
}
const tone = (message) => (message.includes('Syarat Adobe: GAGAL') ? 'bad' : message.includes('Syarat Adobe: PERINGATAN') || message.includes('Encoder GPU gagal') ? 'warn' : message.includes('Syarat Adobe: LULUS') ? 'good' : '');
async function jobs() {
  const list = await call('jobs');
  if (editing && !list.some((j) => j.id === editing && j.status !== 'selesai')) stopEditing();
  rendering = list.some((j) => ['antre', 'kalibrasi', 'render', 'gabung'].includes(j.status));
  if (!editing) $('render').textContent = rendering ? 'Tambah ke antrean' : 'Render';
  $('qsummary').textContent = list.length ? `${list.filter((j) => j.status === 'selesai').length} selesai dari ${list.length}` : '';
  $('jobs').replaceChildren(...list.map((j) => {
    const p = lastProgress[j.id];
    const head = el('div', { className: 'row' }, el('b', { className: 'grow', textContent: j.name }), el('span', { className: 'state', textContent: STATUS[j.status] || j.status }),
      ...j.actions.map((a) => el('button', { textContent: BUTTONS[a][0], title: BUTTONS[a][1] || '', onclick: () => jobAction(j, a) })));
    const box = el('div', { className: 'job' }, head);
    box.dataset.status = j.status;
    if (j.status === 'antre' && schedAt > Date.now()) box.append(el('small', { textContent: `Menunggu jadwal ${new Date(schedAt).toLocaleString('id')}` }));
    if (j.status === 'kalibrasi') box.append(el('small', { textContent: 'Mengukur beberapa frame sampel…' }));
    if (j.status === 'gabung') box.append(el('small', { textContent: 'Menyatukan potongan dan memeriksa file…' }));
    if (j.status === 'render') box.append(el('progress', { id: 'bar' + j.id, max: p?.total || 1, value: p?.done || 0 }), el('small', { id: 'eta' + j.id, textContent: p ? progressText(p) : 'Memulai…' }));
    if (j.message) box.append(el('small', { className: j.status === 'gagal' ? 'err' : tone(j.message), textContent: j.message }));
    if (j.status === 'gagal') { const extra = fixes(j); if (extra.length) box.append(el('div', { className: 'row' }, ...extra)); }
    return box;
  }), ...(list.length ? [] : [el('div', { className: 'empty', textContent: 'Antrean kosong. Tekan Render (Ctrl+Enter) untuk membuat video.' })]));
}
event.listen('notice', ({ payload }) => toast(String(payload), 'warn'));
const progressText = (p) => `${p.done}/${p.total} frame · ${p.fps.toFixed(2)} fps · berjalan ${dur(p.elapsed)} · sisa ±${dur(p.eta * 0.9)}–${dur(p.eta * 1.15)} · selesai sekitar ${new Date(Date.now() + p.eta * 1000).toLocaleTimeString('id', { hour: '2-digit', minute: '2-digit' })} · ${p.workers} worker`;
event.listen('jobs', () => { jobs(); assets(); });
event.listen('progress', ({ payload }) => {
  lastProgress[payload.id] = payload.p;
  const bar = $('bar' + payload.id);
  if (bar) { bar.max = payload.p.total; bar.value = payload.p.done; $('eta' + payload.id).textContent = progressText(payload.p); }
});

/* Monitor sumber daya */
const history = [];
setInterval(async () => {
  const m = await call('monitor');
  if (!m.ramTotal) return;
  diskFree = m.diskFree;
  const ram = m.ramUsed / m.ramTotal * 100;
  meters(m, ram);
  history.push([ram, m.cpu, Math.max(m.gpu, 0)]); if (history.length > 300) history.shift();
  if (!$('graph').hidden) {
    const g = $('graph').getContext('2d'); g.clearRect(0, 0, 900, 140);
    ['#5eead4', '#fbbf24', '#f472b6'].forEach((col, k) => { g.strokeStyle = col; g.beginPath(); history.forEach((h, i) => g.lineTo(i * 3, 138 - h[k] * 1.3)); g.stroke(); g.fillStyle = col; g.fillText(['RAM', 'CPU', 'GPU'][k], 8 + k * 40, 12); });
  }
}, 1000);
$('monitor').onclick = () => { $('graph').hidden = !$('graph').hidden; };

/* Tab Aset */
let current = null, listed = [], drawn = '', query = 0;
async function assets() {
  if ($('aset').hidden) return;
  const turn = ++query;
  if (!listed.length) $('grid').replaceChildren(el('div', { className: 'empty', textContent: 'Memuat aset…' }));
  const [all, colls] = await Promise.all([call('assets', { search: $('search').value, sort: $('sort').value }), call('collections')]);
  if (turn !== query) return;
  const chosen = $('coll').value;
  $('coll').replaceChildren(new Option('Semua koleksi', ''), ...colls.map((c) => new Option(c)));
  $('coll').value = colls.includes(chosen) ? chosen : '';
  $('colls').replaceChildren(...colls.map((c) => new Option(c)));
  listed = $('coll').value ? all.filter((a) => a.collection === $('coll').value) : all;
  shown = listed; drawn = '';
  drawGrid();
}
const VERDICT = { lulus: ['Lulus', 'good'], peringatan: ['Peringatan', 'warn'], gagal: ['Gagal', 'bad'] };
const unique = (text) => { const seen = new Set(); return text.split(',').map((k) => k.trim()).filter((k) => k && !seen.has(k.toLowerCase()) && seen.add(k.toLowerCase())).join(', '); };
const countTitle = () => { $('tcount').textContent = `${$('atitle').value.length}/70`; };
$('atitle').addEventListener('input', countTitle);
['akeys', 'bkeys'].forEach((id) => $(id).addEventListener('change', () => { $(id).value = unique($(id).value); }));
async function showVerdict(id) {
  $('verdict').replaceChildren();
  const v = await call('verdict', { id }).catch(() => null);
  if (current?.id !== id) return;
  if (!v) return $('verdict').replaceChildren(el('span', { className: 'muted', textContent: 'Syarat Adobe belum diperiksa. Tekan "Periksa kualitas".' }));
  const [word, cls] = VERDICT[v.state];
  $('verdict').replaceChildren(el('b', { className: cls, textContent: `Syarat Adobe: ${word}` }),
    el('ul', {}, ...v.items.map((i) => el('li', { className: VERDICT[i.state][1], textContent: `${i.state === 'lulus' ? '✓' : i.state === 'gagal' ? '✗' : '!'} ${i.name}: ${i.detail}` }))));
}
const card = (a) => {
  const open = () => detail(a);
  return el('div', { className: 'card', tabIndex: 0, onclick: open, onkeydown: (e) => { if (e.key === 'Enter' && e.target === e.currentTarget) open(); } },
    el('input', { type: 'checkbox', checked: picked.has(a.id), title: 'Pilih', onclick: (e) => { e.stopPropagation(); e.target.checked ? picked.add(a.id) : picked.delete(a.id); } }),
    a.thumb ? el('img', { src: a.thumb, loading: 'lazy', decoding: 'async', alt: '' }) : el('div', { className: 'ph' }),
    el('div', {}, el('b', { textContent: a.name, title: a.name }), ...(a.verdict ? [el('span', { className: `badge ${VERDICT[a.verdict][1]}`, textContent: VERDICT[a.verdict][0] })] : []), el('div', { textContent: a.info.split(' · ').slice(0, 2).join(' · '), title: a.info }),
      el('div', { className: 'muted', textContent: `${size(a.size)} · ${a.status}${a.collection ? ' · ' + a.collection : ''}${a.ai ? ' · AI' : ''}${a.missing ? ' · FILE HILANG' : ''}` })));
};
/* Hanya baris yang terlihat yang dibuat, jadi ribuan aset tetap ringan. */
function drawGrid() {
  const grid = $('grid'), view = $('aset');
  if (view.hidden) return;
  grid.classList.toggle('blank', !listed.length);
  if (!listed.length) { grid.style.paddingTop = grid.style.paddingBottom = '0'; grid.replaceChildren(el('div', { className: 'empty', textContent: $('search').value || $('coll').value ? 'Tidak ada aset yang cocok.' : 'Belum ada video. Render satu video di Studio, atau tekan "Impor folder".' })); return; }
  const list = grid.classList.contains('list');
  const cols = list ? 1 : Math.max(1, Math.floor((grid.clientWidth + 12) / 242));
  const rowH = list ? 104 : 244, rows = Math.ceil(listed.length / cols);
  const top = Math.max(0, view.scrollTop - grid.offsetTop + view.offsetTop);
  const first = Math.max(0, Math.min(rows - 1, Math.floor(top / rowH) - 2)), last = Math.min(rows, Math.ceil((top + view.clientHeight) / rowH) + 2);
  const key = `${first}:${last}:${cols}:${listed.length}`;
  if (key === drawn) return;
  drawn = key;
  grid.style.setProperty('--cols', cols);
  grid.style.paddingTop = first * rowH + 'px'; grid.style.paddingBottom = (rows - last) * rowH + 'px';
  grid.replaceChildren(...listed.slice(first * cols, last * cols).map(card));
}
$('aset').addEventListener('scroll', () => requestAnimationFrame(drawGrid), { passive: true });
window.addEventListener('resize', () => { drawn = ''; drawGrid(); });
async function detail(a) {
  current = a; $('aerr').textContent = 'Menyiapkan pratinjau…';
  $('video').removeAttribute('src'); $('aquality').textContent = ''; call('quality', { id: a.id, again: false }).then(showQuality, () => {});
  call('asset_url', { id: a.id }).then((u) => { if (current === a) { $('video').src = u; $('aerr').textContent = ''; } }, (e) => { $('aerr').textContent = String(e); });
  $('dinfo').textContent = `${a.info}${a.renderSeconds ? ' · lama render ' + dur(a.renderSeconds) : ''}`;
  $('aname').value = a.name; $('atitle').value = a.title; $('akeys').value = a.keywords; $('acat').value = a.category; $('astatus').value = a.status; $('areason').value = a.reason;
  $('acoll').value = a.collection; $('atags').value = a.tags;
  $('detail').showModal();
  countTitle(); showVerdict(a.id);
  readyList(a.id);
}
async function readyList(id) {
  $('ready').replaceChildren(el('li', { textContent: 'Memeriksa…' }));
  const items = await call('checklist', { id }).catch((e) => [{ label: String(e), state: 'gagal' }]);
  if (current?.id !== id) return;
  const mark = { ok: ['✓', 'good'], gagal: ['✗', 'bad'], cek: ['☐', 'warn'] };
  $('ready').replaceChildren(...items.map((i) => el('li', { className: mark[i.state][1], textContent: `${mark[i.state][0]} ${i.label}` })));
}
const close = () => { $('video').removeAttribute('src'); $('video').load(); $('detail').close(); assets(); };
const guard = (fn) => async () => { try { await fn(); } catch (e) { $('aerr').textContent = String(e); } };
$('asave').onclick = guard(async () => {
  await call('asset_meta', { id: current.id, title: $('atitle').value, keywords: $('akeys').value, category: $('acat').value, status: $('astatus').value, reason: $('areason').value });
  await call('organize', { ids: [current.id], collection: $('acoll').value, tags: $('atags').value, replaceTags: true });
  if ($('aname').value !== current.name) { $('video').removeAttribute('src'); $('video').load(); await call('asset_rename', { id: current.id, name: $('aname').value }); }
  close();
});
$('areveal').onclick = guard(() => call('asset_reveal', { id: current.id }));
$('adelete').onclick = guard(async () => { if (await dialog.confirm(`Pindahkan "${current.name}" ke Recycle Bin?`)) { $('video').removeAttribute('src'); $('video').load(); await call('asset_delete', { id: current.id }); close(); } });
$('aopen').onclick = guard(async () => { const s = await call('asset_settings', { id: current.id }); Object.assign(st, s); sync(); changed(); close(); tab('studio'); });
$('aclose').onclick = close;
let searchTimer;
$('search').oninput = () => { clearTimeout(searchTimer); searchTimer = setTimeout(assets, 200); };
$('sort').onchange = assets; $('coll').onchange = assets;
$('view').onclick = () => { $('grid').classList.toggle('list'); $('view').textContent = $('grid').classList.contains('list') ? 'Tampilan kotak' : 'Tampilan daftar'; drawn = ''; drawGrid(); };
$('import').onclick = async () => { const d = await dialog.open({ directory: true }); if (d) { $('note').textContent = 'Mengimpor…'; $('note').textContent = `${await call('import_folder', { dir: d })} video diimpor.`; assets(); } };
$('csv').onclick = async () => { const p = await dialog.save({ defaultPath: 'metadata.csv' }); if (p) { await exportCsv(p); } };
function tab(name) {
  stopPlaying(); if (name !== 'studio') $('box').replaceChildren();
  document.querySelectorAll('.tab').forEach((b) => b.classList.toggle('on', b.dataset.tab === name));
  $('studio').hidden = name !== 'studio'; $('aset').hidden = name !== 'aset'; $('jual').hidden = name !== 'jual';
  name === 'aset' ? assets() : name === 'jual' ? sales() : frame();
}
document.querySelectorAll('.tab').forEach((b) => { b.onclick = () => tab(b.dataset.tab); });

window.boot = () => call('load').then((r) => {
  Object.assign(st, r.draft || {}); st.outDir = st.outDir || r.outDir;
  $('scrub').max = st.duration; sync(); reload(); jobs(); showParams(); nameHint();
  const checking = checkFfmpeg();
  if (!r.checked) { systemCheck(); startCoach(); }
  else checking.then(async () => { if (!hasFfmpeg || (await call('browser_ok')) === false) systemCheck(); });
  call('ready');
});
