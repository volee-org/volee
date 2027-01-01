/* What moves in the rest of the page: one movement for a section, worked out from the place
   of the page and from nothing else, so that it goes back when the reader does.
   0 when the drawing comes in from below, 1 once its middle is in the middle of the window.
   A jump (a link, a search, a reload), the print, no movement: it is drawn finished. */
import { calm, site, still } from './base.js';
export const Walk = (() => {
  const items = []; let asked = false, was = null, paper = false;
  const clamp = v => Math.max(0, Math.min(1, v));
  function run(force) {
    asked = false; const H = innerHeight, y = scrollY, leap = was === null || Math.abs(y - was) > H * .75; was = y; const at = items.map(i => i.el.getBoundingClientRect());
    items.forEach((i, n) => {
      const r = at[n]; if (!paper && !still() && (r.bottom < -40 || r.top > H + 40)) { i.full = false; if (r.width) i.away?.(); return; }
      if (leap) i.full = true; const p = paper || still() || i.full ? 1 : clamp(((H - r.top) / (H * .5 + r.height / 2) - .3) / .7), k = Math.round(p * i.steps); if (k === i.k && force !== true) return; i.k = k; i.draw(k / i.steps);
    });
  }
  const ask = () => { if (!asked) { asked = true; requestAnimationFrame(() => run()); } }, all = () => run(true);
  return {
    clamp, all, add(el, draw, steps = 200) { if (el) items.push({ el, draw, steps, k: -1, full: false }); },
    begin() {
      run(true); addEventListener('scroll', ask, { passive: true }); addEventListener('resize', () => requestAnimationFrame(all)); site.on.theme.push(all); site.on.tick.push(f => { if (f === true) all(); }); calm.addEventListener('change', all);
      addEventListener('beforeprint', () => { paper = true; all(); }); addEventListener('afterprint', () => { paper = false; all(); });
    },
  };
})();
