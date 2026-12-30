/* Template bawaan tambahan (kontrak window.motion, loop mulus). */
const canvasTemplate = (title, duration, draw) => `<title>${title}</title>
<canvas id="c"></canvas>
<script>
const c = document.getElementById('c'), x = c.getContext('2d');
let W, H, items = [];
window.motion = {
  duration: ${duration},
  setup(w, h) { W = c.width = w; H = c.height = h; items = Array.from({ length: 140 }, () => [Math.random(), Math.random(), Math.random()]); },
  renderFrame(t) {
    const f = t / this.duration, TAU = Math.PI * 2;
${draw}
  }
};
</script>`;
const EXTRA_TEMPLATES = {
  'Bokeh hangat (loop)': canvasTemplate('Warm bokeh', 10, `    x.fillStyle = '#140b1c'; x.fillRect(0, 0, W, H);
    x.globalCompositeOperation = 'lighter';
    for (const [a, b, s] of items.slice(0, 60)) {
      const px = a * W + Math.cos(f * TAU + b * TAU) * W * 0.03, py = b * H + Math.sin(f * TAU + a * TAU) * H * 0.05, r = H * (0.02 + s * 0.08);
      const g = x.createRadialGradient(px, py, 0, px, py, r);
      g.addColorStop(0, 'hsla(' + (20 + s * 40) + ',90%,60%,.45)'); g.addColorStop(1, 'transparent');
      x.fillStyle = g; x.beginPath(); x.arc(px, py, r, 0, TAU); x.fill();
    }
    x.globalCompositeOperation = 'source-over';`),
  'Grid neon (loop)': canvasTemplate('Neon grid horizon', 8, `    x.fillStyle = '#07061a'; x.fillRect(0, 0, W, H);
    const top = H * 0.45;
    x.strokeStyle = '#ff3ea5'; x.lineWidth = H * 0.003;
    for (let i = -14; i <= 14; i++) { x.beginPath(); x.moveTo(W / 2 + i * W * 0.03, top); x.lineTo(W / 2 + i * W * 0.22, H); x.stroke(); }
    for (let i = 0; i < 12; i++) { const d = ((i + f * 4) % 12) / 12, y = top + d * d * (H - top); x.beginPath(); x.moveTo(0, y); x.lineTo(W, y); x.stroke(); }
    const sun = x.createLinearGradient(0, H * 0.12, 0, top); sun.addColorStop(0, '#ffd166'); sun.addColorStop(1, '#ff3ea5');
    x.fillStyle = sun; x.beginPath(); x.arc(W / 2, top, H * (0.24 + 0.01 * Math.sin(f * TAU)), Math.PI, TAU); x.fill();`),
  'Konfeti (loop)': canvasTemplate('Confetti celebration', 6, `    x.fillStyle = '#101a33'; x.fillRect(0, 0, W, H);
    items.forEach(([a, b, s], i) => {
      const y = ((b + f * (1 + (i % 3))) % 1) * H * 1.1 - H * 0.05, px = a * W + Math.sin(f * TAU * 2 + s * TAU) * W * 0.02;
      x.save(); x.translate(px, y); x.rotate(f * TAU * (1 + (i % 4)) + s * TAU);
      x.fillStyle = 'hsl(' + Math.round(s * 360) + ',85%,62%)'; x.fillRect(-H * 0.008, -H * 0.004, H * 0.016, H * 0.008); x.restore();
    });`),
  'Hitung mundur (10 dtk)': canvasTemplate('New Year countdown', 10, `    x.fillStyle = '#080812'; x.fillRect(0, 0, W, H);
    const n = 10 - Math.floor(t % 10), p = t % 1;
    x.strokeStyle = '#ffd166'; x.lineWidth = H * 0.02; x.beginPath(); x.arc(W / 2, H / 2, H * 0.3, -TAU / 4, -TAU / 4 + TAU * p); x.stroke();
    x.fillStyle = '#ffffff'; x.textAlign = 'center'; x.textBaseline = 'middle'; x.font = 'bold ' + H * (0.3 - 0.04 * p) + 'px system-ui';
    x.fillText(n, W / 2, H / 2);`),
};
