// Headless check of the generic sim player: stub DOM + canvas, drive rAF by hand.
// usage: node harness.js page.html [file.qusim]
const fs = require('fs');
const html = fs.readFileSync(process.argv[2], 'utf8');
const js = html.split('<script>')[1].split('</script>')[0];
function noop() {}
const calls = {};
const ctx = new Proxy({}, { get: (t, k) => (k === 'measureText' ? () => ({ width: 40 }) : (...a) => { calls[k] = (calls[k] || 0) + 1; }), set: () => true });
const els = {};
function mk(id) {
  return { id, textContent: '', value: '0', style: {}, listeners: {}, children: [], hidden: false, checked: false,
    addEventListener(n, f) { this.listeners[n] = f; }, setAttribute: noop, appendChild(c) { this.children.push(c); return c; },
    dispatchEvent(e) { const f = this.listeners[e.type]; if (f) f(e); },
    getContext: () => ctx, getBoundingClientRect: () => ({ width: 900, height: 600 }), parentElement: {}, click() { this.listeners.click && this.listeners.click(); } };
}
function el(id) { return els[id] || (els[id] = mk(id)); }
let now = 0, rafCb = null, timers = [];
global.window = { matchMedia: (q) => ({ matches: false, addEventListener: noop }), devicePixelRatio: 1, innerHeight: 800, addEventListener: noop };
global.Event = function (type) { this.type = type; };
global.document = { getElementById: el, createElement: (t) => mk(t), createTextNode: (t) => ({ t }), addEventListener: (n, f) => { global.__key = f; }, documentElement: {} };
global.getComputedStyle = () => ({ getPropertyValue: (k) => (k === '--ghost' ? '0.2' : '#888') });
global.requestAnimationFrame = (f) => { rafCb = f; return 1; };
global.setTimeout = (f, ms) => { timers.push([ms, f]); return 1; };
global.performance = { now: () => now };
global.ResizeObserver = undefined;
new Function(js)();
function step(ms) { now += ms; const f = rafCb; rafCb = null; if (f) f(now); }
const out = {};
const Sx = window.__quSim;
out.title = Sx.D.title; out.panels = Sx.D.panels.length; out.shapes = Sx.D.scene.shapes.length; out.controls = Sx.D.controls.map(c => c.kind + ':' + c.name);
out.runs = Sx.runs.map(r => r.name + ' n=' + r.n);
if (timers.length) timers[0][1]();
for (let i = 0; i < 6; i++) step(1000 / 60);
out.clockAfter6Frames = els.clock.textContent;
for (let i = 0; i < 120; i++) step(1000 / 60);
out.clockAfter2s = els.clock.textContent;
out.drawCallsSoFar = Object.assign({}, calls);
els.play.click(); for (let i = 0; i < 60; i++) step(1000 / 60);
const paused = els.clock.textContent; for (let i = 0; i < 60; i++) step(1000 / 60);
out.clockStaysWhenPaused = paused === els.clock.textContent;
els.scrub.value = '500'; els.scrub.listeners.input(); step(16);
out.clockAfterScrubTo50pct = els.clock.textContent;
if (els.runsel.children.length > 1) { els.runsel.value = '1'; els.runsel.listeners.change(); step(16); out.afterRunSwitch = els.clock.textContent; }
// live button built for every control kind
out.liveBarChildren = els.livebar.children.length;
// decode fidelity against the saved file
if (process.argv[3]) {
  const F = JSON.parse(fs.readFileSync(process.argv[3], 'utf8')).sim;
  let worst = 0, chans = 0;
  F.runs.forEach((fr, ri) => {
    const R = Sx.runs[ri];
    const chk = (arrF, arrP) => {
      const lo = Math.min(...arrF.map(Number)), hi = Math.max(...arrF.map(Number)), rng = Math.max(hi - lo, 1e-300), big = Math.max(Math.abs(lo), Math.abs(hi));
      let m = 0; for (let i = 0; i < arrF.length; i++) m = Math.max(m, Math.abs(arrF[i] - arrP[i]));
      if (big > 0) worst = Math.max(worst, m / big); else if (m > 0) worst = Infinity; chans++;
    };
    fr.signals.forEach((a, k) => chk(a, R.S[k]));
    fr.coords.forEach((a, k) => chk(a, R.C[k]));
  });
  out.decode = { channels: chans, worstErrorRelativeToChannelMax: worst };
}
// Rod-length check (pendulum page only, `node page_check.js page.html file.qusim rods`): the page interpolates
// scene COORDINATES (Catmull-Rom), not angles. Measure how much a rod's length changes between samples because of that.
const chain = Sx.D.scene.shapes.findIndex(s => s.k === 'chain');
if (process.argv[4] === 'rods' && chain >= 0) {
  let off = 0; for (let i = 0; i < chain; i++) off += Sx.D.scene.shapes[i].n;
  const R = Sx.runs[0], n = R.n; let worst = 0;
  const cr = (a, f) => { const i0 = Math.max(0, Math.min(n - 2, Math.floor(f))), u = f - i0, p0 = a[Math.max(0, i0 - 1)], p1 = a[i0], p2 = a[i0 + 1], p3 = a[Math.min(n - 1, i0 + 2)]; return 0.5 * (2 * p1 + (p2 - p0) * u + (2 * p0 - 5 * p1 + 4 * p2 - p3) * u * u + (3 * p1 - p0 - 3 * p2 + p3) * u * u * u); };
  const lens = (f) => { const p = []; for (let k = 0; k < Sx.D.scene.shapes[chain].n; k += 2) p.push([cr(R.C[off + k], f), cr(R.C[off + k + 1], f)]); const L = []; for (let k = 0; k < p.length - 1; k++) L.push(Math.hypot(p[k + 1][0] - p[k][0], p[k + 1][1] - p[k][1])); return L; };
  const nominal = lens(0);
  for (let f = 0; f <= n - 1.01; f += 0.5) lens(f).forEach((l, k) => { worst = Math.max(worst, Math.abs(l - nominal[k]) / nominal[k]); });
  out.rodLengthDeviation = { nominal, worstRelative: worst };
}
console.log(JSON.stringify(out, null, 1));
