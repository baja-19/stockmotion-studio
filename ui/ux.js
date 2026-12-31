/* Tata letak, tema, notifikasi, pesan error, palet perintah, meter, dan panduan awal. */
const store = {
  get(k, d) { try { const v = localStorage.getItem('sm-' + k); return v === null ? d : JSON.parse(v); } catch { return d; } },
  set(k, v) { try { localStorage.setItem('sm-' + k, JSON.stringify(v)); } catch { /* penyimpanan tidak tersedia */ } },
};

/* U-06 notifikasi kecil */
function toast(message, kind = '') {
  const t = el('div', { className: `toast ${kind}`, textContent: message, onclick: () => t.remove() });
  $('toasts').append(t);
  setTimeout(() => t.remove(), kind === 'err' ? 12000 : 5000);
}

/* U-07 pesan error: penyebab, baris, dan tindakan */
const CAUSES = [
  [/Kode memuat berkas dari internet/i, 'Pustaka dari CDN diblokir agar render konsisten. Unduh pustaka tersebut dan gunakan berkas lokal di folder proyek.'],
  [/is not defined/i, 'Ada nama yang dipakai tetapi belum dibuat. Periksa ejaannya.'],
  [/is not a function/i, 'Sesuatu dipanggil sebagai fungsi padahal bukan.'],
  [/(of|property).*(undefined|null)|(undefined|null) is not an object/i, 'Membaca isi dari nilai yang kosong. Pastikan elemen atau data sudah ada.'],
  [/syntaxerror|unexpected|expected/i, 'Salah tulis: kurung, koma, atau tanda kutip kurang atau berlebih.'],
  [/gagal memuat/i, 'Ada berkas yang tidak bisa dimuat. Aset luar diblokir; pakai folder proyek.'],
  [/browser tidak merespons/i, 'Worker browser macet atau kehabisan memori. Turunkan resolusi atau pakai mode Hemat.'],
  [/ruang disk/i, 'Kosongkan disk atau pindahkan folder hasil.'],
];
function errorBar(message) {
  const bar = $('errbar');
  if (!message) { bar.hidden = true; return; }
  const line = /\(baris (\d+)\)/.exec(message)?.[1];
  const act = (label, fn) => el('button', { textContent: label, onclick: fn });
  bar.replaceChildren(el('div', {}, el('b', { textContent: CAUSES.find(([re]) => re.test(message))?.[1] || 'Kode atau render bermasalah.' })), el('div', { className: 'err', textContent: message }),
    ...(line ? [act(`Lompat ke baris ${line}`, () => { $('studio').classList.remove('no-ed'); Editor.mark(Number(line)); document.querySelector('.cm-errline')?.scrollIntoView({ block: 'center' }); })] : []),
    act('Perbaiki dengan AI', () => { lastError = message; $('ai').click(); }),
    act('Salin', async () => { try { await navigator.clipboard.writeText(message); toast('Disalin.'); } catch { toast('Tidak bisa menyalin.', 'warn'); } }),
    act('Tutup', () => errorBar()));
  bar.hidden = false;
}

/* Meter RAM, CPU, GPU di header */
function meters(m, ram) {
  const one = (label, v) => el('span', { className: `meter ${v > 92 ? 'max' : v > 80 ? 'hi' : ''}` }, el('span', { textContent: label }), el('i', {}, el('b', { style: `width:${Math.max(0, Math.min(100, v))}%` })), el('span', { textContent: v < 0 ? '–' : `${v.toFixed(0)}%` }));
  $('monitor').replaceChildren(one('RAM', ram), one('CPU', m.cpu), one('GPU', m.gpu));
  $('monitor').title = `RAM aplikasi ${(m.ramApp / 1e9).toFixed(2)} GB · disk kosong ${size(m.diskFree)} · encoder GPU ${m.gpuEncode < 0 ? '–' : m.gpuEncode + '%'}. Klik untuk grafik.`;
}

/* U-01 panel bisa diubah ukuran dan dilipat; posisi tersimpan */
const layout = store.get('layout', {});
const studio = $('studio');
function applyLayout() {
  if (layout.ed) studio.style.setProperty('--ed', layout.ed + 'px');
  if (layout.set) studio.style.setProperty('--set', layout.set + 'px');
  if (layout.q) studio.style.setProperty('--q', layout.q + 'px');
  for (const k of ['ed', 'set', 'q']) studio.classList.toggle('no-' + k, !!layout['no' + k]);
  $('qtoggle').textContent = layout.noq ? '▸ Antrean' : '▾ Antrean';
  $('qtoggle').setAttribute('aria-expanded', String(!layout.noq));
}
let fitTimer;
function moved() { applyLayout(); store.set('layout', layout); clearTimeout(fitTimer); fitTimer = setTimeout(frame, 150); }
function toggle(k) { layout['no' + k] = !layout['no' + k]; moved(); }
function resize(k, px) {
  const room = { ed: innerWidth - (layout.noset ? 0 : $('settings').offsetWidth) - 380, set: innerWidth * 0.45, q: innerHeight * 0.5 }[k];
  layout['no' + k] = false;
  layout[k] = Math.round(Math.max({ ed: 220, set: 240, q: 80 }[k], Math.min(px, room)));
  moved();
}
for (const [id, k, pane] of [['split-ed', 'ed', 'edpane'], ['split-set', 'set', 'settings'], ['split-q', 'q', 'queue']]) {
  const bar = $(id);
  const now = () => (k === 'q' ? $(pane).offsetHeight : $(pane).offsetWidth);
  bar.onpointerdown = (e) => {
    const from = k === 'q' ? e.clientY : e.clientX, start = now(), sign = k === 'ed' ? 1 : -1;
    bar.setPointerCapture(e.pointerId);
    $('stage').style.pointerEvents = 'none';
    bar.onpointermove = (m) => resize(k, start + sign * ((k === 'q' ? m.clientY : m.clientX) - from));
    bar.onpointerup = () => { bar.onpointermove = bar.onpointerup = null; $('stage').style.pointerEvents = ''; };
  };
  bar.ondblclick = () => toggle(k);
  bar.onkeydown = (e) => {
    const step = { ArrowLeft: k === 'set' ? 24 : -24, ArrowRight: k === 'set' ? -24 : 24, ArrowUp: 24, ArrowDown: -24 }[e.key];
    if (e.key === 'Enter') { e.preventDefault(); toggle(k); } else if (step) { e.preventDefault(); resize(k, now() + step); }
  };
}
$('qtoggle').onclick = () => toggle('q');
applyLayout();

/* U-03 mode Sederhana dan Ahli */
function setMode(simple) {
  document.body.classList.toggle('simple', simple);
  $('simple').setAttribute('aria-pressed', String(simple)); $('expert').setAttribute('aria-pressed', String(!simple));
  store.set('simple', simple);
}
$('simple').onclick = () => setMode(true); $('expert').onclick = () => setMode(false);
setMode(store.get('simple', true));

/* U-08 dan U-09: tema dan ukuran teks */
const look = store.get('look', { theme: matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark', fs: 14 });
function applyLook() { document.documentElement.dataset.theme = look.theme; document.documentElement.style.setProperty('--fs', look.fs + 'px'); store.set('look', look); }
const setTheme = () => { look.theme = look.theme === 'light' ? 'dark' : 'light'; applyLook(); };
const textSize = (d) => { look.fs = Math.max(12, Math.min(20, look.fs + d)); applyLook(); };
$('look').onclick = () => modal('Tampilan', row(button('Ganti tema gelap/terang', setTheme), button('A− teks lebih kecil', () => textSize(-1)), button('A+ teks lebih besar', () => textSize(1))));
applyLook();

/* U-05 palet perintah */
function commands() {
  const click = (id) => () => { if (!$(id).disabled) $(id).click(); };
  const go = (name, id) => () => { tab(name); if (id) click(id)(); };
  return [
    ['Render video', go('studio', 'render'), 'Ctrl+Enter'], ['Cek loop', go('studio', 'loop')], ['Banyak output (4K, 1080p, vertikal)', go('studio', 'multi')],
    ['Putar atau jeda pratinjau', go('studio', 'play'), 'Spasi'], ['Galeri template', go('studio', 'gallery')], ['Varian konsep', go('studio', 'variants')], ['Buka file', go('studio', 'open'), 'Ctrl+O'],
    ['Buka folder proyek', go('studio', 'folder')], ['Tempel kode', go('studio', 'paste')], ['Simpan sebagai template', go('studio', 'keep'), 'Ctrl+S'], ['Riwayat kode', go('studio', 'history')],
    ['Asisten AI', go('studio', 'ai')], ['Parameter warna dan teks', go('studio', 'parambtn')], ['Profil adegan', go('studio', 'prof')], ['Paket proyek', go('studio', 'package')],
    ['Buka Aset', () => tab('aset'), 'Ctrl+2'], ['Buka Penjualan dan Kalender', () => tab('jual'), 'Ctrl+3'], ['Buka Studio', () => tab('studio'), 'Ctrl+1'],
    ['Lipat atau buka editor', () => toggle('ed')], ['Lipat atau buka pengaturan', () => toggle('set')], ['Lipat atau buka antrean', () => toggle('q')],
    ['Mode Sederhana', () => setMode(true)], ['Mode Ahli', () => setMode(false)], ['Ganti tema gelap/terang', setTheme], ['Perbesar teks', () => textSize(1)], ['Perkecil teks', () => textSize(-1)],
    ['Alat: log, cadangan, performa, pemeriksaan', click('tools')], ['Panduan awal', startCoach],
  ];
}
let hits = [], at = 0;
function listCommands() {
  const words = $('pinput').value.toLowerCase().split(/\s+/).filter(Boolean);
  hits = commands().filter(([name]) => words.every((w) => name.toLowerCase().includes(w)));
  at = Math.max(0, Math.min(at, hits.length - 1));
  $('plist').replaceChildren(...hits.map(([name, run, key], i) => { const b = el('button', { textContent: key ? `${name}  —  ${key}` : name, onclick: () => { $('palette').close(); run(); } }); b.setAttribute('role', 'option'); b.setAttribute('aria-selected', String(i === at)); return b; }));
  $('plist').children[at]?.scrollIntoView({ block: 'nearest' });
}
function openPalette() { $('pinput').value = ''; at = 0; listCommands(); $('palette').showModal(); $('pinput').focus(); }
$('cmd').onclick = openPalette;
$('pinput').oninput = () => { at = 0; listCommands(); };
$('pinput').onkeydown = (e) => {
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); at = (at + (e.key === 'ArrowDown' ? 1 : hits.length - 1)) % Math.max(hits.length, 1); listCommands(); }
  else if (e.key === 'Enter' && hits[at]) { e.preventDefault(); $('palette').close(); hits[at][1](); }
};

/* U-04 panduan sampai video pertama */
const STEPS = [
  ['gallery', '1. Pilih template', 'Tekan "Template", lalu klik salah satu contoh. Atau tempel kode Anda sendiri.'],
  ['play', '2. Lihat hasilnya', 'Tekan "Putar" untuk melihat geraknya.'],
  ['preset', '3. Pilih tujuan', 'Pilih preset, misalnya Adobe Stock. Pengaturan lain ada di mode Ahli.'],
  ['render', '4. Buat video', 'Tekan "Render". Progres muncul di Antrean; hasilnya ada di tab Aset.'],
];
function startCoach(step = 0) {
  document.querySelector('.coached')?.classList.remove('coached');
  if (typeof step !== 'number') step = 0;
  if (step >= STEPS.length) { $('coach').hidden = true; return; }
  tab('studio');
  const [id, title, body] = STEPS[step];
  $(id).classList.add('coached');
  $('coach').replaceChildren(el('b', { textContent: title }), el('p', { textContent: body }),
    el('div', { className: 'row' }, el('button', { textContent: step === STEPS.length - 1 ? 'Selesai' : 'Lanjut', className: 'primary', onclick: () => startCoach(step + 1) }), el('button', { textContent: 'Lewati', onclick: () => startCoach(STEPS.length) })));
  $('coach').hidden = false;
}
new ResizeObserver(() => { drawn = ''; drawGrid(); }).observe($('aset'));
