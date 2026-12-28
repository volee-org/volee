'use strict';
// What the three directions share: language, theme, copy, panels, and one clock for all movement.
const FR = {}; // every page adds its French texts; the English is in the HTML
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const store = { get(k) { try { return localStorage.getItem('volee-style-' + k); } catch { return null; } }, set(k, v) { try { localStorage.setItem('volee-style-' + k, v); } catch { /* private mode */ } } };
const site = { lang: 'en', theme: 'dark', paused: false, on: { lang: [], theme: [], tick: [] } };
const calm = matchMedia('(prefers-reduced-motion: reduce)');
const still = () => site.paused || calm.matches;
const t = (en, fr) => site.lang === 'fr' ? fr : en;

function setLang(l) {
  site.lang = l; document.documentElement.lang = l;
  for (const e of $$('[data-t]')) { e._en ??= e.innerHTML; const f = FR[e.dataset.t]; if (f === undefined) console.error('no French for', e.dataset.t); e.innerHTML = l === 'fr' && f ? f : e._en; }
  for (const e of $$('[data-label]')) { e._la ??= e.getAttribute('aria-label'); e.setAttribute('aria-label', l === 'fr' ? FR[e.dataset.label] : e._la); }
  for (const b of $$('[data-lang]')) b.setAttribute('aria-pressed', b.dataset.lang === l);
  site.on.lang.forEach(f => f(l));
}
function setTheme(v) {
  site.theme = v; document.documentElement.dataset.theme = v;
  site.on.theme.forEach(f => f(v));
}
function setPause(p) {
  site.paused = p;
  for (const b of $$('[data-pause]')) { b.setAttribute('aria-pressed', p); b.hidden = calm.matches; }
  if (p) site.on.tick.forEach(f => f(true));
}

async function copy(b) {
  const text = $('#' + b.dataset.copy).textContent.trim(); let ok = true;
  try { await navigator.clipboard.writeText(text); } catch { ok = false; const r = document.createRange(); r.selectNodeContents($('#' + b.dataset.copy)); const s = getSelection(); s.removeAllRanges(); s.addRange(r); }
  b._txt ??= $('[data-t]', b);
  b._txt.textContent = ok ? t('Copied', 'Copié') : t('Selected: copy it', 'Sélectionné : copiez-le');
  say(b._txt.textContent); clearTimeout(b._to); b._to = setTimeout(() => { b._txt.innerHTML = site.lang === 'fr' ? FR[b._txt.dataset.t] : b._txt._en ?? 'Copy'; }, 2400);
}
// one polite voice for everything a screen reader must hear
function say(s) { const v = $('#voice'); v.textContent = ''; setTimeout(() => { v.textContent = s; }, 30); }

// "Is it safe?" and "How to remove it": one opens, the other closes; Escape closes
function panels() {
  const all = $$('[data-panel]');
  const show = (b, on) => { b.setAttribute('aria-expanded', on); $('#' + b.dataset.panel).hidden = !on; };
  for (const b of all) b.addEventListener('click', () => { const on = b.getAttribute('aria-expanded') !== 'true'; all.forEach(o => show(o, o === b && on)); site.on.tick.forEach(f => f(true)); });
  addEventListener('keydown', e => { if (e.key !== 'Escape') return; const b = all.find(o => o.getAttribute('aria-expanded') === 'true'); if (b && ($('#' + b.dataset.panel).contains(document.activeElement) || document.activeElement === b)) { show(b, false); b.focus(); } });
}

function start() {
  const wide = matchMedia('(prefers-color-scheme: light)');
  setTheme(store.get('theme') || (wide.matches ? 'light' : 'dark'));
  setLang(store.get('lang') || 'en');
  panels(); setPause(false);
  addEventListener('click', e => {
    const b = e.target.closest('button'); if (!b) return;
    if (b.dataset.lang) { setLang(b.dataset.lang); store.set('lang', site.lang); }
    else if ('theme' in b.dataset) { setTheme(site.theme === 'dark' ? 'light' : 'dark'); store.set('theme', site.theme); }
    else if (b.dataset.copy) copy(b);
    else if ('pause' in b.dataset) setPause(!site.paused);
  });
  calm.addEventListener('change', () => setPause(site.paused));
  // the page that shows the three directions side by side drives the theme from outside
  addEventListener('message', e => { const m = e.data && e.data.volee; if (!m) return; if (m.theme) setTheme(m.theme); if (m.lang) setLang(m.lang); });
  if (parent !== window) parent.postMessage({ volee: 'ready' }, '*');
  let last = 0;
  const loop = now => { if (now - last > 80 && !document.hidden) { last = now; if (!still()) site.on.tick.forEach(f => f(false)); } requestAnimationFrame(loop); };
  requestAnimationFrame(loop);
}

// Puts one sprite of birds.js on a canvas of its own, cut to its edges; `cell` css pixels for one pixel of the drawing.
function sprite(cv, g, cell) {
  const k = cell / g.K; let x0 = g.w, y0 = g.h, x1 = 0, y1 = 0;
  g.px.forEach((c, i) => { if (c >= 0) { const x = i % g.w, y = i / g.w | 0; x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y); } });
  const w = x1 - x0 + 1, h = y1 - y0 + 1, im = new ImageData(w, h);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) { const c = g.px[(y + y0) * g.w + x + x0], i = (y * w + x) * 4; if (c >= 0) { im.data[i] = c >> 16; im.data[i + 1] = c >> 8 & 255; im.data[i + 2] = c & 255; im.data[i + 3] = 255; } }
  cv.width = w; cv.height = h; cv.getContext('2d').putImageData(im, 0, 0); cv.style.width = w * k + 'px'; cv.style.height = h * k + 'px';
}

// How a bird shows its state: posture first, colour second.
function look(b, T) {
  const p = (T + b.off) % 40; let pose = 'sit', eye = (T + b.off * 3) % 47 < 2 ? 'closed' : 'open', f = 0, tw = 0, dy = 0, c = b.c;
  if (b.state === 'work') { f = (T >> 1) % 4; tw = p < 18 ? 1 : 0; if (p > 13 && p < 18 || p > 21 && p < 25) pose = 'peck'; }
  if (b.state === 'sleep') { pose = 'sleep'; eye = 'closed'; c = mix(c, 0x565a92, .42); }
  if (b.state === 'wait') { pose = (T >> 1) % 2 ? 'up' : 'down'; eye = 'wide'; c = M.red; if (still()) pose = 'up'; }
  if (b.state === 'done') { eye = p < 26 ? 'happy' : eye; pose = 'proud'; if (p === 3 || p === 4) dy = -2; }
  if (b.role === 'coord') f = (T + b.off) % 30 < 4 ? 1 : 0;
  if (b.joy > T && b.state !== 'wait') { eye = 'happy'; if (T % 6 < 2) dy = -1; }
  if (still()) { dy = 0; if (b.state === 'work') { pose = 'sit'; tw = 1; } if (eye === 'closed' && b.state !== 'sleep') eye = 'open'; }
  return { sprite: bird({ u: b.u, c, pose, eye, f, twig: tw, led: LED[b.state] || LED.watch, role: b.role, scarf: b.scarf, d: b.d }), dy };
}
// How much larger the page is drawn: 1, 1.25 or 1.5 (see base.css).
const zoom = () => parseFloat(getComputedStyle(document.documentElement).fontSize) / 16;
