// Jalankan: node tes/kontras.test.js  (WCAG AA: teks biasa minimal 4,5 : 1)
const assert = require('assert'), css = require('fs').readFileSync(__dirname + '/../ui/style.css', 'utf8');
const vars = (sel) => Object.fromEntries([...css.slice(css.indexOf(sel)).split('}')[0].matchAll(/--([\w-]+):\s*(#[0-9a-f]{6})/g)].map((m) => [m[1], m[2]]));
const lum = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)).reduce((a, c, i) => a + c * [0.2126, 0.7152, 0.0722][i], 0);
const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
for (const [name, sel] of [['gelap', ':root {'], ['terang', ':root[data-theme="light"]']]) {
  const v = vars(sel);
  for (const fg of ['text', 'muted', 'ok', 'warn', 'bad']) for (const bg of ['bg', 'panel', 'field']) assert(ratio(v[fg], v[bg]) >= 4.5, `${name}: ${fg} di ${bg} = ${ratio(v[fg], v[bg]).toFixed(2)}`);
  assert(ratio(v['on-accent'], v.accent) >= 4.5, `${name}: tombol utama ${ratio(v['on-accent'], v.accent).toFixed(2)}`);
}
console.log('kontras: lulus');
