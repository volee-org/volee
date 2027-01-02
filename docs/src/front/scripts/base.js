// What every script of the home page shares: the language, the theme, the movement, one clock
// for all of it, and one voice for a screen reader.
import { LED, M, bird, mix } from './birds.js';
export const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const root = document.documentElement;
export const site = { lang: root.lang === 'fr' ? 'fr' : 'en', theme: root.dataset.theme, paused: false, on: { theme: [], tick: [] } };
export const calm = matchMedia('(prefers-reduced-motion: reduce)');
export const still = () => site.paused || calm.matches;
export const t = (en, fr) => site.lang === 'fr' ? fr : en;

function setPause(p) {
  site.paused = p;
  for (const b of $$('[data-pause]')) { b.setAttribute('aria-pressed', p); b.hidden = calm.matches; }
  if (p) site.on.tick.forEach(f => f(true));
}

async function copy(b) {
  const from = $('#' + b.dataset.copy), word = b.firstElementChild; let ok = true; b._word ??= word.textContent;
  try { await navigator.clipboard.writeText(from.textContent.trim()); } catch { ok = false; const r = document.createRange(); r.selectNodeContents(from); const s = getSelection(); s.removeAllRanges(); s.addRange(r); }
  word.textContent = ok ? t('Copied', 'Copié') : t('Selected: copy it', 'Sélectionné\u00a0: copiez-le');
  say(word.textContent); clearTimeout(b._to); b._to = setTimeout(() => { word.textContent = b._word; }, 2400);
}
/** Calls `f` when a box changes size, in the next frame: a page that changes its own height while the
    browser measures it is an error in some browsers. */
export const sized = (f) => { let asked = 0; return new ResizeObserver(() => { asked ||= requestAnimationFrame(() => { asked = 0; f(); }); }); };
/** One polite voice for everything a screen reader must hear. */
export function say(s) { const v = $('#voice'); v.textContent = ''; setTimeout(() => { v.textContent = s; }, 30); }

export function start() {
  setPause(false);
  addEventListener('volee:theme', () => { site.theme = root.dataset.theme; site.on.theme.forEach(f => f(site.theme)); });
  addEventListener('click', e => { const b = e.target.closest('button'); if (!b) return; if (b.dataset.copy) copy(b); else if ('pause' in b.dataset) setPause(!site.paused); });
  calm.addEventListener('change', () => setPause(site.paused));
  let last = 0;
  const loop = now => { if (now - last > 80 && !document.hidden) { last = now; if (!still()) site.on.tick.forEach(f => f(false)); } requestAnimationFrame(loop); };
  requestAnimationFrame(loop);
}

// How a bird shows its state: posture first, colour second.
export function look(b, T) {
  const p = (T + b.off) % 40; let pose = 'sit', eye = (T + b.off * 3) % 47 < 2 ? 'closed' : 'open', f = 0, tw = 0, dy = 0, c = b.c;
  if (b.state === 'work') { f = (T >> 1) % 4; tw = p < 18 ? 1 : 0; if (p > 13 && p < 18 || p > 21 && p < 25) pose = 'peck'; }
  if (b.state === 'sleep') { pose = 'sleep'; eye = 'closed'; c = mix(c, 0x565a92, .42); }
  if (b.state === 'wait') { pose = (T >> 1) % 2 ? 'up' : 'down'; eye = 'wide'; c = M.red; if (still()) pose = 'up'; }
  if (b.state === 'done') { eye = p < 26 ? 'happy' : eye; pose = 'proud'; if (p === 3 || p === 4) dy = -2; }
  if (b.state === 'merged') { eye = p < 26 ? 'happy' : eye; pose = 'proud'; }
  if (b.role === 'coord') f = (T + b.off) % 30 < 4 ? 1 : 0;
  if (b.joy > T && b.state !== 'wait') { eye = 'happy'; if (T % 6 < 2) dy = -1; }
  if (still()) { dy = 0; if (b.state === 'work') { pose = 'sit'; tw = 1; } if (eye === 'closed' && b.state !== 'sleep') eye = 'open'; }
  return { sprite: bird({ u: b.u, c, pose, eye, f, twig: tw, led: LED[b.state] || LED.watch, role: b.role, scarf: b.scarf, d: b.d }), dy };
}
