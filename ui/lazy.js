/* Dimuat hanya saat dibutuhkan (P-08). */
window.Lazy = (() => {
async function gallery() {
  const mine = await call('templates');
  const tiles = await previews([...Object.entries(TEMPLATES).map(([name, code]) => ({ name, code })), ...mine.map((t) => ({ name: `★ ${t.name}`, code: t.code, id: t.id, plain: t.name }))],
    (item) => { setCode(item.code, item.plain || item.name.replace(/ \(.*\)$/, '')); $('modal').close(); });
  modal('Galeri template', el('small', { className: 'muted', textContent: 'Arahkan kursor atau fokus untuk melihat geraknya. Klik untuk memakai.' }), el('div', { className: 'gallery' }, ...tiles.nodes),
    ...mine.map((t) => row(el('span', { className: 'grow', textContent: t.name }), button('Hapus', async () => { if (await dialog.confirm(`Hapus template "${t.name}"?`)) { await call('template_delete', { id: t.id }); gallery(); } }))));
  onClose = tiles.close;
}

/* Pratinjau bergerak: digambar diam, bergerak hanya saat disorot agar ringan. */
async function previews(items, pick) {
  const urls = [], stops = [];
  const nodes = await Promise.all(items.map(async (item) => {
    const url = await call('preview_doc', { code: item.code }); urls.push(url);
    const frame = el('iframe', { src: `${url}?seed=1&w=640&h=360`, tabIndex: -1, title: item.name, loading: 'lazy' });
    frame.setAttribute('sandbox', 'allow-scripts');
    const screen = el('div', { className: 'screen' }, frame);
    let timer, at = 2;
    const send = () => frame.contentWindow?.postMessage({ seek: at }, '*');
    const start = () => { stop(); timer = setInterval(() => { at = (at + 0.066) % 60; send(); }, 66); };
    const stop = () => clearInterval(timer);
    frame.onload = () => { frame.style.transform = `scale(${screen.clientWidth / 640})`; send(); };
    stops.push(stop);
    return el('button', { className: 'tile', onclick: () => pick(item), onmouseenter: start, onmouseleave: stop, onfocus: start, onblur: stop }, screen, el('span', { textContent: item.name }));
  }));
  return { nodes, close: () => { stops.forEach((s) => s()); $('mbody').replaceChildren(); call('preview_drop', { urls }); } };
}

/* N-03 varian komposisi dan gerak */
async function variants() {
  const list = Params.variants(st.code);
  if (!list.length) return toast('Varian hanya untuk kode berkontrak window.motion yang memakai canvas 2D.', 'warn');
  const tiles = await previews(list, (v) => { setCode(v.code, `${st.name} ${v.name}`.slice(0, 40), st.projectDir); $('modal').close(); });
  modal('Varian konsep', el('small', { className: 'muted', textContent: 'Mengubah komposisi atau irama gerak. Kode lama ada di Riwayat. Tetap nilai sendiri apakah cukup berbeda.' }), el('div', { className: 'gallery' }, ...tiles.nodes));
  onClose = tiles.close;
}

/* N-01 folder proyek dan N-11 paket */
async function folder() {
  const dir = await dialog.open({ directory: true });
  if (!dir) return;
  const code = await call('open_project', { dir });
  setCode(code, dir.split(/[\\/]/).filter(Boolean).pop(), dir);
}
function project() {
  modal('Paket proyek', text('Satu file berisi kode, pengaturan, dan aset folder proyek, untuk dipindah ke laptop lain.'),
    row(button('Ekspor paket', async () => { const path = await dialog.save({ defaultPath: `${st.name || 'proyek'}.smproj` }); if (path) toast(`Paket dibuat (${await call('export_package', { settings: settings(), path })} berkas aset).`); }, 'primary'),
      button('Impor paket', async () => {
        const path = await dialog.open({ filters: [{ name: 'Paket StockMotion', extensions: ['smproj'] }] });
        if (!path) return;
        const into = await dialog.open({ directory: true, title: 'Folder untuk aset proyek' });
        if (!into) return;
        const s = await call('import_package', { path, into });
        s.outDir = st.outDir; applySettings(s); $('modal').close(); toast('Paket diimpor.');
      })));
}

/* P-01, P-02 */
async function performance_() {
  const out = el('div', { className: 'muted', textContent: '' });
  const log = await call('perf_read');
  const rows = log.map((p) => el('tr', {}, el('td', { textContent: new Date(p.pada * 1000).toLocaleString('id') }),
    el('td', { textContent: p.jenis === 'buka' ? 'Buka aplikasi' : `${p.nama} ${p.ukuran} (${p.frame} frame)` }),
    el('td', { textContent: `${p.total.toFixed(1)} dtk`, title: (p.tahap || []).map(([n, s]) => `${n} ${s.toFixed(1)} dtk`).join(', ') })));
  modal('Uji performa', row(button('Bandingkan JPEG dan WebCodecs', async () => {
    out.textContent = 'Menguji 30 frame…';
    const r = await call('bench', { settings: settings() });
    out.textContent = r.error || `${r.width}×${r.height}: JPEG ${r.jpegMs.toFixed(1)} ms/frame · sampai ke aplikasi ${r.pipelineMs.toFixed(1)} ms/frame · ${r.codec ? `WebCodecs ${r.codec} ${r.webcodecsMs.toFixed(1)} ms/frame` : 'WebCodecs tidak tersedia'} · buka worker ${r.bukaDtk.toFixed(2)} dtk. WebCodecs belum dipakai untuk render.`;
  })), out, el('b', { textContent: 'Catatan terakhir' }), rows.length ? el('table', {}, ...rows) : text('Belum ada catatan.'));
}
/* E-04 asisten AI */
async function ai() {
  const cfg = await call('ai_config');
  const on = el('input', { type: 'checkbox', checked: cfg.enabled });
  const key = el('input', { type: 'password', placeholder: cfg.hasKey ? 'Kunci tersimpan (isi untuk mengganti)' : 'Kunci API Anthropic (sk-ant-…)', className: 'grow' });
  const model = el('input', { value: cfg.model, title: 'Nama model' });
  const save = (forget) => call('ai_save', { enabled: on.checked, model: model.value, key: forget ? '' : key.value, forget });
  const setup = [row(el('label', {}, on, ' Aktifkan AI'), key, model, button('Simpan', async () => { await save(false); ai(); }), button('Hapus kunci', async () => { await save(true); ai(); })),
    text(cfg.canStore ? 'Kunci disimpan terenkripsi oleh Windows (DPAPI).' : 'Di sistem ini kunci hanya disimpan sampai aplikasi ditutup.')];
  if (!cfg.enabled || !cfg.hasKey) return modal('Asisten AI', ...setup, text('Aktifkan dan isi kunci API untuk memakai asisten. Render tetap jalan tanpa AI dan tanpa internet.'));
  const mode = el('select'); [['ubah', 'Ubah kode sekarang'], ['baru', 'Buat baru'], ['perbaiki', 'Perbaiki error']].forEach(([v, l]) => mode.add(new Option(l, v)));
  if (lastError) mode.value = 'perbaiki';
  const ask = el('textarea', { rows: 4, placeholder: 'Tema, judul, gerakan, warna…' });
  const out = el('textarea', { rows: 12, hidden: true });
  const use = button('Pakai kode ini', () => { st.aiCode = true; setCode(out.value, '', st.projectDir); lastError = ''; $('modal').close(); }, 'primary'); use.hidden = true;
  modal('Asisten AI', ...setup, row(mode, text('Perintah dan kode Anda dikirim ke Anthropic saat menekan Kirim.')), ask, lastError ? text(`Error terakhir: ${lastError}`, 'err') : text(''),
    row(button('Kirim', async () => { use.hidden = out.hidden = true; const r = await call('ai_run', { mode: mode.value, instruction: ask.value, code: st.code, error: lastError }); out.value = r; out.hidden = use.hidden = false; }), use), out);
}
/* M-04 dan M-05 */
const table = (head, rows) => el('table', {}, el('tr', {}, ...head.map((h) => el('th', { textContent: h }))), ...rows.map((r) => el('tr', {}, ...r.map((c) => (c instanceof Node ? el('td', {}, c) : el('td', { textContent: c }))))));
async function sales() {
  const [d, list, themes] = await Promise.all([call('dashboard'), call('moments'), call('themes')]);
  const peak = Math.max(...themes.map((t) => t[1]), 1);
  const lead = Number(localStorage.getItem('lead') || 60), today = new Date(); today.setHours(0, 0, 0, 0);
  const money = (v) => v.toLocaleString('id', { maximumFractionDigits: 2 });
  const upcoming = list.map(([name, date], i) => ({ name, date, i, due: Math.round((new Date(date + 'T00:00') - today) / 864e5) - lead })).filter((m) => m.due + lead >= 0).sort((a, b) => a.due - b.due);
  const days = el('input', { type: 'number', min: 0, max: 365, value: lead, onchange: (e) => { localStorage.setItem('lead', e.target.value); sales(); } });
  const name = el('input', { placeholder: 'Nama momen' }), date = el('input', { type: 'date' });
  const save = async (value) => { await call('moments_save', { value }); sales(); };
  const block = (title, head, rows, empty) => [el('h3', { textContent: title }), rows.length ? table(head, rows) : text(empty)];
  $('jual').replaceChildren(
    row(button('Impor CSV pendapatan', async () => { const p = await dialog.open({ filters: [{ name: 'CSV', extensions: ['csv', 'txt'] }] }); if (p) { const n = await call('import_sales', { path: p }); await sales(); alertBox(`${n} baris baru diimpor.`); } }),
      el('b', { textContent: `Total ${money(d.total[0])} dari ${d.total[1]} penjualan` })),
    ...block('Status aset', ['Status', 'Jumlah'], d.status, 'Belum ada aset.'),
    ...block('Alasan ditolak', ['Alasan', 'Jumlah'], d.reasons, 'Belum ada. Isi status "ditolak" dan alasannya di tab Aset.'),
    ...block('Pendapatan per tema (koleksi atau tag pertama)', ['Tema', 'Jumlah', ''], themes.map(([n, v]) => [n, money(v), el('div', { className: 'barcell' }, el('div', { className: 'bar', style: `width:${v / peak * 100}%` }))]), 'Impor CSV pendapatan dan isi koleksi aset.'),
    ...block('Pendapatan per bulan', ['Bulan', 'Jumlah'], d.months.map(([m, v]) => [m || '(tanpa tanggal)', money(v)]), 'Belum ada data.'),
    ...block('Aset terlaris', ['Nama', 'Jumlah'], d.top.map(([n, v]) => [n, money(v)]), 'Belum ada data.'),
    el('h3', { textContent: 'Kalender momen' }), row(el('label', {}, 'Unggah ', days, ' hari sebelum momen'), name, date, button('Tambah', () => { if (name.value && date.value) return save([...list, [name.value, date.value]]); })),
    table(['Momen', 'Tanggal', 'Tenggat unggah', ''], upcoming.map((m) => [m.name, m.date, el('span', { className: m.due < 0 ? 'bad' : m.due <= 14 ? 'warn' : '', textContent: m.due < 0 ? `lewat ${-m.due} hari` : `${m.due} hari lagi` }), button('Hapus', () => save(list.filter((_, i) => i !== m.i)))])),
    text('Tanggal momen Islam dan Imlek perlu dicek ulang dengan kalender resmi.'));
}

/* R-01, A-01, A-02, A-04 */
async function systemCheck() {
  modal('Pemeriksaan sistem', text('Memeriksa browser, FFmpeg, encoder GPU, dan disk…'));
  const list = await call('system_check', { outDir: st.outDir });
  const fix = (c) => {
    if (c.ok) return [];
    if (c.name === 'FFmpeg' || c.name === 'FFprobe') return [button('Buka folder pemasang', () => call('open_fix', { what: 'ffmpeg' }))];
    if (c.name.startsWith('Browser')) return [button('Unduh Microsoft Edge', () => call('open_fix', { what: 'browser' }))];
    if (c.name === 'Ruang disk') return [button('Ganti folder hasil', async () => { const d = await dialog.open({ directory: true }); if (d) { st.outDir = d; changed(); await systemCheck(); } })];
    return [];
  };
  modal('Pemeriksaan sistem', ...list.map((c) => row(el('span', { className: `grow ${c.ok ? 'good' : c.name === 'Encoder GPU' ? 'warn' : 'bad'}`, textContent: `${c.ok ? '✓' : '✗'} ${c.name}: ${c.detail}` }), ...fix(c))),
    row(button('Periksa ulang', async () => { await checkFfmpeg(); await systemCheck(); }, 'primary')));
}
async function showLog() {
  const area = el('textarea', { rows: 18, readOnly: true, value: await call('read_log') });
  modal('Log error', area, row(button('Salin', async () => { area.select(); try { await navigator.clipboard.writeText(area.value); } catch { document.execCommand('copy'); } }, 'primary')));
}
const tools = () => modal('Alat',
  row(button('Uji performa', performance_)),
  row(button('Pemeriksaan sistem', systemCheck), button('Log error', showLog), button('Panduan awal', () => { $('modal').close(); startCoach(); })),
  row(button('Cadangkan', async () => { const p = await dialog.save({ defaultPath: `stockmotion-cadangan-${new Date().toISOString().slice(0, 10)}.db` }); if (p) { await call('backup', { path: p }); alertBox('Cadangan dibuat. Kunci API dan file video tidak ikut.'); } }),
    button('Pulihkan', async () => { const p = await dialog.open({ filters: [{ name: 'Cadangan', extensions: ['db'] }] }); if (p && (await dialog.confirm('Data aplikasi sekarang akan diganti dengan isi cadangan. Lanjutkan?'))) { await call('restore', { path: p }); location.reload(); } }),
    button('Bersihkan file sementara', async () => { const r = await call('cleaner', { remove: false }); if (!r.count) return alertBox('Sudah bersih.'); if (await dialog.confirm(`Hapus ${r.count} item sementara (${size(r.bytes)})? Video hasil tidak ikut terhapus.`)) await call('cleaner', { remove: true }); })),
  text('Pintasan: Ctrl+Enter render · Ctrl+E estimasi · Ctrl+O buka · Ctrl+S simpan template · Spasi putar/jeda · Ctrl+1/2/3 pindah tab. File HTML bisa diseret ke jendela.'));


return { gallery, variants, folder, project, ai, sales, systemCheck, tools };
})();
