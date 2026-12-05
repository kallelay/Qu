// Synthetic-event test of the page's input-binding layer. NO real keyboard, touch or gamepad hardware is involved:
// events and gamepad snapshots are constructed here and fed to the page's own listeners.
// usage: node input_test.js page.html
const fs = require('fs');
let html = fs.readFileSync(process.argv[2], 'utf8').replace('"server":false', '"server":true');
const js = html.split('<script>')[1].split('</script>')[0];
function noop() {}
const ctx = new Proxy({}, { get: (t, k) => (k === 'measureText' ? () => ({ width: 40 }) : noop), set: () => true });
const els = {};
function mk(id) {
  return { id, textContent: '', value: '0', style: {}, listeners: {}, children: [], hidden: false, checked: false, tagName: 'DIV',
    addEventListener(n, f) { this.listeners[n] = f; }, setAttribute: noop, appendChild(c) { this.children.push(c); return c; },
    dispatchEvent(e) { const f = this.listeners[e.type]; if (f) f(e); },
    getContext: () => ctx, getBoundingClientRect: () => ({ left: 100, top: 50, width: 800, height: 400 }), parentElement: {}, click() { this.listeners.click && this.listeners.click(); } };
}
function el(id) { return els[id] || (els[id] = mk(id)); }
let now = 0, rafCb = null, timers = [];
const docL = {}, winL = {};
let pads = [];
global.window = { matchMedia: () => ({ matches: false, addEventListener: noop }), devicePixelRatio: 1, innerHeight: 800, addEventListener: (n, f) => { winL[n] = f; } };
Object.defineProperty(global, 'navigator', { value: { getGamepads: () => pads }, configurable: true, writable: true });
global.Event = function (type) { this.type = type; };
global.document = { hidden: false, getElementById: el, createElement: (t) => mk(t), createTextNode: (t) => ({ t }), addEventListener: (n, f) => { (docL[n] = docL[n] || []).push(f); }, documentElement: {} };
global.getComputedStyle = () => ({ getPropertyValue: (k) => (k === '--ghost' ? '0.2' : '#888') });
global.requestAnimationFrame = (f) => { rafCb = f; return 1; };
global.setTimeout = (f, ms) => { timers.push([ms, f]); return 1; };
const urls = [];
global.performance = { now: () => now };
global.fetch = (u) => { urls.push(u); const n = parseInt((u.match(/n=(\d+)/) || [0, 1])[1], 10); const D = window.__quSim.D; const w = D.signals.length + D.scene.shapes.reduce((a, s) => a + s.n, 0); const row = new Array(w).fill(0); return Promise.resolve({ json: () => Promise.resolve({ s: new Array(n).fill(row) }) }); };
global.ResizeObserver = undefined;
new Function(js)();
(async () => {
const I = window.__quInput, D = window.__quSim.D;
const out = { page: D.title, bindings: I.bindings.length, checks: [] };
function check(name, ok, detail) { out.checks.push({ name, ok: !!ok, detail }); }
const idx = (n) => D.controls.findIndex(c => c.name === n);
const val = (n) => I.values[idx(n)];
const key = (type, k, extra) => { const e = Object.assign({ type, key: k, target: { tagName: 'BODY' }, repeat: false, preventDefault: noop }, extra || {}); (docL[type] || []).forEach(f => f(e)); return e; };
const ptr = (type, id, x, y) => els.c.listeners['pointer' + type]({ pointerId: id, clientX: x, clientY: y });
async function FR(n) { for (let i = 0; i < n; i++) { now += 1000 / 60; const f = rafCb; rafCb = null; if (f) f(now); for (let k = 0; k < 4; k++) await Promise.resolve(); } }
if (timers.length) timers[0][1]();
els.modeLive.click();   // enter Live: from here the frame loop calls the input layer
await FR(60);
out.liveEntered = urls.length > 0;
const name = D.title;
if (idx('steer') >= 0) {   // bicycle: spring sliders on keys, pointer, gamepad
  const s0 = val('steer');
  key('keydown', 'ArrowLeft'); I.tick(0.5); const held = val('steer');
  check('key held ramps the slider at half its range per second', Math.abs(held - (s0 + 0.25)) < 1e-9, held);
  key('keyup', 'ArrowLeft'); I.tick(0.5); I.tick(0.5);
  check('spring: released key returns the slider to its default', Math.abs(val('steer')) < 1e-9, val('steer'));
  key('keydown', 'ArrowRight'); I.tick(0.4); const afterR = val('steer'); window.__quInput.release ? null : 0;
  winL.blur(); I.tick(1.0);
  check('focus loss releases all keys (spring returns to 0 and does not keep ramping)', Math.abs(val('steer')) < 1e-9 && afterR < 0, [afterR, val('steer')]);
  key('keydown', 'ArrowUp', { target: { tagName: 'INPUT' } });
  I.tick(0.5);
  check('a key typed into a form field is ignored', val('throttle') === 0, val('throttle'));
  // gamepad
  pads = [{ connected: true, id: 'synthetic pad', axes: [0.5, 0, 0, 0.0], buttons: [] }];
  I.tick(0.016);
  const inv = -1, a = (0.5 - 0.15) / 0.85, want = -0.5 + (a * inv + 1) / 2 * 1.0;
  check('gamepad axis0: deadzone-rescaled, inverted, mapped to the slider range', Math.abs(val('steer') - want) < 1e-9, [val('steer'), want]);
  pads[0].axes[0] = 0.1; I.tick(0.016);   // inside the deadzone: once more, then centre
  check('gamepad axis inside the deadzone maps to the middle of the range', Math.abs(val('steer') - 0) < 1e-9, val('steer'));
  pads = [null]; I.tick(0.016);
  check('gamepad disconnect does not throw and leaves the value', true);
  pads = [];
  // pointer: two touches claim two different drag bindings
  ptr('down', 1, 100 + 800 * 0.75, 50 + 400 * 0.5);
  const steerDrag = val('steer');
  ptr('down', 2, 100 + 800 * 0.1, 50 + 400 * 0.25);
  const thr = val('throttle');
  check('pointer 1 drags drag-x (inverted): x at 75% of the canvas', Math.abs(steerDrag - (-0.5 + 0.25 * 1.0)) < 1e-9, steerDrag);
  check('pointer 2 claims the next free binding, drag-y: y at 25% from the top = 75% up', Math.abs(thr - (-1 + 0.75 * 2)) < 1e-9, thr);
  ptr('up', 1, 0, 0); ptr('up', 2, 0, 0);
  check('pointer release with :spring returns both sliders to their defaults', val('steer') === 0 && val('throttle') === 0, [val('steer'), val('throttle')]);
  ptr('down', 3, 500, 100); ptr('cancel', 3, 0, 0);
  check('pointercancel releases like pointerup', val('steer') === 0);
}
if (idx('push') >= 0) {   // pendulum: toggle + impulse
  const ctl0 = val('ctl');
  key('keydown', 'c'); check('key toggles a toggle', val('ctl') === 1 - ctl0, val('ctl'));
  key('keydown', 'c', { repeat: true }); check('auto-repeat does not toggle again', val('ctl') === 1 - ctl0);
  key('keyup', 'c');
  urls.length = 0; key('keydown', 'a'); await FR(4);
  check('key a pushes left: the next request carries imp=<index>:-<size>', urls.some(u => u.includes('imp=' + idx('push') + ':-15')), urls.slice(0, 2));
  urls.length = 0; ptr('down', 5, 100 + 800 * 0.9, 100); ptr('up', 5, 100 + 800 * 0.9, 100); await FR(4);
  check('a quick tap on the right half pushes right', urls.some(u => u.includes('imp=' + idx('push') + ':15')), urls.slice(0, 2));
  urls.length = 0; ptr('down', 6, 300, 100); now += 600; ptr('up', 6, 300, 100); await FR(4);
  check('a long press is not a tap', !urls.some(u => u.includes('imp=')), urls.slice(0, 2));
  pads = [{ connected: true, id: 'p', axes: [0, 0], buttons: Array.from({ length: 16 }, () => ({ pressed: false, value: 0 })) }];
  const beforePress = val('ctl');
  pads[0].buttons[0].pressed = true; I.tick(0.016); const afterPress = val('ctl'); I.tick(0.016);
  check('gamepad button: toggles on the rising edge only, not while held', afterPress !== beforePress && val('ctl') === afterPress, [beforePress, afterPress, val('ctl')]);
  pads[0].buttons[0].pressed = false; I.tick(0.016); pads[0].buttons[0].pressed = true; I.tick(0.016);
  check('gamepad button: pressing again toggles again', val('ctl') !== afterPress, [afterPress, val('ctl')]);
  urls.length = 0; pads[0].buttons[15].pressed = true; I.tick(0.016); await FR(4);
  check('gamepad d-pad right pushes right', urls.some(u => u.includes('imp=' + idx('push') + ':15')), urls.slice(0, 2));
}
if (idx('speed') >= 0) {   // quarter car: wheel on a slider
  const v0 = val('speed');
  els.c.listeners.wheel({ deltaY: -100, deltaMode: 0, preventDefault: noop });
  check('wheel (touchpad two-finger scroll arrives like this) moves the slider by dy * range / 800', Math.abs(val('speed') - (v0 + 100 * 22 / 800)) < 1e-9, val('speed'));
  els.c.listeners.wheel({ deltaY: 1e6, deltaMode: 0, preventDefault: noop });
  check('the slider is clamped at its bounds', val('speed') === 3, val('speed'));
}
if (idx('sw') >= 0) {   // rlc
  const s0 = val('sw'); key('keydown', 's'); check('key s flips the switch', val('sw') === 1 - s0);
}
// the requests carry the values the input layer set
urls.length = 0; await FR(6);
const last = urls[urls.length - 1] || '';
out.lastRequest = last;
check('the page asks the engine with c=<all control values>', /c=[-0-9.,e]+/.test(last), last);
out.failed = out.checks.filter(c => !c.ok).map(c => c.name);
out.passed = out.checks.filter(c => c.ok).length;
console.log(JSON.stringify(out, null, 1));
process.exit(out.failed.length ? 1 : 0);
})();
