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
  const realFetch = window.fetch.bind(window);
  window.requestAnimationFrame = (f) => { scripted = true; rafs.push([ids, f]); return ids++; };
  window.cancelAnimationFrame = (id) => { rafs = rafs.filter((r) => r[0] !== id); };
  const add = (f, ms, rep, args) => { scripted = true; const d = Math.max(rep ? 1 : 0, Number(ms) || 0); timers.push({ id: ids, at: now + d, f, rep: rep ? d : 0, args }); return ids++; };
  window.setTimeout = (f, ms, ...x) => add(f, ms, false, x);
  window.setInterval = (f, ms, ...x) => add(f, ms, true, x);
  window.clearTimeout = window.clearInterval = (id) => { timers = timers.filter((t) => t.id !== id); };
  const errors = [];
  const report = (m) => { errors.push(m); if (parent !== window) parent.postMessage({ error: m }, '*'); };
  window.addEventListener('error', (e) => report((e.message || 'Gagal memuat') + (e.lineno ? ' (baris ' + e.lineno + ')' : '')));
  /* W-03: kebijakan halaman memblokir semua alamat luar. Laporkan dan hentikan render, jangan diam. */
  document.addEventListener('securitypolicyviolation', (e) => {
    const u = e.blockedURI;
    if (!/^(https?|wss?):/i.test(u) || u.startsWith(location.origin + '/')) return;
    const m = 'Kode memuat berkas dari internet: ' + u;
    if (errors.includes(m)) return;
    errors.unshift(m); // sebab paling awal, di atas error turunan seperti "THREE is not defined"
    if (parent !== window) parent.postMessage({ error: m }, '*');
  });
  /* W-05: yang waktunya tidak bisa dikendalikan jam virtual diperingatkan, tidak didiamkan. */
  const risks = new Set();
  const risk = (m) => { if (risks.has(m)) return; risks.add(m); if (parent !== window) parent.postMessage({ risk: m }, '*'); };
  const WORKER = 'Kode memakai Web Worker: waktunya tidak bisa dikendalikan, hasilnya bisa salah atau tidak bergerak.';
  const MEDIA = 'Kode memakai video atau audio: waktunya tidak bisa dikendalikan, hasilnya bisa salah.';
  const watch = (name, m) => { const Real = window[name]; if (Real) window[name] = class extends Real { constructor(...x) { risk(m); super(...x); } }; };
  watch('Worker', WORKER); watch('SharedWorker', WORKER); watch('Audio', MEDIA); watch('AudioContext', MEDIA); watch('webkitAudioContext', MEDIA);
  const realPlay = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function (...x) { risk(MEDIA); return realPlay.apply(this, x); };
  const mediaInPage = () => { if (document.querySelector('video,audio')) risk(MEDIA); };
  const line = (e) => { const l = /:(\d+):\d+\)?$/m.exec(e.stack || ''); return l ? ' (baris ' + l[1] + ')' : ''; };
  const guard = (fn) => { try { fn(); } catch (e) { report(String(e.message || e) + line(e)); } };
  const born = new WeakMap(), known = new Set();
  /* Animasi yang ada sejak dimuat dipatok mulai di 0, di worker mana pun. */
  const adopt = (at) => { for (const an of document.getAnimations()) if (!born.has(an)) { born.set(an, at); known.add(an); an.pause(); } };
  let ready = null;
  const init = () => ready || (ready = (async () => {
    if (document.readyState !== 'complete') await new Promise((r) => window.addEventListener('load', r, { once: true }));
    await document.fonts.ready;
    mediaInPage();
    if (window.motion && window.motion.setup) { try { await window.motion.setup(W, H, seed); } catch (e) { report('setup: ' + e.message + line(e)); } }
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
  /* K-02 (mesin Linux): canvas diubah ke NV12 BT.709 rentang TV di GPU, lalu dikirim biner ke mesin.
     Satu texel keluaran memuat 4 byte: lebar w/4, tinggi h*3/2. Baris baca pertama = baris atas gambar. */
  const FS = `#version 300 es
  precision highp float; precision highp int;
  uniform sampler2D s; uniform int tinggi; out vec4 o;
  vec3 px(int x, int y) { return texelFetch(s, ivec2(x, y), 0).rgb; }
  float l(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }
  vec2 uv(int x, int y) { vec3 a = (px(x, y) + px(x + 1, y) + px(x, y + 1) + px(x + 1, y + 1)) * 0.25; return vec2((a.b - l(a)) / 1.8556, (a.r - l(a)) / 1.5748); }
  void main() {
    ivec2 p = ivec2(gl_FragCoord.xy); int x = p.x * 4;
    if (p.y < tinggi) o = (16.0 + 219.0 * vec4(l(px(x, p.y)), l(px(x + 1, p.y)), l(px(x + 2, p.y)), l(px(x + 3, p.y)))) / 255.0;
    else { int y = (p.y - tinggi) * 2; o = (128.0 + 224.0 * vec4(uv(x, y), uv(x + 2, y))) / 255.0; }
  }`;
  let nv = null, terkirim = Promise.resolve(null);
  function pengubah(w, h) {
    const gl = document.createElement('canvas').getContext('webgl2', { antialias: false });
    if (!gl) throw new Error('WebGL2 tidak ada');
    const pr = gl.createProgram();
    for (const [jenis, isi] of [[gl.VERTEX_SHADER, '#version 300 es\nvoid main() { gl_Position = vec4(vec2((gl_VertexID << 1) & 2, gl_VertexID & 2) * 2.0 - 1.0, 0.0, 1.0); }'], [gl.FRAGMENT_SHADER, FS]]) {
      const sh = gl.createShader(jenis); gl.shaderSource(sh, isi); gl.compileShader(sh);
      if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(sh));
      gl.attachShader(pr, sh);
    }
    gl.linkProgram(pr); gl.useProgram(pr);
    gl.uniform1i(gl.getUniformLocation(pr, 'tinggi'), h);
    const rb = gl.createRenderbuffer(); gl.bindRenderbuffer(gl.RENDERBUFFER, rb); gl.renderbufferStorage(gl.RENDERBUFFER, gl.RGBA8, w / 4, h * 3 / 2);
    gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer()); gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, rb);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    /* Premultiply = ditumpuk di atas hitam, sama dengan keluaran JPEG. */
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true); gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
    gl.disable(gl.DITHER); gl.viewport(0, 0, w / 4, h * 3 / 2);
    const buf = new Uint8Array(w * h * 3 / 2);
    return (sumber) => {
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, sumber);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.readPixels(0, 0, w / 4, h * 3 / 2, gl.RGBA, gl.UNSIGNED_BYTE, buf);
      if (gl.isContextLost() || gl.getError()) throw new Error('WebGL gagal');
      return buf;
    };
  }
  window.__motion = {
    async nv12Siap() {
      await init();
      try { if (!solo() || W % 4 || H % 2) return ''; nv = nv || pengubah(W, H); return '1'; } catch (e) { return ''; }
    },
    /* Gambar frame t dan mulai mengirimnya; frame berikutnya digambar sambil yang ini terkirim. */
    async nv12(t, alamat) {
      const a = realNow(); await seek(t); const b = realNow();
      let k = null;
      try {
        const c = solo();
        if (!c) throw new Error('canvas tidak lagi satu layar penuh');
        nv = nv || pengubah(W, H);
        const isi = nv(c);
        k = await terkirim; /* urutan frame tetap: paling banyak satu kiriman berjalan */
        if (!k) terkirim = realFetch(alamat, { method: 'POST', body: isi }).then((r) => (r.ok ? null : 'kirim ditolak ' + r.status), (e) => String(e));
      } catch (e) { k = String(e.message || e); }
      return JSON.stringify({ e: errors.slice(0, 5), k, draw: b - a, grab: realNow() - b });
    },
    async nv12Selesai() { const k = await terkirim; terkirim = Promise.resolve(null); return JSON.stringify({ e: errors.slice(0, 5), k }); },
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
    async info() {
      await init();
      await new Promise((r) => realTimeout(r, 0)); // beri kesempatan laporan blokir yang masih antre
      mediaInPage();
      return JSON.stringify({ duration: Number(window.motion && window.motion.duration) || 0, scripted, contract: !!(window.motion && window.motion.renderFrame), risks: [...risks], errors: errors.slice(0, 5) });
    },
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
