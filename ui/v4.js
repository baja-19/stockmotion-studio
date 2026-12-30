/* Fitur versi 4 di antarmuka. Memakai st, call, el, dll. dari app.js. */
var shown = [], editing = null, schedAt = 0, paramTimer, codeDuration = null, lastError = '';
const logUi = (m) => call('log_ui', { message: String(m) }).catch(() => {});
window.addEventListener('error', (e) => logUi(`${e.message} (${e.filename?.split('/').pop()}:${e.lineno})`));
window.addEventListener('unhandledrejection', (e) => logUi(e.reason));

let onClose = null;
function modal(title, ...nodes) { closed(); $('mtitle').textContent = title; $('mbody').replaceChildren(...nodes); if (!$('modal').open) $('modal').show(); }
function closed() { const f = onClose; onClose = null; f?.(); }
$('mclose').onclick = () => $('modal').close();
$('modal').addEventListener('close', () => { if (!$('modal').open) closed(); });
const row = (...kids) => el('div', { className: 'row wrap' }, ...kids);
const button = (label, fn, cls = '') => el('button', { textContent: label, className: cls, onclick: async (e) => { const b = e.target; b.disabled = true; try { await fn(); } catch (x) { logUi(x); toast(String(x), 'err'); } b.disabled = false; } });
const text = (t, cls = '') => el('div', { textContent: t, className: cls });
function alertBox(msg, kind = '') { toast(msg, kind); }

/* E-02 riwayat: simpan versi sebelum kode berubah besar dan secara berkala. */
function remember() { call('version_save', { name: st.name, code: st.code }).catch(logUi); }
setInterval(remember, 120000);
$('history').onclick = async () => {
  remember();
  const list = await call('versions');
  modal('Riwayat versi kode', ...(list.length ? list.map((v) => row(el('span', { className: 'grow', textContent: `${new Date(v.created * 1000).toLocaleString('id')} · ${v.name} · ${v.lines} baris` }),
    button('Pulihkan', async () => { setCode(await call('version_get', { id: v.id }), '', st.projectDir); $('modal').close(); }))) : [text('Belum ada versi.')]));
};

/* E-03 pustaka template */
$('keep').onclick = async () => { $('keep').disabled = true; try { if (st.projectDir) await call('save_project', { dir: st.projectDir, code: settings().code }); await call('template_save', { settings: settings() }); toast(st.projectDir ? `index.html di folder proyek dan template "${st.name}" disimpan.` : `Template "${st.name}" disimpan.`); } catch (e) { toast(String(e), 'err'); } $('keep').disabled = false; };
/* E-01 panel parameter */
function showParams() {
  if ($('params').hidden) return;
  const p = Params.find(st.code);
  const apply = (code) => { st.code = code; Editor.set(code); changed(); };
  const colors = p.colors.map((c) => el('input', { type: 'color', value: c.value, title: c.raw, onchange: (e) => apply(Params.setColor(st.code, c.raw, e.target.value)) }));
  const texts = p.texts.map((t, i) => el('input', { value: t.value, title: 'Teks di dalam kode', onchange: (e) => { const now = Params.find(st.code).texts[i]; if (now) apply(Params.setText(st.code, now, e.target.value)); } }));
  $('params').replaceChildren(...(colors.length || texts.length ? [...colors, ...texts] : [text('Tidak ada warna #hex atau teks yang dikenali.')]));
}
$('parambtn').onclick = () => { $('params').hidden = !$('params').hidden; showParams(); };

/* C-01 durasi dari window.motion.duration */
window.addEventListener('message', (e) => {
  const d = e.data?.duration;
  if (!(d > 0) || e.source !== $('box').firstChild?.contentWindow) return;
  if (d !== codeDuration) {
    codeDuration = d;
    if (Math.abs(st.duration - d) > 0.001 && d <= 600) {
      st.duration = d; $('duration').value = d; $('scrub').max = d;
      $('durnote').textContent = `Diisi ${d} dtk dari kode`;
      call('save', { settings: settings() }).then((u) => { url = u; });
      adobe(); return;
    }
  }
  $('durnote').textContent = Math.abs(st.duration - d) > 0.001 ? `Kode: ${d} dtk. Isian berbeda, loop bisa putus.` : '';
});
window.addEventListener('message', (e) => { if (e.data?.error) lastError = String(e.data.error); });

/* C-03 nama pendek */
const extOf = () => ({ 'mov-h264': 'mov', 'mov-prores422': 'mov', 'mov-prores4444': 'mov', 'webm-vp9': 'webm', gif: 'gif', 'jpg-thumb': 'jpg' }[st.format] || 'mp4');
function shortName(name, max) {
  const chars = [...name.trim()];
  if (chars.length <= max) return chars.join('');
  const cut = chars.slice(0, max + 1).join(''), at = Math.max(cut.lastIndexOf(' '), cut.lastIndexOf('-'), cut.lastIndexOf('_'));
  return (at >= max / 2 ? cut.slice(0, at) : chars.slice(0, max).join('')).replace(/[ _.-]+$/, '');
}
function nameHint() {
  const max = 30 - extOf().length - 1;
  if ([...st.name].length <= max) { $('namehint').replaceChildren(); return; }
  const short = shortName(st.name, max);
  $('namehint').replaceChildren(el('span', { className: 'warn', textContent: 'Nama >30 karakter ditolak CSV. ' }), button(`Pakai "${short}"`, () => { st.name = short; $('name').value = short; changed(); }));
}

/* E-05 panduan safe area */
function guides() {
  const box = (l, t, r, b) => el('i', { style: `left:${l}%;top:${t}%;right:${r}%;bottom:${b}%` });
  const set = { safe: [box(5, 5, 5, 5), box(3.5, 3.5, 3.5, 3.5)], thirds: [box(33.33, 0, 33.33, 0), box(0, 33.33, 0, 33.33)], left: [box(5, 20, 55, 20)], right: [box(55, 20, 5, 20)] };
  return el('div', { className: 'guides' }, ...(set[$('guide').value] || []));
}
$('guide').onchange = () => { $('box').querySelector('.guides')?.replaceWith(guides()); };

/* Q-04 profiler */
$('prof').onclick = () => busy('Profil: menggambar satu frame di tiap detik…', async () => {
  const points = await call('profile', { settings: settings() });
  const c = el('canvas', { width: 780, height: 220 }), g = c.getContext('2d');
  const max = Math.max(...points.map((p) => p.ms), 1), w = 740 / points.length, mean = points.reduce((a, p) => a + p.ms, 0) / points.length;
  g.font = '11px sans-serif';
  points.forEach((p, i) => { g.fillStyle = p.ms > mean * 1.25 ? '#ff7b81' : '#5eead4'; g.fillRect(36 + i * w, 195 - p.ms / max * 175, Math.max(w - 1, 1), p.ms / max * 175); });
  g.fillStyle = '#e6e8ee'; g.fillText(`${max.toFixed(0)} ms`, 0, 22); g.fillText('0', 20, 197); g.fillText('detik 0', 36, 212); g.fillText(`${points.at(-1).second.toFixed(0)}`, 760, 212);
  const slow = [...points].sort((a, b) => b.ms - a.ms).slice(0, 3);
  say('');
  modal('Waktu gambar per detik video', c, text(`Paling berat: ${slow.map((p) => `detik ${p.second.toFixed(0)} (${p.ms.toFixed(0)} ms)`).join(', ')}`));
});

/* R-02 banyak output */
$('multi').onclick = () => {
  const options = [['4K', { size: '4K UHD' }], ['1080p', { size: '1080p' }], ['vertikal', { size: '1080p', ratio: '9:16' }], ['thumb', { format: 'jpg-thumb', preset: 'bebas' }]];
  const boxes = options.map(([name]) => el('input', { type: 'checkbox', checked: true }));
  modal('Satu klik banyak output', ...options.map(([name], i) => el('label', {}, boxes[i], ` ${name}`)),
    button('Masukkan ke antrean', async () => {
      const keep = { ...st }, fails = [];
      remember();
      for (const [i, [name, change]] of options.entries()) {
        if (!boxes[i].checked) continue;
        Object.assign(st, keep, change, { name: `${shortName(keep.name, 25 - name.length)} ${name}` });
        if (Math.max(...dims()) > 3840) st.supersample = false;
        try { await call('enqueue', { settings: settings() }); } catch (e) { fails.push(`${name}: ${e}`); }
      }
      Object.assign(st, keep); await jobs();
      fails.length ? modal('Sebagian gagal masuk antrean', ...fails.map((f) => text(f, 'err'))) : $('modal').close();
    }, 'primary'));
};

/* R-03 ubah job */
/* Pengaturan tersimpan (lebar, tinggi) dikembalikan menjadi pilihan resolusi dan rasio. */
function applySettings(next) {
  Object.assign(st, next);
  const long = Math.max(st.width, st.height), short = Math.min(st.width, st.height);
  st.ratio = st.width < st.height ? (short * 5 === long * 4 ? '4:5' : '9:16') : st.width === st.height ? '1:1' : '16:9';
  st.size = Object.keys(SIZES).find((k) => SIZES[k][1] === (st.ratio === '16:9' ? st.height : st.ratio === '9:16' || st.ratio === '4:5' ? long : short)) || st.size;
  codeDuration = null; sync(); changed();
}
async function editJob(id) {
  remember();
  applySettings(await call('job_get', { id }));
  editing = id;
  $('render').textContent = 'Simpan ke job';
  $('editing').replaceChildren(el('span', { className: 'warn', textContent: 'Mengubah job antrean ' }), button('Batal ubah', () => { stopEditing(); jobs(); }));
}
function stopEditing() { editing = null; $('editing').replaceChildren(); $('render').textContent = 'Render'; }

/* R-04 jadwal */
$('setsched').onclick = async () => {
  let at = 0;
  if ($('startat').value) {
    const [h, m] = $('startat').value.split(':').map(Number), d = new Date(); d.setHours(h, m, 0, 0);
    if (d <= Date.now()) d.setDate(d.getDate() + 1);
    at = d.getTime();
  }
  const after = $('after').value;
  if (after && !(await dialog.confirm(`Setelah antrean selesai, laptop akan ${after === 'sleep' ? 'sleep' : 'dimatikan'} (ada hitung mundur 60 detik yang bisa dibatalkan). Setuju?`))) { $('after').value = ''; return; }
  await call('schedule', { startAt: at, after });
  schedAt = at;
  $('schedinfo').textContent = [at ? `Mulai ${new Date(at).toLocaleString('id')}. Biarkan aplikasi terbuka dan laptop tidak sleep.` : '', after ? `Sesudahnya: ${after}.` : ''].join(' ');
  jobs();
};
event.listen('countdown', ({ payload }) => {
  const d = $('countdown');
  if (payload.left < 0) { d.close(); $('after').value = ''; return; }
  $('cdtext').textContent = `Antrean selesai. Laptop akan ${payload.action === 'sleep' ? 'sleep' : 'dimatikan'} dalam ${payload.left} detik.`;
  if (!d.open) d.showModal();
});
const cancelPower = async () => { await call('schedule', { startAt: schedAt, after: '' }); $('after').value = ''; $('schedinfo').textContent = 'Sleep/shutdown dibatalkan.'; $('countdown').close(); };
$('cdcancel').onclick = cancelPower;
$('countdown').addEventListener('cancel', (e) => { e.preventDefault(); cancelPower(); });

/* M-01, Q, M-02 di tab Aset */
const showQuality = (t) => { $('aquality').textContent = t || 'Belum diperiksa.'; };
const fill = (m) => { $('atitle').value = [...(m.title || '')].slice(0, 70).join(''); $('akeys').value = unique(Array.isArray(m.keywords) ? m.keywords.join(', ') : m.keywords || ''); countTitle(); $('aerr').textContent = 'Periksa isinya, lalu tekan Simpan.'; };
$('ameta').onclick = guard(async () => fill(await call('auto_meta', { id: current.id })));
$('aimeta').onclick = guard(async () => { $('aerr').textContent = 'Mengirim satu frame dan kode ke AI…'; fill(await call('ai_meta', { id: current.id })); });
$('acheck').onclick = guard(async () => { $('aquality').textContent = 'Memeriksa…'; showQuality(await call('quality', { id: current.id, again: true })); showVerdict(current.id); readyList(current.id); });
CATEGORIES.forEach((c, i) => $('bcat').add(new Option(`${i + 1}. ${c}`, String(i + 1))));
$('all').onclick = () => { const every = shown.every((a) => picked.has(a.id)); shown.forEach((a) => (every ? picked.delete(a.id) : picked.add(a.id))); assets(); };
let presetMap = {};
async function loadPresets() { presetMap = await call('presets'); $('preset-kw').replaceChildren(new Option('Preset keyword…', ''), ...Object.keys(presetMap).map((k) => new Option(k))); }
$('preset-kw').onchange = () => { if ($('preset-kw').value) $('bkeys').value = presetMap[$('preset-kw').value]; };
$('psave').onclick = () => {
  const name = el('input', { placeholder: 'Nama preset' });
  if (!$('bkeys').value.trim()) return alertBox('Isi keyword dulu.');
  modal('Simpan preset keyword', name, button('Simpan', async () => { if (!name.value.trim()) return; presetMap[name.value.trim()] = $('bkeys').value; await call('presets_save', { value: presetMap }); await loadPresets(); $('modal').close(); }, 'primary'));
};
$('bulk').onclick = async () => {
  if (!picked.size) return void ($('note').textContent = 'Centang aset dulu.');
  const n = await call('bulk_meta', { ids: [...picked], keywords: $('bkeys').value, category: $('bcat').value, status: $('bstat').value });
  await call('organize', { ids: [...picked], collection: $('bcoll').value || null, tags: $('btags').value, replaceTags: false });
  toast(`${n} aset diperbarui.`); assets();
};
async function exportCsv(path, offered = false) {
  try { $('note').textContent = `${await call('export_csv', { path, ids: [...picked] })} baris ditulis.`; }
  catch (e) {
    $('note').textContent = String(e);
    if (!offered && String(e).includes('30 karakter') && (await dialog.confirm('Ada nama file lebih dari 30 karakter. Ganti otomatis menjadi nama pendek?'))) { await call('shorten_names', { ids: [...picked] }); await assets(); await exportCsv(path, true); }
  }
}
loadPresets();

/* A-03 pintasan dan seret-lepas */
window.addEventListener('keydown', (e) => {
  if ($('detail').open || $('countdown').open || $('palette').open) return;
  if (e.key === 'Escape' && $('modal').open) return $('modal').close();
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); e.stopPropagation(); return openPalette(); }
  const ctrl = e.ctrlKey || e.metaKey;
  const hit = ctrl ? { Enter: 'render', e: 'estimate', o: 'open', s: 'keep' }[e.key] : null;
  if (hit === 'render' && $('render').disabled) { e.preventDefault(); return toast(reason || 'Render belum bisa dijalankan.', 'warn'); }
  if (hit) { e.preventDefault(); e.stopPropagation(); if (!$(hit).disabled) $(hit).click(); }
  else if (ctrl && '123'.includes(e.key)) { e.preventDefault(); tab(['studio', 'aset', 'jual'][e.key - 1]); }
  else if (e.code === 'Space' && !$('studio').hidden && !e.target.closest('input,select,button,textarea,.cm-editor')) { e.preventDefault(); $('play').click(); }
}, true);
event.listen('tauri://drag-drop', async ({ payload }) => {
  const p = payload.paths?.find((x) => /\.(html?|js|svg)$/i.test(x));
  if (!p) return say('Seret file .html, .js, atau .svg.', 'warn');
  try { const code = await call('read_file', { path: p }); tab('studio'); setCode(code, /<title>([^<]+)<\/title>/i.exec(code)?.[1] || p.split(/[\\/]/).pop().replace(/\.\w+$/, '')); } catch (e) { showError(String(e)); }
});

/* P-08: fitur yang jarang dipakai baru dimuat saat dibuka. */
let lazyLoad;
const need = () => lazyLoad || (lazyLoad = new Promise((ok, fail) => { const s = el('script', { src: 'lazy.js', onload: ok, onerror: () => fail(new Error('Gagal memuat fitur')) }); document.body.append(s); }));
const later = (name) => (...args) => need().then(() => Lazy[name](...args)).catch((e) => { logUi(e); toast(String(e), 'err'); });
function sales() { return later('sales')(); }
function systemCheck() { return later('systemCheck')(); }
$('ai').onclick = later('ai'); $('tools').onclick = later('tools'); $('library').onclick = later('gallery'); $('gallery').onclick = later('gallery');
$('variants').onclick = later('variants'); $('package').onclick = later('project'); $('folder').onclick = later('folder');
call('schedule_get').then((s) => { schedAt = s.startAt; $('after').value = s.after; });
boot();
