/* Panel parameter (E-01): cari warna dan teks di dalam kode, lalu ganti tanpa membuka editor. */
(function (root) {
  const COLOR = /(?<=["'`:(,\s=])#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{3})(?![0-9a-zA-Z_-])(?!\s*\{)/g;
  const TEXTS = [
    { re: /\b(?:fill|stroke)Text\(\s*(["'`])((?:\\.|(?!\1)[^\\\n])*)\1/g, quote: 1, value: 2 },
    { re: /\b(?:const|let|var)\s+\w*(?:text|title|judul|teks|label|message|greeting|year)\w*\s*=\s*(["'`])((?:\\.|(?!\1)[^\\\n])*)\1/gi, quote: 1, value: 2 },
    { re: /<(h[1-6]|p|span|div|text)\b[^<>]*>([^<>{}\n]*[^<>{}\s][^<>{}\n]*)<\/\1>/gi, quote: null, value: 2 },
  ];
  const full = (c) => (c.length === 4 ? '#' + [...c.slice(1)].map((x) => x + x).join('') : c).toLowerCase();
  function find(code) {
    const colors = [...new Set((code.match(COLOR) || []).map((c) => c.toLowerCase()))].slice(0, 12).map((raw) => ({ raw, value: full(raw) }));
    const texts = [];
    for (const { re, quote, value } of TEXTS) {
      for (const m of code.matchAll(re)) {
        const v = m[value], q = quote === null ? null : m[quote];
        if (!v.trim() || (q === '`' && v.includes('${'))) continue;
        const start = m.index + (q === null ? m[0].indexOf('>') + 1 : m[0].lastIndexOf(q + v + q) + 1);
        if (!texts.some((t) => t.start === start)) texts.push({ start, end: start + v.length, quote: q, value: q === null ? v : v.replace(/\\(.)/g, '$1') });
      }
    }
    return { colors, texts: texts.sort((a, b) => a.start - b.start).slice(0, 12) };
  }
  function setColor(code, raw, value) { return code.replace(COLOR, (m) => (m.toLowerCase() === raw ? value : m)); }
  function setText(code, t, value) {
    const safe = t.quote === null ? value.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/\n/g, ' ')
      : value.replace(/\\/g, '\\\\').split(t.quote).join('\\' + t.quote).replace(/\n/g, '\\n').replace(/<\/script/gi, '<\\/script').replace(/\$\{/g, t.quote === '`' ? '\\${' : '${');
    return code.slice(0, t.start) + safe + code.slice(t.end);
  }
  /* N-03: varian mengubah komposisi atau irama, bukan sekadar warna. Hanya untuk canvas 2D. */
  const KINDS = [
    ['Cermin empat sisi', `draw(t); grab();
      for (const [sx, sy] of [[1, 1], [-1, 1], [1, -1], [-1, -1]]) { x.setTransform(sx, 0, 0, sy, sx < 0 ? W : 0, sy < 0 ? H : 0); x.drawImage(copy, 0, 0, W / 2, H / 2); }`],
    ['Kaleidoskop', `draw(t); grab(); const R = Math.hypot(W, H) / 2;
      for (let k = 0; k < 8; k++) { x.save(); x.translate(W / 2, H / 2); x.rotate(k * Math.PI / 4); if (k % 2) x.scale(1, -1);
        x.beginPath(); x.moveTo(0, 0); x.lineTo(R, -1); x.lineTo(R * Math.cos(Math.PI / 8) * 1.1, R * Math.sin(Math.PI / 8) * 1.1); x.closePath(); x.clip(); x.drawImage(copy, -W / 2, -H / 2); x.restore(); }`],
    ['Kamera dekat berkeliling', `draw(t); grab(); const a = t / d * Math.PI * 2, z = 1.8;
      x.drawImage(copy, (W - W / z) * (0.5 + 0.5 * Math.cos(a)), (H - H / z) * (0.5 + 0.5 * Math.sin(a)), W / z, H / z, 0, 0, W, H);`],
    ['Ubin beda waktu', `const tiles = [];
      for (let i = 0; i < 4; i++) { draw((t + i * d / 4) % d); grab(); const keep = document.createElement('canvas'); keep.width = W; keep.height = H; keep.getContext('2d').drawImage(copy, 0, 0); tiles.push(keep); }
      tiles.forEach((tile, i) => x.drawImage(tile, (i % 2) * W / 2, Math.floor(i / 2) * H / 2, W / 2, H / 2));`],
    ['Arah dan irama terbalik', `const u = d - t + Math.sin(t / d * Math.PI * 4) * d / (8 * Math.PI); draw(((u % d) + d) % d);`],
  ];
  function variants(code) {
    if (!/renderFrame/.test(code) || !/<canvas|getElementById|createElement\(['"]canvas/.test(code) || /getContext\(\s*['"]webgl/.test(code) || code.includes('/* varian */')) return [];
    const html = code.trimStart().startsWith('<');
    return KINDS.map(([name, body]) => {
      const js = `/* varian */
(() => {
  const m = window.motion, original = m.renderFrame.bind(m), copy = document.createElement('canvas');
  m.renderFrame = (t) => {
    const c = document.querySelector('canvas'), x = c.getContext('2d'), W = c.width, H = c.height, d = m.duration;
    const draw = original;
    const grab = () => { copy.width = W; copy.height = H; copy.getContext('2d').drawImage(c, 0, 0); x.setTransform(1, 0, 0, 1, 0, 0); x.globalAlpha = 1; x.globalCompositeOperation = 'source-over'; x.filter = 'none'; x.shadowBlur = 0; };
    x.save();
    try {
      ${body}
    } finally { x.restore(); }
  };
})();`;
      return { name, code: html ? `${code}\n<script>\n${js}\n</script>` : `${code}\n${js}` };
    });
  }
  const api = { find, setColor, setText, variants };
  if (typeof module !== 'undefined') module.exports = api; else root.Params = api;
})(this);
