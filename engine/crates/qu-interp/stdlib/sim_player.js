(function () {
  'use strict';
  /* The player of Qu's `sim` module. It draws numbers the Qu engine computed and
     contains no model: no equations, no integrator. The data object below says
     what the panels, the controls and the scene shapes are. */
  var D = __DATA__;
  var NS = D.signals.length, NC = 0, i, j, k;
  D.scene.shapes.forEach(function (s) { s.o = NC; NC += s.n; });
  var dt = D.dt, SERVER = !!D.server, FOLLOW = D.scene.follow;
  var HAS_SCENE = D.scene.shapes.length > 0;
  var reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  var cv = document.getElementById('c'), ctx = cv.getContext('2d');
  var elPlay = document.getElementById('play'), elRestart = document.getElementById('restart');
  var elScrub = document.getElementById('scrub'), elClock = document.getElementById('clock');
  var elSpeed = document.getElementById('speed'), elNote = document.getElementById('note');
  var elRun = document.getElementById('runsel'), elLive = document.getElementById('livebar');
  var elTrail = document.getElementById('trailOn'), elReduce = document.getElementById('reduceOn');
  var trailOn = true;
  elReduce.checked = reduce;

  // ---- decode: the engine sends integers in fixed units, constants once, repeats by reference ----
  function decode(run) {
    var chans = [], n = run.n, q;
    run.ch.forEach(function (c, idx) {
      var a;
      if (c.r !== undefined) a = chans[c.r];
      else if (c.c !== undefined) { a = new Array(n); for (q = 0; q < n; q++) a[q] = c.c; }
      else { a = new Array(n); for (q = 0; q < n; q++) a[q] = c.a[q] * c.p / 100000; }
      chans.push(a);
    });
    return { name: run.name, n: n, S: chans.slice(0, NS), C: chans.slice(NS), cam: null };
  }
  var RUNS = D.runs.map(decode);
  window.__quSim = { D: D, runs: RUNS };   // read by the test harness, which compares them with the .qusim file

  function cr(a, f, n) {
    var i0 = Math.max(0, Math.min(n - 2, Math.floor(f))), u = f - i0;
    var p0 = a[Math.max(0, i0 - 1)], p1 = a[i0], p2 = a[i0 + 1], p3 = a[Math.min(n - 1, i0 + 2)];
    return 0.5 * (2 * p1 + (p2 - p0) * u + (2 * p0 - 5 * p1 + 4 * p2 - p3) * u * u + (3 * p1 - p0 - 3 * p2 + p3) * u * u * u);
  }
  function lin(a, f, n) {
    var i0 = Math.max(0, Math.min(n - 2, Math.floor(f))), u = f - i0;
    return a[i0] + (a[i0 + 1] - a[i0]) * u;
  }
  function niceStep(span, target) {
    var raw = span / target, p = Math.pow(10, Math.floor(Math.log10(raw))), m = raw / p;
    return (m < 1.5 ? 1 : m < 3.5 ? 2 : m < 7.5 ? 5 : 10) * p;
  }
  function panelRange(R, p) {
    var lo = Infinity, hi = -Infinity;
    p.signals.forEach(function (si) { var a = R.S[si]; for (var q = 0; q < a.length; q++) { if (a[q] < lo) lo = a[q]; if (a[q] > hi) hi = a[q]; } });
    p.limits.forEach(function (l) { if (l.y < lo) lo = l.y; if (l.y > hi) hi = l.y; });
    if (!(hi > lo)) { lo -= 1; hi += 1; }
    var s = hi - lo; return [lo - s * 0.08, hi + s * 0.08];
  }

  // Camera: a critically damped follower of one signal, computed over the whole record so scrubbing is deterministic.
  var w0 = 5, camS = { c1: 0, c2: 0, v1: 0, v2: 0 };
  function camReset(x) { camS.c1 = camS.c2 = x; camS.v1 = camS.v2 = 0; }
  function camStep(x) {
    var a1 = w0 * w0 * (x - camS.c1) - 2 * w0 * camS.v1; camS.v1 += a1 * dt; camS.c1 += camS.v1 * dt;
    var a2 = w0 * w0 * (camS.c1 - camS.c2) - 2 * w0 * camS.v2; camS.v2 += a2 * dt; camS.c2 += camS.v2 * dt;
    return camS.c2;
  }
  RUNS.forEach(function (R) {
    if (FOLLOW < 0) return;
    var a = R.S[FOLLOW]; R.cam = new Array(R.n); camReset(a[0]);
    for (var q = 0; q < R.n; q++) R.cam[q] = camStep(a[q]);
  });
  RUNS.forEach(function (R) { R.rng = D.panels.map(function (p) { return panelRange(R, p); }); });

  var liveMode = false, cur = 0, X = RUNS[0], n = X.n, T = (n - 1) * dt;
  var rng = X.rng;

  // ---- theme ----
  var P = {};
  function readTheme() {
    var cs = getComputedStyle(document.documentElement);
    ['--panel', '--ink', '--mute', '--grid', '--axis', '--accent', '--warn', '--rail', '--l1', '--l2', '--l3', '--l4', '--l5', '--l6', '--ghost']
      .forEach(function (key) { P[key.slice(2)] = cs.getPropertyValue(key).trim(); });
    P.ghost = parseFloat(P.ghost);
    P.pal = [P.l1, P.l2, P.l3, P.l4, P.l5, P.l6];
  }
  readTheme();
  var mq = window.matchMedia('(prefers-color-scheme: dark)');
  if (mq.addEventListener) mq.addEventListener('change', function () { readTheme(); dirty = true; kick(); });

  // ---- layout ----
  var W = 0, H = 0, dpr = 1, RC = {};
  function layout() {
    var rect = cv.getBoundingClientRect();
    W = Math.max(300, Math.round(rect.width));
    var np = D.panels.length;
    H = Math.round(Math.max(300, Math.min(W * 0.98, window.innerHeight - 170), (HAS_SCENE ? 330 : 80) + np * 130));
    dpr = Math.min(3, window.devicePixelRatio || 1);
    cv.style.height = H + 'px';
    cv.width = Math.round(W * dpr); cv.height = Math.round(H * dpr);
    var m = W < 560 ? 12 : 18, gap = 10, hp = Math.max(96, Math.min(150, (H - 2 * m - (HAS_SCENE ? 240 : 0)) / Math.max(1, np)));
    RC.p = [];
    var y = m;
    if (HAS_SCENE) {
      var hs = H - 2 * m - np * hp - np * gap; RC.s = { x: m, y: y, w: W - 2 * m, h: Math.max(160, hs) }; y += RC.s.h + gap;
    }
    for (var q = 0; q < np; q++) { RC.p.push({ x: m, y: y, w: W - 2 * m, h: hp }); y += hp + gap; }
    dirty = true;
  }

  // ---- drawing ----
  function font(sz, wt, mono) {
    return (wt || 400) + ' ' + sz + 'px ' + (mono ? 'ui-monospace,SFMono-Regular,Consolas,monospace' : 'system-ui,-apple-system,Segoe UI,Roboto,sans-serif');
  }
  function txt(s, x, y, col, sz, al, wt, mono) {
    ctx.font = font(sz, wt, mono); ctx.fillStyle = col; ctx.textAlign = al || 'left'; ctx.textBaseline = 'alphabetic'; ctx.fillText(s, x, y);
  }
  function box(r) {
    ctx.strokeStyle = P.grid; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(r.x, r.y + r.h + 0.5); ctx.lineTo(r.x + r.w, r.y + r.h + 0.5); ctx.stroke();
  }
  function polyline(a, f0, f1, XX, YY, col, lw) {
    ctx.beginPath();
    var i0 = Math.ceil(f0), i1 = Math.floor(f1), started = false;
    if (f0 < i0 - 1e-9) { ctx.moveTo(XX(f0 * dt), YY(lin(a, f0, n))); started = true; }
    for (var q = i0; q <= i1; q++) { var px = XX(q * dt), py = YY(a[q]); if (!started) { ctx.moveTo(px, py); started = true; } else ctx.lineTo(px, py); }
    if (f1 > i1 + 1e-9) ctx.lineTo(XX(f1 * dt), YY(lin(a, f1, n)));
    ctx.strokeStyle = col; ctx.lineWidth = lw; ctx.lineJoin = 'round'; ctx.lineCap = 'round'; ctx.stroke();
  }
  function seriesPanel(r, p, idx, t, last) {
    var f = t / dt, xl = r.x + 46, xr = r.x + r.w - 8, yt = r.y + 20, yb = r.y + r.h - 16;
    function XX(s) { return xl + (xr - xl) * s / T; }
    var lo = rng[idx][0], hi = rng[idx][1];
    function YY(v) { return yb - (yb - yt) * (v - lo) / (hi - lo); }
    var st = niceStep(hi - lo, 3), v0 = Math.ceil(lo / st) * st, v;
    ctx.lineWidth = 1;
    for (v = v0; v <= hi + 1e-9; v += st) {
      var yy = Math.round(YY(v)) + 0.5;
      ctx.strokeStyle = Math.abs(v) < st * 1e-6 ? P.axis : P.grid;
      ctx.beginPath(); ctx.moveTo(xl, yy); ctx.lineTo(xr, yy); ctx.stroke();
      txt((Math.abs(v) < 1e-9 ? 0 : v).toFixed(st < 1 ? (st < 0.1 ? 2 : 1) : 0), xl - 7, yy + 4, P.mute, 11, 'right', 400, true);
    }
    var xs = niceStep(T, 6), s;
    for (s = 0; s <= T + 1e-9; s += xs) {
      var xx = Math.round(XX(s)) + 0.5;
      ctx.strokeStyle = P.grid; ctx.beginPath(); ctx.moveTo(xx, yt); ctx.lineTo(xx, yb); ctx.stroke();
      if (last) { var dec = Math.max(0, Math.ceil(-Math.log10(xs) - 1e-9)); txt((liveMode ? (s - T).toFixed(dec) : s.toFixed(dec)) + ' s', xx, yb + 13, P.mute, 11, 'center', 400, true); }
    }
    if (p.limits.length > 1) {   // faint shading beyond the outermost limits
      var hiL = Math.max.apply(null, p.limits.map(function (l) { return l.y; })), loL = Math.min.apply(null, p.limits.map(function (l) { return l.y; }));
      ctx.save(); ctx.globalAlpha = 0.07; ctx.fillStyle = P.warn;
      if (YY(hiL) > yt) ctx.fillRect(xl, yt, xr - xl, YY(hiL) - yt);
      if (YY(loL) < yb) ctx.fillRect(xl, YY(loL), xr - xl, yb - YY(loL));
      ctx.restore();
    }
    p.limits.forEach(function (l) {
      var yy = Math.round(YY(l.y)) + 0.5;
      ctx.save(); ctx.setLineDash([5, 4]); ctx.strokeStyle = P.warn; ctx.lineWidth = 1.25;
      ctx.beginPath(); ctx.moveTo(xl, yy); ctx.lineTo(xr, yy); ctx.stroke(); ctx.restore();
      txt(l.label, xr - 2, yy + (l.y > (lo + hi) / 2 ? 12 : -4), P.warn, 11, 'right', 600);
    });
    ctx.save(); ctx.beginPath(); ctx.rect(xl, yt - 4, xr - xl, yb - yt + 8); ctx.clip();
    if (!liveMode) p.signals.forEach(function (si, q) {
      ctx.globalAlpha = P.ghost; polyline(X.S[si], 0, n - 1, XX, YY, P.pal[q % 6], 1.25); ctx.globalAlpha = 1;
    });
    p.signals.forEach(function (si, q) { polyline(X.S[si], 0, f, XX, YY, P.pal[q % 6], 2); });
    if (p.limits.length && !liveMode) {   // where the first signal sits on a limit
      var sg0 = X.S[p.signals[0]], mid = (lo + hi) / 2, i1s = Math.min(n - 1, Math.floor(f));
      p.limits.forEach(function (l) {
        var tol = 1e-3 * Math.abs(l.y), start = -1, i;
        var on = function (v) { return l.y > mid ? v >= l.y - tol : v <= l.y + tol; };
        ctx.save(); ctx.strokeStyle = P.warn; ctx.lineWidth = 5; ctx.lineCap = 'butt'; ctx.globalAlpha = 0.9;
        for (i = 0; i <= i1s + 1; i++) {
          var hit = i <= i1s && on(sg0[i]);
          if (hit && start < 0) start = i;
          if (!hit && start >= 0) {
            ctx.beginPath(); ctx.moveTo(XX(start * dt), YY(l.y)); ctx.lineTo(XX(Math.max(start, i - 1) * dt + (i - 1 > start ? 0 : dt * 0.5)), YY(l.y)); ctx.stroke(); start = -1;
          }
        }
        ctx.restore();
      });
    }
    ctx.restore();
    var px = XX(t);
    ctx.strokeStyle = P.ink; ctx.globalAlpha = 0.35; ctx.lineWidth = 1;
    ctx.beginPath(); ctx.moveTo(Math.round(px) + 0.5, yt); ctx.lineTo(Math.round(px) + 0.5, yb); ctx.stroke(); ctx.globalAlpha = 1;
    p.signals.forEach(function (si, q) {
      ctx.beginPath(); ctx.arc(px, YY(lin(X.S[si], f, n)), 3.6, 0, 6.2832); ctx.fillStyle = P.panel; ctx.fill();
      ctx.lineWidth = 2; ctx.strokeStyle = P.pal[q % 6]; ctx.stroke();
    });
    txt(p.title, r.x + 2, r.y + 11, P.ink, 12, 'left', 650);
    var lx = r.x + 2 + ctx.measureText(p.title).width + 16;
    p.signals.forEach(function (si, q) {
      var val = lin(X.S[si], f, n), lab = D.signals[si].label, s2 = lab + ' ' + (val >= 0 ? '+' : '-') + Math.abs(val).toFixed(p.dec);
      ctx.font = font(11, 400, true);
      if (lx + 13 + ctx.measureText(s2).width > r.x + r.w) s2 = lab;
      if (lx + 13 + ctx.measureText(s2).width > r.x + r.w) return;
      ctx.fillStyle = P.pal[q % 6]; ctx.fillRect(lx, r.y + 4, 9, 3);
      txt(s2, lx + 13, r.y + 11, P.mute, 11, 'left', 400, true);
      lx += 13 + ctx.measureText(s2).width + 14;
    });
  }

  function roundRect(x, y, w, h, rad) {
    ctx.beginPath(); ctx.moveTo(x + rad, y); ctx.lineTo(x + w - rad, y); ctx.quadraticCurveTo(x + w, y, x + w, y + rad);
    ctx.lineTo(x + w, y + h - rad); ctx.quadraticCurveTo(x + w, y + h, x + w - rad, y + h); ctx.lineTo(x + rad, y + h);
    ctx.quadraticCurveTo(x, y + h, x, y + h - rad); ctx.lineTo(x, y + rad); ctx.quadraticCurveTo(x, y, x + rad, y); ctx.closePath();
  }
  function coord(sh, c, f) { return cr(X.C[sh.o + c], f, n); }
  function scene(r, t) {
    var f = t / dt, v = D.scene.view, s = Math.min(r.w / (v[1] - v[0]), (r.h - 40) / (v[3] - v[2]));
    var cx = FOLLOW >= 0 ? lin(X.cam, f, n) : (v[0] + v[1]) / 2, gy = r.y + r.h - 22, midx = r.x + r.w / 2;
    function SX(wx) { return midx + (wx - cx) * s; }
    function SY(wy) { return gy - (wy - v[2]) * s; }
    ctx.save(); ctx.beginPath(); ctx.rect(r.x, r.y, r.w, r.h); ctx.clip();
    if (FOLLOW >= 0) {   // ruler along the bottom so that the pan reads as motion
      var st = niceStep(r.w / s, 8), k0 = Math.floor((cx - r.w / 2 / s) / st), k1 = Math.ceil((cx + r.w / 2 / s) / st), kk;
      ctx.lineWidth = 1;
      for (kk = k0; kk <= k1; kk++) {
        var tx = Math.round(SX(kk * st)) + 0.5, major = (kk % 4 === 0);
        ctx.strokeStyle = major ? P.axis : P.grid; ctx.beginPath(); ctx.moveTo(tx, gy + 5); ctx.lineTo(tx, gy + (major ? 13 : 9)); ctx.stroke();
        if (major) txt((kk * st).toFixed(st < 1 ? 1 : 0), tx, gy + 22, P.mute, 10, 'center', 400, true);
      }
    }
    D.scene.shapes.forEach(function (sh) {
      var col = P.pal[sh.c % 6], a, b, q, pts;
      ctx.lineCap = 'round'; ctx.lineJoin = 'round';
      if (sh.k === 'line' || sh.k === 'poly') {
        pts = []; for (q = 0; q < sh.n; q += 2) pts.push([SX(coord(sh, q, f)), SY(coord(sh, q + 1, f))]);
        ctx.beginPath(); ctx.moveTo(pts[0][0], pts[0][1]); for (q = 1; q < pts.length; q++) ctx.lineTo(pts[q][0], pts[q][1]);
        ctx.strokeStyle = col; ctx.lineWidth = 3; ctx.stroke();
      } else if (sh.k === 'chain') {
        pts = []; for (q = 0; q < sh.n; q += 2) pts.push([SX(coord(sh, q, f)), SY(coord(sh, q + 1, f))]);
        for (q = 0; q < pts.length - 1; q++) {
          ctx.beginPath(); ctx.moveTo(pts[q][0], pts[q][1]); ctx.lineTo(pts[q + 1][0], pts[q + 1][1]);
          ctx.strokeStyle = P.pal[(sh.c + q) % 6]; ctx.lineWidth = Math.max(4, 0.022 * s); ctx.stroke();
        }
        for (q = 0; q < pts.length; q++) {
          ctx.beginPath(); ctx.arc(pts[q][0], pts[q][1], q === pts.length - 1 ? 5 : 4, 0, 6.2832);
          ctx.fillStyle = P.panel; ctx.fill(); ctx.lineWidth = 2; ctx.strokeStyle = q === pts.length - 1 ? P.pal[(sh.c + q - 1) % 6] : P.ink; ctx.stroke();
        }
      } else if (sh.k === 'circle') {
        ctx.beginPath(); ctx.arc(SX(coord(sh, 0, f)), SY(coord(sh, 1, f)), Math.max(1, coord(sh, 2, f) * s), 0, 6.2832);
        ctx.fillStyle = P.panel; ctx.fill(); ctx.lineWidth = 2.5; ctx.strokeStyle = col; ctx.stroke();
      } else if (sh.k === 'rect') {
        a = coord(sh, 2, f) * s; b = coord(sh, 3, f) * s;
        ctx.fillStyle = col; roundRect(SX(coord(sh, 0, f)), SY(coord(sh, 1, f)) - b, a, b, Math.min(6, a / 3, b / 3)); ctx.fill();
      } else if (sh.k === 'trace') {
        if (!trailOn || reduce) return;
        var TR = 0.9, seg = 36, prev = null;
        for (q = 0; q <= seg; q++) {
          var tt = Math.max(0, t - TR + TR * q / seg), ff = tt / dt;
          var cur2 = [SX(coord(sh, 0, ff)), SY(coord(sh, 1, ff))];
          if (prev) {
            var u = q / seg;
            ctx.beginPath(); ctx.moveTo(prev[0], prev[1]); ctx.lineTo(cur2[0], cur2[1]);
            ctx.strokeStyle = col; ctx.globalAlpha = u * u * 0.4; ctx.lineWidth = 0.8 + 2.4 * u; ctx.stroke();
          }
          prev = cur2;
        }
        ctx.globalAlpha = 1;
      }
    });
    ctx.restore();
    txt(D.title, r.x + 2, r.y + 12, P.ink, 12, 'left', 650);
    if (liveMode) {
      var parts = D.controls.filter(function (c) { return c.kind === 'toggle'; }).map(function (c) { return c.label + ' ' + (cv_[c.idx] ? 'on' : 'off'); });
      if (parts.length) txt(parts.join('   '), r.x + r.w - 2, r.y + 12, P.mute, 11, 'right', 600);
    }
  }

  var eSm = null;
  function draw() {
    if (liveMode) {   // autoscale, eased so the axes do not jump
      var tg = D.panels.map(function (p) { return panelRange(X, p); });
      if (!eSm) eSm = tg.map(function (a) { return a.slice(); });
      for (var q = 0; q < tg.length; q++) {
        eSm[q][0] += (tg[q][0] - eSm[q][0]) * (tg[q][0] < eSm[q][0] ? 0.5 : 0.02);
        eSm[q][1] += (tg[q][1] - eSm[q][1]) * (tg[q][1] > eSm[q][1] ? 0.5 : 0.02);
      }
      rng = eSm;
    } else rng = X.rng;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, W, H); ctx.fillStyle = P.panel; ctx.fillRect(0, 0, W, H);
    if (HAS_SCENE) { scene(RC.s, t); box(RC.s); }
    D.panels.forEach(function (p, idx) { seriesPanel(RC.p[idx], p, idx, t, idx === D.panels.length - 1); box(RC.p[idx]); });
    if (showStats && stats.n > 2) {
      var s = 'frames ' + stats.n + '  mean ' + stats.mean.toFixed(2) + ' ms  max ' + stats.max.toFixed(1) + ' ms  late>20ms ' + stats.late + '  draw ' + (stats.drawSum / Math.max(1, stats.drawN)).toFixed(2) + ' ms (max ' + stats.drawMax.toFixed(1) + ')';
      txt(s, W - 10, H - 4, P.mute, 10, 'right', 400, true);
    }
  }

  // ---- controls: built from the data, not written per model ----
  D.controls.forEach(function (c, q) { c.idx = q; });
  var cv_ = D.controls.map(function (c) { return c.value; });
  var impIdx = -1;
  D.controls.forEach(function (c) { if (c.kind === 'impulse' && impIdx < 0) impIdx = c.idx; });
  function el(tag, attrs, text) {
    var e2 = document.createElement(tag), key;
    for (key in attrs) e2.setAttribute(key, attrs[key]);
    if (text) e2.textContent = text;
    return e2;
  }
  var pendingImp = '', pendingReset = true, uiSet = [];
  function fmtVal(c, val) { return (c.step < 1 ? val.toFixed(2) : val.toFixed(0)); }
  D.controls.forEach(function (c) {
    var wrap;
    if (c.kind === 'toggle') {
      wrap = el('label', {}); var cb = el('input', { type: 'checkbox', id: 'ctl' + c.idx }); cb.checked = c.value !== 0; wrap.appendChild(cb); wrap.appendChild(document.createTextNode(' ' + c.label));
      cb.addEventListener('change', function () { cv_[c.idx] = cb.checked ? 1 : 0; dirty = true; kick(); });
      uiSet[c.idx] = function (v) { cb.checked = v !== 0; };
      elLive.appendChild(wrap);
    } else if (c.kind === 'impulse') {
      var bl = el('button', { type: 'button' }, c.label + ' left'), br = el('button', { type: 'button' }, c.label + ' right');
      var out = el('output', {}, fmtVal(c, c.value));
      var sl = el('input', { type: 'range', min: c.min, max: c.max, step: c.step, value: c.value, 'aria-label': c.label + ' size' });
      sl.addEventListener('input', function () { cv_[c.idx] = parseFloat(sl.value); out.textContent = fmtVal(c, cv_[c.idx]); });
      bl.addEventListener('click', function () { shove(c.idx, -1); }); br.addEventListener('click', function () { shove(c.idx, 1); });
      elLive.appendChild(bl); elLive.appendChild(br); wrap = el('label', {}, c.label + ' size'); wrap.appendChild(sl); elLive.appendChild(wrap); elLive.appendChild(out);
    } else {
      wrap = el('label', {}, c.label + ' '); var out2 = el('output', {}, fmtVal(c, c.value));
      var sl2 = el('input', { type: 'range', min: c.min, max: c.max, step: c.step, value: c.value, 'aria-label': c.label });
      sl2.addEventListener('input', function () {
        cv_[c.idx] = parseFloat(sl2.value); out2.textContent = fmtVal(c, cv_[c.idx]);
        if (c.kind === 'start') { liveInit(); eSm = null; }
        dirty = true; kick();
      });
      uiSet[c.idx] = function (v) { sl2.value = v; out2.textContent = fmtVal(c, v); };
      wrap.appendChild(sl2); elLive.appendChild(wrap); elLive.appendChild(out2);
    }
  });
  var bReset = el('button', { type: 'button', id: 'reset' }, 'Reset'); elLive.appendChild(bReset);
  function shove(idx, dir) { pendingImp = idx + ':' + (dir * cv_[idx]); if (!playing || !wantPlay) play(); dirty = true; kick(); }

  // ---- input: one declarative layer from devices to the named controls ----
  // Bindings come from the data (control.bind, e.g. key:ArrowLeft:+1, pad:axis0:inv,
  // pointer:drag-x:spring). Keyboard events, Pointer Events (mouse, touch, pen; a touchpad
  // arrives as pointer + wheel) and the Gamepad API (polled once per frame) all end in
  // setVal / shove, the same calls the on-screen controls make. No per-model event code.
  var BD = [], held = {}, owners = {}, ptrs = {}, padPrev = {}, padAxisLive = {}, DZ = 0.15, padInfo = '';
  D.controls.forEach(function (c) {
    (c.bind || []).forEach(function (s) {
      var p = s.split(':');
      BD.push({ c: c, dev: p[0], inp: p[1], mods: p.slice(2), id: BD.length });
    });
  });
  function keyName(e) { return e.key === ' ' ? 'Space' : (e.key && e.key.length === 1 ? e.key.toLowerCase() : e.key); }
  function bindKey(b) { return b.inp === ' ' ? 'Space' : (b.inp.length === 1 ? b.inp.toLowerCase() : b.inp); }
  function sgn(b) { return b.mods.indexOf('-1') >= 0 ? -1 : (b.mods.indexOf('+1') >= 0 ? 1 : 0); }
  function setVal(c, v) {
    v = Math.max(c.min, Math.min(c.max, v));
    if (v === cv_[c.idx]) return;
    cv_[c.idx] = v; if (uiSet[c.idx]) uiSet[c.idx](v); dirty = true; kick();
  }
  function flip(c) { cv_[c.idx] = cv_[c.idx] ? 0 : 1; if (uiSet[c.idx]) uiSet[c.idx](cv_[c.idx]); dirty = true; kick(); }
  function press(b, side) {   // an edge: key down, pad button rising, pointer tap
    if (b.c.kind === 'toggle') flip(b.c);
    else if (b.c.kind === 'impulse') shove(b.c.idx, side !== undefined ? side : sgn(b));
  }
  function releaseAll() { held = {}; ptrs = {}; owners = {}; }   // focus lost: nothing stays pressed
  function onKey(e, down) {
    if (!liveMode) return false;
    var tg = e.target && e.target.tagName; if (tg === 'INPUT' || tg === 'SELECT' || tg === 'TEXTAREA') return false;
    var k = keyName(e), hit = false;
    BD.forEach(function (b) {
      if (b.dev !== 'key' || bindKey(b) !== k) return;
      hit = true;
      if (b.c.kind === 'slider') { if (down) held[b.id] = true; else delete held[b.id]; }
      else if (down && !e.repeat) press(b);
    });
    if (hit && !down) hit = true;
    return hit;
  }
  function ptrFrac(e, b) {
    var r = cv.getBoundingClientRect();
    var f = b.inp === 'drag-x' ? (e.clientX - r.left) / r.width : 1 - (e.clientY - r.top) / r.height;
    f = Math.max(0, Math.min(1, f)); return b.mods.indexOf('inv') >= 0 ? 1 - f : f;
  }
  function onPtr(e, type) {
    if (!liveMode) return;
    var q, b, st;
    if (type === 'down') {
      st = ptrs[e.pointerId] = { x: e.clientX, y: e.clientY, t: now_(), moved: false, own: -1 };
      for (q = 0; q < BD.length; q++) {   // each pointer claims the first free drag binding, so two thumbs steer two controls
        b = BD[q];
        if (b.dev === 'pointer' && (b.inp === 'drag-x' || b.inp === 'drag-y') && owners[b.id] === undefined) { owners[b.id] = e.pointerId; st.own = b.id; break; }
      }
      if (cv.setPointerCapture) { try { cv.setPointerCapture(e.pointerId); } catch (x) { } }
      if (st.own >= 0) setVal(BD[st.own].c, BD[st.own].c.min + ptrFrac(e, BD[st.own]) * (BD[st.own].c.max - BD[st.own].c.min));
    } else if (type === 'move') {
      st = ptrs[e.pointerId]; if (!st) return;
      if (Math.abs(e.clientX - st.x) + Math.abs(e.clientY - st.y) > 8) st.moved = true;
      if (st.own >= 0) setVal(BD[st.own].c, BD[st.own].c.min + ptrFrac(e, BD[st.own]) * (BD[st.own].c.max - BD[st.own].c.min));
    } else {   // up or cancel
      st = ptrs[e.pointerId]; if (!st) return;
      if (st.own >= 0) { delete owners[st.own]; if (BD[st.own].mods.indexOf('spring') >= 0) springBack(BD[st.own].c); }
      if (type === 'up' && !st.moved && now_() - st.t < 300) {
        var r = cv.getBoundingClientRect();
        BD.forEach(function (bb) {
          if (bb.dev !== 'pointer') return;
          if (bb.inp === 'tap') press(bb); else if (bb.inp === 'tap-side') press(bb, e.clientX < r.left + r.width / 2 ? -1 : 1);
        });
      }
      delete ptrs[e.pointerId];
    }
  }
  function now_() { return performance.now(); }
  function springBack(c) { setVal(c, c.value); }
  function onWheel(e) {
    if (!liveMode) return false;
    var hit = false, dy = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
    BD.forEach(function (b) {
      if (b.dev !== 'pointer' || b.inp !== 'wheel') return;
      hit = true; setVal(b.c, cv_[b.c.idx] - (b.mods.indexOf('inv') >= 0 ? -1 : 1) * dy * (b.c.max - b.c.min) / 800);
    });
    return hit;
  }
  function dead(a) { var m = Math.abs(a); return m < DZ ? 0 : Math.sign(a) * (m - DZ) / (1 - DZ); }
  function pads() { var g = (typeof navigator !== 'undefined' && navigator.getGamepads) ? navigator.getGamepads() : []; for (var q = 0; q < g.length; q++) if (g[q] && g[q].connected !== false) return g[q]; return null; }
  // One call per frame while Live: held keys ramp their slider, the first gamepad is polled.
  function inputTick(sec) {
    var q, b, c, dir, rate;
    var sliders = {};
    BD.forEach(function (bb) { if (bb.dev === 'key' && bb.c.kind === 'slider') { var s2 = sliders[bb.c.idx] || (sliders[bb.c.idx] = { c: bb.c, dir: 0, spring: false }); if (held[bb.id]) s2.dir += sgn(bb); if (bb.mods.indexOf('spring') >= 0) s2.spring = true; } });
    Object.keys(sliders).forEach(function (k) {
      var s2 = sliders[k]; c = s2.c; rate = (c.max - c.min) * 0.5 * sec;
      dir = Math.max(-1, Math.min(1, s2.dir));
      if (dir !== 0) setVal(c, cv_[c.idx] + dir * rate);
      else if (s2.spring) { var d0 = c.value - cv_[c.idx]; setVal(c, Math.abs(d0) <= rate ? c.value : cv_[c.idx] + Math.sign(d0) * rate); }
    });
    var g = pads();
    if (!g) { if (padInfo) { padInfo = ''; padPrev = {}; padAxisLive = {}; } return; }
    BD.forEach(function (bb) {
      if (bb.dev !== 'pad') return;
      if (bb.inp.indexOf('axis') === 0) {
        var a = dead(g.axes[parseInt(bb.inp.slice(4), 10)] || 0), inv = bb.mods.indexOf('inv') >= 0 ? -1 : 1;
        if (a !== 0 || padAxisLive[bb.id]) {   // only while the stick is off centre (and once more when it returns), so it does not fight the keyboard
          setVal(bb.c, bb.c.min + (a * inv + 1) / 2 * (bb.c.max - bb.c.min)); padAxisLive[bb.id] = a !== 0;
        }
      } else {
        var bt = g.buttons[parseInt(bb.inp.slice(6), 10)], on = !!bt && (bt.pressed || bt.value > 0.5);
        if (on && !padPrev[bb.id]) press(bb);
        padPrev[bb.id] = on;
      }
    });
  }
  document.addEventListener('keyup', function (e) { if (onKey(e, false)) e.preventDefault(); });
  window.addEventListener('blur', releaseAll);
  var resumeOnShow = false;
  document.addEventListener('visibilitychange', function () {
    if (document.hidden) { releaseAll(); resumeOnShow = wantPlay && !liveMode; if (resumeOnShow) pause(); }
    else if (resumeOnShow) { resumeOnShow = false; play(); }
  });
  ['down', 'move', 'up', 'cancel'].forEach(function (t) { cv.addEventListener('pointer' + t, function (e) { onPtr(e, t); }); });
  cv.addEventListener('wheel', function (e) { if (onWheel(e)) e.preventDefault(); });
  window.addEventListener('gamepadconnected', function (e) { padInfo = e.gamepad ? e.gamepad.id : 'gamepad'; elNote.textContent = 'Gamepad connected: ' + padInfo; });
  window.addEventListener('gamepaddisconnected', function () { padInfo = ''; padPrev = {}; padAxisLive = {}; elNote.textContent = 'Gamepad disconnected.'; });
  function inputHint() {
    if (!BD.length) return '';
    var by = {};
    BD.forEach(function (b) { (by[b.c.label] = by[b.c.label] || []).push(b.dev + ' ' + b.inp + (b.mods.length ? ' ' + b.mods.join(' ') : '')); });
    return ' Input: ' + Object.keys(by).map(function (k) { return k + ' = ' + by[k].join(', '); }).join('; ') + '.';
  }
  window.__quInput = { tick: inputTick, values: cv_, bindings: BD, key: onKey, ptr: onPtr, wheel: onWheel, release: releaseAll, held: function () { return held; } };

  // ---- live mode: the Qu engine that served this page steps the model, this page only draws ----
  var acc = 0, LV = null, inflight = false, serverDown = false;
  var net = { requests: 0, samples: 0, rttSum: 0, rttMax: 0 };
  window.__quNet = net;
  function liveInit() {
    var q, z = RUNS[0];
    LV = { name: 'live', n: z.n, S: [], C: [], cam: [] };
    for (q = 0; q < NS; q++) LV.S.push(z.S[q].map(function () { return z.S[q][0]; }));
    for (q = 0; q < NC; q++) LV.C.push(z.C[q].map(function () { return z.C[q][0]; }));
    for (q = 0; q < z.n; q++) LV.cam.push(0);
    acc = 0; pendingReset = true; pendingImp = '';
    if (liveMode) X = LV;
  }
  function put(row) {
    var q;
    for (q = 0; q < NS; q++) { LV.S[q].shift(); LV.S[q].push(row[q]); }
    for (q = 0; q < NC; q++) { LV.C[q].shift(); LV.C[q].push(row[NS + q]); }
    LV.cam.shift(); LV.cam.push(FOLLOW >= 0 ? camStep(row[FOLLOW]) : 0);
  }
  function request() {
    if (inflight || serverDown) return;
    var kk = Math.min(24, Math.floor(acc / dt)); if (kk < 1) return;
    var url = '/step?n=' + kk + '&reset=' + (pendingReset ? 1 : 0) + '&c=' + cv_.join(',') + (pendingImp ? '&imp=' + pendingImp : '');
    var wasReset = pendingReset; pendingReset = false; pendingImp = ''; inflight = true;
    var t0 = performance.now();
    fetch(url, { cache: 'no-store' }).then(function (r) { return r.json(); }).then(function (j) {
      var rtt = performance.now() - t0; net.requests++; net.rttSum += rtt; if (rtt > net.rttMax) net.rttMax = rtt;
      if (wasReset && FOLLOW >= 0) { camReset(j.s[0][FOLLOW]); for (var q = 0; q < LV.cam.length; q++) LV.cam[q] = j.s[0][FOLLOW]; }
      j.s.forEach(function (row) { put(row); net.samples++; });
      acc -= j.s.length * dt; if (acc < 0) acc = 0;
      inflight = false; dirty = true; kick();
    }).catch(function () {
      inflight = false; serverDown = true;
      elNote.textContent = 'The Qu server is not reachable. Start it again from the script that wrote this page (sim_serve).';
      dirty = true; kick();
    });
  }
  function liveAdvance(sec) { acc = Math.min(acc + sec, 0.25); request(); }

  function setMode(live) {
    if (live && !SERVER) return;
    liveMode = live;
    elLive.hidden = !live; document.getElementById('recbar').hidden = live;
    document.getElementById('modeRec').setAttribute('aria-pressed', live ? 'false' : 'true');
    document.getElementById('modeLive').setAttribute('aria-pressed', live ? 'true' : 'false');
    if (live) {
      serverDown = false; liveInit(); X = LV; n = X.n; T = (n - 1) * dt; t = T; eSm = null; wantPlay = false; playing = false;
      elNote.textContent = 'Live: the Qu process that served this page integrates the model; this page only draws what it sends. Controls above act on that process. R resets.' + inputHint();
      play();
    } else { useRun(cur); wantPlay = false; playing = false; setNote(); }
    dirty = true; kick();
  }
  if (!SERVER) document.getElementById('modeLive').hidden = true;
  function useRun(q) { cur = q; X = RUNS[q]; n = X.n; T = (n - 1) * dt; rng = X.rng; t = 0; rate = 0; dirty = true; }

  // ---- playback clock ----
  var t = 0, playing = false, wantPlay = false, rate = 0, speed = 1, last = 0, dirty = true, raf = 0, showStats = false;
  var stats = { n: 0, sum: 0, mean: 0, max: 0, late: 0, drawSum: 0, drawN: 0, drawMax: 0 };
  window.__quStats = stats;
  function ui() {
    if (!liveMode) {
      elScrub.value = Math.round(1000 * t / T);
      elClock.textContent = t.toFixed(2) + ' / ' + T.toFixed(2) + ' s';
      elScrub.setAttribute('aria-valuetext', t.toFixed(2) + ' seconds');
    }
    elPlay.textContent = wantPlay ? 'Pause' : (!liveMode && t >= T - 1e-9 ? 'Replay' : 'Play');
    elPlay.setAttribute('aria-pressed', wantPlay ? 'true' : 'false');
  }
  function frame(now) {
    raf = 0;
    // Simulation time follows the clock exactly: no easing of the rate (it
    // would bend the dynamics), and a long frame advances by what elapsed,
    // up to a quarter second; a hidden tab pauses and re-anchors instead.
    var dtr = last ? Math.min(0.25, (now - last) / 1000) : 0; last = now;
    if (playing) {
      if (dtr > 0) { stats.n++; var ms = dtr * 1000; stats.sum += ms; stats.mean = stats.sum / stats.n; if (ms > stats.max) stats.max = ms; if (ms > 20) stats.late++; }
      var target = wantPlay ? speed : 0;
      rate = target;
      if (liveMode) { inputTick(dtr); liveAdvance(rate * dtr); } else t += rate * dtr;
      if (!liveMode && t >= T) { t = T; wantPlay = false; rate = 0; }
      if (!wantPlay && rate < 0.002) { playing = false; rate = 0; }
      dirty = true;
    }
    if (dirty) { var d0 = performance.now(); draw(); ui(); dirty = false; var dm = performance.now() - d0; stats.drawSum += dm; stats.drawN++; if (dm > stats.drawMax) stats.drawMax = dm; }
    if (playing) raf = requestAnimationFrame(frame); else last = 0;
  }
  function kick() { if (!raf) raf = requestAnimationFrame(frame); }
  function play() {
    if (!liveMode && t >= T - 1e-9) { t = 0; stats.n = 0; stats.sum = 0; stats.max = 0; stats.late = 0; stats.drawSum = 0; stats.drawN = 0; stats.drawMax = 0; }
    wantPlay = true; playing = true; if (reduce) rate = speed; last = 0; kick();
  }
  function pause() { wantPlay = false; if (reduce) { playing = false; rate = 0; } kick(); }
  function seek(s) { t = Math.max(0, Math.min(T, s)); rate = 0; dirty = true; kick(); }
  bReset.addEventListener('click', function () { liveInit(); eSm = null; if (!wantPlay) play(); dirty = true; kick(); });
  if (RUNS.length < 2) elRun.hidden = true;
  RUNS.forEach(function (R, q) { elRun.appendChild(el('option', { value: q }, R.name)); });
  elRun.addEventListener('change', function () { wantPlay = false; playing = false; useRun(parseInt(elRun.value, 10)); kick(); });
  document.getElementById('modeRec').addEventListener('click', function () { if (liveMode) setMode(false); });
  document.getElementById('modeLive').addEventListener('click', function () { if (!liveMode) setMode(true); });
  elPlay.addEventListener('click', function () { wantPlay ? pause() : play(); ui(); });
  elRestart.addEventListener('click', function () { seek(0); });
  elScrub.addEventListener('input', function () { wantPlay = false; playing = false; seek(T * elScrub.value / 1000); });
  elSpeed.addEventListener('change', function () { speed = parseFloat(elSpeed.value); });
  function step(k) { if (liveMode) return; if (wantPlay) pause(); seek(Math.round(t / dt + k) * dt); ui(); }
  document.getElementById('stepBack').addEventListener('click', function () { step(-1); });
  document.getElementById('stepFwd').addEventListener('click', function () { step(1); });
  elTrail.addEventListener('change', function () { trailOn = elTrail.checked; dirty = true; kick(); });
  elReduce.addEventListener('change', function () { reduce = elReduce.checked; setNote(); dirty = true; kick(); });
  document.addEventListener('keydown', function (e) {
    if (e.target && e.target.tagName === 'SELECT') return;
    var key = e.key;
    if (onKey(e, true)) { e.preventDefault(); return; }
    if (key === ' ' && (e.target === elScrub || e.target.tagName === 'BUTTON' || e.target.tagName === 'INPUT')) return;
    if (liveMode) {
      if (key === 'r') { bReset.click(); return; }
      if (key === 'a' && impIdx >= 0) { shove(impIdx, -1); return; }
      if (key === 'd' && impIdx >= 0) { shove(impIdx, 1); return; }
      var dg = parseInt(key, 10), tg = D.controls.filter(function (c) { return c.kind === 'toggle'; });
      if (dg >= 1 && dg <= tg.length) { var cb = document.getElementById('ctl' + tg[dg - 1].idx); cb.checked = !cb.checked; cb.dispatchEvent(new Event('change')); return; }
    }
    if (key === ' ' || key === 'k') { e.preventDefault(); wantPlay ? pause() : play(); ui(); }
    else if (liveMode && (key === 'ArrowRight' || key === 'ArrowLeft' || key === 'Home')) { return; }
    else if (key === ',' || key === '.') step(key === '.' ? 1 : -1);
    else if (key === 'ArrowRight') seek(t + (e.shiftKey ? 0.1 : 0.5));
    else if (key === 'ArrowLeft') seek(t - (e.shiftKey ? 0.1 : 0.5));
    else if (key === 'Home') seek(0);
    else if (key === 'f') { showStats = !showStats; dirty = true; kick(); }
  });
  if (window.ResizeObserver) new ResizeObserver(function () { layout(); kick(); }).observe(cv.parentElement);
  window.addEventListener('resize', function () { layout(); kick(); });
  layout();
  function setNote() {
    elNote.textContent = (reduce ? 'Reduced motion is on: the animation does not start by itself. Press Play or drag the slider. ' : 'Space plays or pauses, the arrow keys step, comma and period step one sample, Home restarts, F shows measured frame times. ')
      + 'These curves are what the Qu engine computed, sampled at ' + (1 / dt).toFixed(0) + ' Hz.'
      + (SERVER ? ' The Live tab asks the Qu process that served this page to step the model.' : '');
  }
  setNote();
  dirty = true; draw(); ui();
  if (!reduce) setTimeout(play, 350);
})();
