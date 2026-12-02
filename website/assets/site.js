// Qu site behaviour, shared by every page: theme, mobile menu, search,
// copy buttons, the documentation rail, maths, and the home specimens.
// No framework and no network calls except the two a page opts into:
// the search index (this site's own file, loaded the first time search
// opens) and KaTeX (only on pages that contain TeX).
(function () {
  "use strict";
  var root = document.documentElement;
  var KEY = "qu-theme";

  // Where the site root is, from this script's own URL, so the same file
  // works at a domain root, under /Qu/, and from a file:// checkout.
  var me = document.currentScript || document.querySelector('script[src$="assets/site.js"]');
  var BASE = me ? me.src.replace(/assets\/site\.js(\?.*)?$/, "") : "";

  // ── theme ─────────────────────────────────────────────────────────
  try {
    var saved = localStorage.getItem(KEY);
    if (saved === "light" || saved === "dark") root.setAttribute("data-theme", saved);
  } catch (e) { /* storage blocked: the system theme stands */ }

  function currentTheme() {
    var t = root.getAttribute("data-theme");
    if (t) return t;
    return matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }
  function syncThemeButtons() {
    var dark = currentTheme() === "dark";
    document.querySelectorAll("[data-theme-toggle]").forEach(function (b) {
      b.setAttribute("aria-label", dark ? "Switch to light theme" : "Switch to dark theme");
      b.setAttribute("title", dark ? "Light theme" : "Dark theme");
    });
  }
  syncThemeButtons();

  document.addEventListener("click", function (ev) {
    var btn = ev.target.closest && ev.target.closest("[data-theme-toggle]");
    if (!btn) return;
    var next = currentTheme() === "dark" ? "light" : "dark";
    // Colours cross-fade for a moment (site.css, motion section).
    root.classList.add("theme-anim");
    clearTimeout(window.__quThemeT);
    window.__quThemeT = setTimeout(function () { root.classList.remove("theme-anim"); }, 450);
    root.setAttribute("data-theme", next);
    try { localStorage.setItem(KEY, next); } catch (e) {}
    syncThemeButtons();
  });

  // ── mobile menu ───────────────────────────────────────────────────
  var menuBtn = document.querySelector(".menubtn");
  var nav = document.getElementById("topnav");
  if (menuBtn && nav) {
    menuBtn.addEventListener("click", function () {
      var open = nav.classList.toggle("open");
      menuBtn.setAttribute("aria-expanded", open ? "true" : "false");
    });
    document.addEventListener("keydown", function (ev) {
      if (ev.key === "Escape" && nav.classList.contains("open")) {
        nav.classList.remove("open");
        menuBtn.setAttribute("aria-expanded", "false");
        menuBtn.focus();
      }
    });
  }

  // ── copy buttons on code ──────────────────────────────────────────
  function addCopy(pre) {
    if (pre.parentNode.classList && pre.parentNode.classList.contains("codewrap")) return;
    var wrap = document.createElement("div");
    wrap.className = "codewrap";
    pre.parentNode.insertBefore(wrap, pre);
    wrap.appendChild(pre);
    var b = document.createElement("button");
    b.type = "button";
    b.className = "copybtn";
    b.textContent = "Copy";
    b.setAttribute("aria-label", "Copy code to clipboard");
    b.addEventListener("click", function () {
      var text = pre.innerText.replace(/\n$/, "");
      function done(ok) {
        b.textContent = ok ? "Copied" : "Select and copy";
        b.classList.toggle("done", ok);
        setTimeout(function () { b.textContent = "Copy"; b.classList.remove("done"); }, 1600);
      }
      function fallback() {
        var r = document.createRange();
        r.selectNodeContents(pre);
        var s = getSelection(); s.removeAllRanges(); s.addRange(r);
        var ok = false;
        try { ok = document.execCommand("copy"); } catch (e) {}
        done(ok);
      }
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(function () { done(true); }, fallback);
      } else { fallback(); }
    });
    wrap.appendChild(b);
  }
  document.querySelectorAll(
    ".example > pre, .docmain pre, .demomain pre.hl, section pre:not(.nocopy), .specimen pre.code"
  ).forEach(function (pre) {
    if (pre.closest(".out") || pre.closest("table")) return;
    addCopy(pre);
  });

  // ── documentation: chapter list on phones, contents rail on wide screens
  var side = document.querySelector(".doclayout > .side");
  if (side) {
    var t = document.createElement("button");
    t.type = "button";
    t.className = "sidetoggle";
    var here = side.querySelector("a.here");
    t.innerHTML = '<span>Chapters</span><span class="cur"></span>';
    t.querySelector(".cur").textContent = here ? here.textContent : "";
    t.setAttribute("aria-expanded", "false");
    side.id = side.id || "chapters";
    t.setAttribute("aria-controls", side.id);
    t.addEventListener("click", function () {
      var open = side.classList.toggle("open");
      t.setAttribute("aria-expanded", open ? "true" : "false");
    });
    side.parentNode.insertBefore(t, side);
    if (here) {
      // Bring the current chapter into the sidebar's own view.
      var top = here.offsetTop - side.clientHeight / 3;
      if (top > 0) side.scrollTop = top;
    }
  }
  var toc = document.querySelector(".docmain .onthispage");
  var layout = document.querySelector(".doclayout");
  if (toc && layout && side && toc.querySelectorAll("a").length > 1) {
    var rail = document.createElement("aside");
    rail.className = "doctoc";
    rail.setAttribute("aria-label", "On this page");
    rail.innerHTML = '<p class="doctoc-h">On this page</p>';
    var list = document.createElement("ul");
    toc.querySelectorAll("a").forEach(function (a) {
      var li = document.createElement("li");
      li.appendChild(a.cloneNode(true));
      list.appendChild(li);
    });
    rail.appendChild(list);
    var back = document.createElement("a");
    back.href = "#top"; back.className = "totop"; back.textContent = "Back to top";
    rail.appendChild(back);
    layout.appendChild(rail);
    layout.classList.add("has-toc");
    if ("IntersectionObserver" in window) {
      var links = {};
      list.querySelectorAll("a").forEach(function (a) { links[a.getAttribute("href").slice(1)] = a; });
      var heads = Object.keys(links).map(function (id) { return document.getElementById(id); }).filter(Boolean);
      var current = null;
      var io = new IntersectionObserver(function (entries) {
        entries.forEach(function (e) {
          if (e.isIntersecting) {
            if (current) current.removeAttribute("aria-current");
            current = links[e.target.id];
            if (current) current.setAttribute("aria-current", "true");
          }
        });
      }, { rootMargin: "-70px 0px -70% 0px" });
      heads.forEach(function (h) { io.observe(h); });
    }
  }

  // ── maths: KaTeX, only where a page has TeX in it ─────────────────
  var mainEl = document.querySelector(".docmain");
  if (mainEl && /\\\(|\\\[/.test(mainEl.textContent)) {
    var CDN = "https://cdn.jsdelivr.net/npm/katex@0.16.11/dist/";
    var css = document.createElement("link");
    css.rel = "stylesheet"; css.href = CDN + "katex.min.css"; css.crossOrigin = "anonymous";
    document.head.appendChild(css);
    var k = document.createElement("script");
    k.src = CDN + "katex.min.js"; k.crossOrigin = "anonymous";
    k.onload = function () {
      var ar = document.createElement("script");
      ar.src = CDN + "contrib/auto-render.min.js"; ar.crossOrigin = "anonymous";
      ar.onload = function () {
        try {
          window.renderMathInElement(mainEl, {
            delimiters: [
              { left: "\\[", right: "\\]", display: true },
              { left: "\\(", right: "\\)", display: false }
            ],
            ignoredTags: ["script", "noscript", "style", "textarea", "pre", "code", "svg"],
            throwOnError: false
          });
        } catch (e) { /* leave the TeX source readable */ }
      };
      document.head.appendChild(ar);
    };
    document.head.appendChild(k);
  }

  // ── home: the three specimens ─────────────────────────────────────
  // The open figure's traces sweep in like a scope trace (home.css). Only
  // in a visible tab, only with motion welcome, and the class is taken off
  // again after the sweep's length whatever happened -- so a trace can
  // never be left undrawn by an animation that did not run.
  var calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  function sweep(pane) {
    if (calm || !pane || document.visibilityState !== "visible") return;
    var lines = pane.querySelectorAll(".figsvg polyline");
    lines.forEach(function (pl) {
      if ((pl.getAttribute("points") || "").length < 200) return;
      // A faint copy underneath, so the trace is readable even before
      // (or without) the sweep.
      if (!pl.__ghost) {
        var g = pl.cloneNode(false);
        g.setAttribute("class", "ghost");
        g.setAttribute("opacity", "0.28");
        pl.parentNode.insertBefore(g, pl);
        pl.__ghost = g;
      }
      pl.setAttribute("pathLength", "1");
      pl.classList.remove("sweep");
      void pl.getBoundingClientRect();
      pl.classList.add("sweep");
    });
    clearTimeout(pane.__sweepT);
    pane.__sweepT = setTimeout(function () {
      lines.forEach(function (pl) { pl.classList.remove("sweep"); });
    }, 1900);
  }
  sweep(document.querySelector(".pane.on"));
  document.querySelectorAll("[data-specimens]").forEach(function (box) {
    var tabs = Array.prototype.slice.call(box.querySelectorAll('[role="tab"]'));
    function show(i, focus) {
      tabs.forEach(function (tb, j) {
        var on = i === j;
        tb.setAttribute("aria-selected", on ? "true" : "false");
        tb.tabIndex = on ? 0 : -1;
        var p = document.getElementById(tb.getAttribute("aria-controls"));
        if (!p) return;
        var was = p.classList.contains("on");
        p.classList.toggle("on", on);
        if (on && !was) {
          p.classList.add("entering");
          setTimeout(function () { p.classList.remove("entering"); }, 400);
          sweep(p);
        }
      });
      if (focus) tabs[i].focus();
    }
    tabs.forEach(function (tb, i) {
      tb.addEventListener("click", function () { show(i, false); });
      tb.addEventListener("keydown", function (ev) {
        var n = tabs.length, j = -1;
        if (ev.key === "ArrowRight") j = (i + 1) % n;
        else if (ev.key === "ArrowLeft") j = (i - 1 + n) % n;
        else if (ev.key === "Home") j = 0;
        else if (ev.key === "End") j = n - 1;
        if (j >= 0) { ev.preventDefault(); show(j, true); }
      });
    });
  });

  // ── download: point at this visitor's platform ────────────────────
  if (document.querySelector("[data-os-pick]")) {
    var ua = navigator.userAgent || "";
    var plat = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || "";
    var both = plat + " " + ua;
    var os = /iPhone|iPad|Android/i.test(both) ? "" : /Win/i.test(both) ? "windows" : /Mac/i.test(both) ? "macos" : /Linux|X11|CrOS/i.test(both) ? "linux" : "";
    var card = os && document.querySelector('[data-os="' + os + '"]');
    if (card) {
      card.classList.add("yours");
      var tag = card.querySelector(".yourtag");
      if (tag) tag.hidden = false;
      var grid = card.parentNode;
      if (grid && grid.firstElementChild !== card) grid.insertBefore(card, grid.firstElementChild);
    }
  }

  // ── search ────────────────────────────────────────────────────────
  var dlg = null, input = null, listEl = null, items = null, loading = false, sel = 0, lastFocus = null;
  var KIND = { fn: "Function", doc: "Chapter", sec: "Section", demo: "Demo", page: "Page" };

  function esc(s) {
    return String(s).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; });
  }
  function buildDialog() {
    dlg = document.createElement("div");
    dlg.className = "qsearch";
    dlg.setAttribute("role", "dialog");
    dlg.setAttribute("aria-modal", "true");
    dlg.setAttribute("aria-label", "Search the Qu documentation");
    dlg.innerHTML =
      '<div class="box">' +
      '<div class="field"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>' +
      '<input id="qsearch-input" type="search" autocomplete="off" spellcheck="false" placeholder="Search functions, chapters, demos" aria-label="Search" aria-controls="qsearch-results" aria-autocomplete="list">' +
      '<button type="button" class="esc" aria-label="Close search">Esc</button></div>' +
      '<ul id="qsearch-results" role="listbox" aria-label="Results"></ul>' +
      '<div class="foot"><span>Enter opens</span><span>&uarr; &darr; move</span><span>Esc closes</span></div>' +
      "</div>";
    document.body.appendChild(dlg);
    input = dlg.querySelector("input");
    listEl = dlg.querySelector("ul");
    dlg.addEventListener("click", function (ev) {
      if (ev.target === dlg || (ev.target.closest && ev.target.closest(".esc"))) closeSearch();
    });
    input.addEventListener("input", function () { sel = 0; render(); });
    input.addEventListener("keydown", function (ev) {
      var links = listEl.querySelectorAll("a[role=option]");
      if (ev.key === "ArrowDown") { ev.preventDefault(); sel = Math.min(sel + 1, links.length - 1); mark(links); }
      else if (ev.key === "ArrowUp") { ev.preventDefault(); sel = Math.max(sel - 1, 0); mark(links); }
      else if (ev.key === "Enter") { if (links[sel]) { ev.preventDefault(); location.href = links[sel].href; } }
      else if (ev.key === "Escape") { ev.preventDefault(); closeSearch(); }
    });
    // Keep keyboard focus inside the dialog while it is open.
    dlg.addEventListener("keydown", function (ev) {
      if (ev.key !== "Tab") return;
      var f = dlg.querySelectorAll("input, button, a[href]");
      if (!f.length) return;
      var first = f[0], last = f[f.length - 1];
      if (ev.shiftKey && document.activeElement === first) { ev.preventDefault(); last.focus(); }
      else if (!ev.shiftKey && document.activeElement === last) { ev.preventDefault(); first.focus(); }
    });
  }
  function mark(links) {
    links.forEach(function (a, i) { a.setAttribute("aria-selected", i === sel ? "true" : "false"); });
    if (links[sel]) {
      links[sel].scrollIntoView({ block: "nearest" });
      input.setAttribute("aria-activedescendant", links[sel].id);
    }
  }
  function loadIndex(cb) {
    if (items) return cb();
    if (window.QU_SEARCH) { items = window.QU_SEARCH; return cb(); }
    if (loading) return;
    loading = true;
    var s = document.createElement("script");
    s.src = BASE + "assets/search-index.js";
    s.onload = function () { items = window.QU_SEARCH || []; loading = false; cb(); };
    s.onerror = function () {
      loading = false;
      listEl.innerHTML = '<li><p class="hint">The search index could not be loaded. The <a href="' + BASE + 'refs.html">reference page</a> lists every function.</p></li>';
    };
    document.head.appendChild(s);
  }
  function score(it, q, toks) {
    var t = it[2].toLowerCase(), d = (it[3] || "").toLowerCase(), k = it[0];
    var tail = t.split(".").pop();
    var s = 0;
    if (t === q) s = 1000;
    else if (k === "fn" && tail === q) s = 900;
    else if (t.indexOf(q) === 0) s = 700 - t.length;
    else if (k === "fn" && tail.indexOf(q) === 0) s = 650 - t.length;
    else if (t.indexOf(q) > 0) s = 400 - t.indexOf(q) - t.length / 4;
    else {
      var hay = t + " " + d;
      for (var i = 0; i < toks.length; i++) {
        if (hay.indexOf(toks[i]) < 0) return 0;
        s += t.indexOf(toks[i]) >= 0 ? 40 : 10;
      }
      s += 50;
    }
    if (k === "fn") s += 6; else if (k === "doc") s += 5; else if (k === "page") s += 4; else if (k === "demo") s += 2;
    return s;
  }
  function hilite(text, q) {
    var i = text.toLowerCase().indexOf(q);
    if (i < 0 || !q) return esc(text);
    return esc(text.slice(0, i)) + "<mark>" + esc(text.slice(i, i + q.length)) + "</mark>" + esc(text.slice(i + q.length));
  }
  function render() {
    if (!dlg) return;
    var raw = input.value.trim();
    var q = raw.toLowerCase().replace(/\(\)?$/, "");
    if (!q) {
      listEl.innerHTML = '<li><p class="hint">Type a function name such as <code>fft</code>, <code>butter</code> or <code>pdf.render</code>, or a topic such as <em>window</em>, <em>Kalman</em> or <em>impedance</em>.</p></li>';
      return;
    }
    if (!items) { listEl.innerHTML = '<li><p class="hint">Loading the index&hellip;</p></li>'; return; }
    var toks = q.split(/\s+/).filter(Boolean);
    var res = [];
    for (var i = 0; i < items.length; i++) {
      var s = score(items[i], q, toks);
      if (s > 0) res.push([s, items[i]]);
    }
    res.sort(function (a, b) { return b[0] - a[0] || a[1][2].length - b[1][2].length; });
    res = res.slice(0, 40);
    if (!res.length) {
      listEl.innerHTML = '<li><p class="hint">Nothing matches <strong>' + esc(raw) + '</strong>. Try a shorter word, or browse the <a href="' + BASE + 'refs.html">full reference</a>.</p></li>';
      return;
    }
    if (sel >= res.length) sel = 0;
    listEl.innerHTML = res.map(function (r, j) {
      var it = r[1];
      var title = it[0] === "fn" ? "<code>" + hilite(it[2], q) + "</code>" : hilite(it[2], q);
      return '<li role="presentation"><a role="option" id="qs-' + j + '" href="' + BASE + esc(it[1]) + '" aria-selected="' + (j === sel ? "true" : "false") + '">' +
        '<span class="kind">' + (KIND[it[0]] || "") + '</span><span class="t">' + title + "</span>" +
        '<span class="d">' + esc(it[3] || "") + "</span></a></li>";
    }).join("");
  }
  function openSearch(prefill) {
    if (!dlg) buildDialog();
    lastFocus = document.activeElement;
    dlg.classList.add("open");
    document.body.style.overflow = "hidden";
    if (typeof prefill === "string") input.value = prefill;
    input.focus();
    input.select();
    render();
    loadIndex(render);
  }
  function closeSearch() {
    if (!dlg) return;
    dlg.classList.remove("open");
    document.body.style.overflow = "";
    if (lastFocus && lastFocus.focus) lastFocus.focus();
  }
  window.quOpenSearch = openSearch;
  document.addEventListener("click", function (ev) {
    var b = ev.target.closest && ev.target.closest("[data-search]");
    if (b) { ev.preventDefault(); openSearch(b.getAttribute("data-search-q") || undefined); }
  });
  document.addEventListener("keydown", function (ev) {
    var tag = (ev.target.tagName || "").toLowerCase();
    var typing = tag === "input" || tag === "textarea" || tag === "select" || ev.target.isContentEditable;
    if ((ev.key === "k" || ev.key === "K") && (ev.ctrlKey || ev.metaKey)) { ev.preventDefault(); openSearch(); }
    // A page with its own filter box (refs.html) keeps "/" for that box.
    else if (ev.key === "/" && !typing && !ev.ctrlKey && !ev.metaKey && !ev.altKey && !document.querySelector(".reffind")) { ev.preventDefault(); openSearch(); }
  });
  // A search box written into a page (the docs index) opens the dialog
  // with what was typed.
  // `?q=word` on any page opens the search with that word (the address
  // search engines are told about in the home page's structured data).
  try {
    var qp = new URLSearchParams(location.search).get("q");
    if (qp) openSearch(qp);
  } catch (e) {}
  document.querySelectorAll("form[data-search-form]").forEach(function (f) {
    f.addEventListener("submit", function (ev) {
      ev.preventDefault();
      var v = f.querySelector("input");
      openSearch(v ? v.value : "");
    });
  });
})();
