/* Jam virtual: dimuat sebelum kode pengguna. */
(() => {
  const q = new URLSearchParams(location.search);
  const seed = Number(q.get('seed') || 1), speed = Number(q.get('speed') || 1), W = Number(q.get('w') || 1920), H = Number(q.get('h') || 1080);
  let a = seed >>> 0;
  Math.random = () => { a = (a + 0x6D2B79F5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  /* crypto ikut seed, dengan urutan sendiri agar hasil Math.random yang lama tidak bergeser. */
  let c = (seed ^ 0x9E3779B9) >>> 0;
  const byte = () => { c = (c + 0x6D2B79F5) >>> 0; let t = c; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return (t ^ (t >>> 14)) >>> 24; };
  const realRandomValues = crypto.getRandomValues.bind(crypto);
  crypto.getRandomValues = (arr) => {
    realRandomValues(arr); // tetap menolak tipe dan ukuran yang tidak sah
    const b = new Uint8Array(arr.buffer, arr.byteOffset, arr.byteLength);
    for (let i = 0; i < b.length; i++) b[i] = byte();
    return arr;
  };
  crypto.randomUUID = () => {
    const h = [...crypto.getRandomValues(new Uint8Array(16))].map((v, i) => (i === 6 ? (v & 15) | 64 : i === 8 ? (v & 63) | 128 : v).toString(16).padStart(2, '0')).join('');
    return h.replace(/(.{8})(.{4})(.{4})(.{4})/, '$1-$2-$3-$4-');
  };
  let now = 0, ids = 1, rafs = [], timers = [];
  const RealDate = Date, EPOCH = 1767225600000;
  window.Date = class extends RealDate { constructor(...x) { super(...(x.length ? x : [EPOCH + now])); } static now() { return EPOCH + now; } };
  const realNow = performance.now.bind(performance);
  performance.now = () => now;
  let scripted = false;
  const realTimeout = window.setTimeout.bind(window);
  window.requestAnimationFrame = (f) => { scripted = true; rafs.push([ids, f]); return ids++; };
  window.cancelAnimationFrame = (id) => { rafs = rafs.filter((r) => r[0] !== id); };
  const add = (f, ms, rep, args) => { scripted = true; const d = Math.max(rep ? 1 : 0, Number(ms) || 0); timers.push({ id: ids, at: now + d, f, rep: rep ? d : 0, args }); return ids++; };
  window.setTimeout = (f, ms, ...x) => add(f, ms, false, x);
  window.setInterval = (f, ms, ...x) => add(f, ms, true, x);
  window.clearTimeout = window.clearInterval = (id) => { timers = timers.filter((t) => t.id !== id); };
  const errors = [], failedRemote = new Set(), warnings = new Set();
  let workerUsed = false;
  const warn = (message) => {
    if (warnings.has(message)) return;
    warnings.add(message);
    if (parent !== window) parent.postMessage({ warning: [...warnings].join(' ') }, '*');
  };
  for (const type of ['Worker', 'SharedWorker']) {
    const Native = window[type];
    if (typeof Native !== 'function') continue;
    try {
      window[type] = new Proxy(Native, {
        construct(target, args, newTarget) {
          workerUsed = true;
          warn('Web Worker terdeteksi; jam virtual dan timer di dalam worker tidak dikendalikan.');
          return Reflect.construct(target, args, newTarget);
        },
      });
    } catch { /* browser lama: penanda Web Worker tidak tersedia */ }
  }
  const report = (message) => {
    const urls = [...failedRemote];
    const m = urls.length && !String(message).startsWith('Kode memuat berkas dari internet:')
      ? `Kode memuat berkas dari internet: ${urls.join(', ')} | ${message}`
      : String(message);
    errors.push(m);
    if (parent !== window) parent.postMessage({ error: m }, '*');
  };
  const remoteAddress = (raw) => {
    if (typeof raw !== 'string' || !raw) return null;
    try {
      const u = new URL(raw, location.href);
      return ['http:', 'https:'].includes(u.protocol) && u.origin !== location.origin ? u.href : null;
    } catch { return null; }
  };
  const reportRemote = (raw) => {
    const url = remoteAddress(raw);
    if (!url || failedRemote.has(url)) return false;
    failedRemote.add(url);
    const message = `Kode memuat berkas dari internet: ${[...failedRemote].join(', ')}`;
    errors.push(message);
    if (parent !== window) parent.postMessage({ error: message }, '*');
    return true;
  };
  const resourceUrl = (target) => target && target !== window
    ? target.src || target.href || target.currentSrc || target.getAttribute?.('src') || target.getAttribute?.('href') || ''
    : '';
  // Capture diperlukan karena error dari elemen script/link/image tidak bubble.
  window.addEventListener('error', (e) => {
    if (reportRemote(resourceUrl(e.target))) return;
    report((e.message || 'Gagal memuat') + (e.lineno ? ' (baris ' + e.lineno + ')' : ''));
  }, true);
  const realFetch = typeof window.fetch === 'function' ? window.fetch.bind(window) : null;
  if (realFetch) window.fetch = (input, ...args) => {
    const url = remoteAddress(typeof input === 'string' ? input : input?.url);
    return realFetch(input, ...args).catch((e) => { if (url) reportRemote(url); throw e; });
  };
  const realXhrOpen = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function (method, url, ...args) {
    const address = remoteAddress(String(url));
    if (address) this.addEventListener('error', () => reportRemote(address), { once: true });
    return realXhrOpen.call(this, method, url, ...args);
  };
  window.addEventListener('unhandledrejection', (e) => {
    const detail = String(e.reason?.stack || e.reason || '');
    const url = /https?:\/\/[^\s)'\"]+/.exec(detail)?.[0];
    if (url) reportRemote(url);
  });
  const line = (e) => { const l = /:(\d+):\d+\)?$/m.exec(e.stack || ''); return l ? ' (baris ' + l[1] + ')' : ''; };
  const guard = (fn) => { try { fn(); } catch (e) { report(String(e.message || e) + line(e)); } };
  const born = new WeakMap(), known = new Set();
  /* Animasi yang ada sejak dimuat dipatok mulai di 0, di worker mana pun. */
  const adopt = (at) => { for (const an of document.getAnimations()) if (!born.has(an)) { born.set(an, at); known.add(an); an.pause(); } };
  let ready = null;
  const init = () => ready || (ready = (async () => {
    if (document.readyState !== 'complete') await new Promise((r) => window.addEventListener('load', r, { once: true }));
    await document.fonts.ready;
    if (window.motion && window.motion.setup) { try { await window.motion.setup(W, H, seed); } catch (e) { report('setup: ' + e.message + line(e)); } }
    if (document.querySelector('video,audio')) warn('Elemen video/audio terdeteksi; waktu pemutarannya tidak dikendalikan oleh jam virtual.');
    adopt(0);
  })());
  async function seek(t) {
    await init();
    // Pengali kecepatan. Untuk kode berkontrak waktunya tetap berputar di dalam durasi loop.
    if (speed !== 1) { const d = window.motion && window.motion.renderFrame && window.motion.duration; t = d > 0 ? (t * speed) % d : t * speed; }
    const target = t * 1000;
    if (window.motion && window.motion.renderFrame) {
      now = target;
      try { await window.motion.renderFrame(t); } catch (e) { report('renderFrame: ' + e.message + line(e)); }
    } else {
      let n = 0;
      for (;;) {
        timers.sort((x, y) => x.at - y.at || x.id - y.id);
        const k = timers[0];
        if (!k || k.at > target || ++n > 100000) break;
        now = k.at;
        if (k.rep) k.at += k.rep; else timers.shift();
        if (typeof k.f === 'function') guard(() => k.f(...k.args));
      }
      now = target;
      const run = rafs; rafs = [];
      run.forEach(([, f]) => guard(() => f(now)));
    }
    adopt(target);
    for (const an of known) guard(() => { an.pause(); an.currentTime = target - born.get(an); });
    document.querySelectorAll('svg').forEach((s) => { if (s.pauseAnimations) { s.pauseAnimations(); s.setCurrentTime(t); } });
  }
  /* Jalur cepat: kode berkontrak dengan satu canvas penuh diambil langsung dari canvas. */
  const solo = () => {
    const c = document.querySelectorAll('canvas');
    if (!(window.motion && window.motion.renderFrame) || c.length !== 1 || c[0].width !== W || c[0].height !== H) return null;
    const extra = [...document.body.children].some((e) => e !== c[0] && !['SCRIPT', 'STYLE'].includes(e.tagName));
    return extra ? null : c[0];
  };
  window.__motion = {
    async seek(t) { await seek(t); return JSON.stringify(errors.slice(0, 5)); },
    async frame(t) {
      const a = realNow(); await seek(t); const b = realNow(); const c = solo();
      const d = c ? c.toDataURL('image/jpeg', 0.97).slice(23) : null;
      return JSON.stringify({ e: errors.slice(0, 5), d, draw: b - a, grab: realNow() - b });
    },
    async bench(n) {
      await seek(0);
      const c = document.querySelector('canvas');
      if (!c) return JSON.stringify({ error: 'Kode tidak memakai canvas' });
      let t = realNow();
      for (let i = 0; i < n; i++) { await seek(i / 30); c.toDataURL('image/jpeg', 0.97); }
      const jpegMs = (realNow() - t) / n;
      const out = { frames: n, width: c.width, height: c.height, jpegMs, webcodecsMs: 0, codec: '' };
      if (!window.VideoEncoder) return JSON.stringify(out);
      for (const codec of ['avc1.640034', 'vp09.00.51.08', 'vp8']) {
        try {
          const cfg = { codec, width: c.width, height: c.height, bitrate: 20e6, framerate: 30 };
          if (!(await VideoEncoder.isConfigSupported(cfg)).supported) continue;
          let failed = '';
          const enc = new VideoEncoder({ output() {}, error: (e) => { failed = String(e); } });
          enc.configure(cfg);
          t = realNow();
          for (let i = 0; i < n; i++) { await seek(i / 30); const f = new VideoFrame(c, { timestamp: i * 33333 }); enc.encode(f); f.close(); }
          await enc.flush(); enc.close();
          if (failed) continue;
          out.webcodecsMs = (realNow() - t) / n; out.codec = codec;
          break;
        } catch (e) { /* coba codec berikutnya */ }
      }
      return JSON.stringify(out);
    },
    gpu() {
      const g = document.createElement('canvas').getContext('webgl');
      if (!g) return 'tidak ada';
      const x = g.getExtension('WEBGL_debug_renderer_info');
      return String(g.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : g.RENDERER));
    },
    async info() { await init(); const media = !!document.querySelector('video,audio'); if (media) warn('Elemen video/audio terdeteksi; waktu pemutarannya tidak dikendalikan oleh jam virtual.'); return JSON.stringify({ duration: Number(window.motion && window.motion.duration) || 0, scripted, contract: !!(window.motion && window.motion.renderFrame), media, worker: workerUsed, errors: errors.slice(0, 5) }); },
  };
  let chain = Promise.resolve(), shown = 0;
  /* Kode tanpa renderFrame (atau yang menyimpan keadaan) dilangkahi frame demi frame, sama seperti saat render. */
  async function preview({ seek: t, fps, step }) {
    if (fps > 0 && (step || !(window.motion && window.motion.renderFrame))) for (let f = Math.round(shown * fps) + 1; f < Math.round(t * fps); f++) await seek(f / fps);
    shown = t;
    await seek(t);
  }
  window.addEventListener('message', (e) => { if (e.source === parent && e.data && typeof e.data.seek === 'number') { const from = realNow(); chain = chain.then(() => preview(e.data)).then(() => new Promise((r) => realTimeout(r, 0))).then(() => parent.postMessage({ done: realNow() - from }, '*')); } });
  if (parent !== window) init().then(() => { const d = Number(window.motion && window.motion.duration); if (d > 0) parent.postMessage({ duration: d }, '*'); return seek(0); });
})();
