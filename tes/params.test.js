// Jalankan: node tes/params.test.js
const assert = require('assert'), P = require('../ui/params.js');
let code = `<style>body{background:#000}</style><h1>Happy Year</h1><script>const TITLE = "Hi"; x.fillStyle = '#ff0000'; x.fillText('It\\'s 2027', 1, 2); #add {}</script>`;
let p = P.find(code);
assert.deepStrictEqual(p.colors.map((c) => c.value), ['#000000', '#ff0000']);
assert.deepStrictEqual(p.texts.map((t) => t.value), ['Happy Year', 'Hi', "It's 2027"]);
code = P.setColor(code, '#ff0000', '#00ff00'); assert(code.includes("'#00ff00'"));
code = P.setText(code, P.find(code).texts[1], 'a "b" </script>');
assert(code.includes('const TITLE = "a \\"b\\" <\\/script>";'), code);
assert.strictEqual(P.find(code).texts.length, 3);
console.log('params: lulus');
// Varian konsep: hanya canvas 2D berkontrak, dan hasilnya tetap JavaScript sah.
const base = `<canvas id="c"></canvas>\n<script>window.motion={duration:5,renderFrame(t){}}</script>`;
const list = P.variants(base);
assert.strictEqual(list.length, 5);
for (const v of list) new Function(v.code.slice(v.code.indexOf('/* varian */'), v.code.lastIndexOf('</script>')));
assert.strictEqual(P.variants(list[0].code).length, 0);
assert.strictEqual(P.variants('<div>css</div>').length, 0);
console.log('varian: lulus');
