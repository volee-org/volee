/* Pieces of the screen, further down the page: the same drawing as the demo, with its
   own state, cut where the text needs it. */
import { $, $$, site, sized } from './base.js';
import { Demo } from '../demo/demo.js';
import { Engine } from '../demo/engine.js';
import { PALETTES } from '../demo/grid.js';
import { Screen } from '../demo/screen.js';
export const Pieces = (() => {
  const find = (g, s) => { for (let y = 0; y < g.h; y++) if (g.cells.slice(y * g.w, (y + 1) * g.w).map(q => q.c).join('').includes(s)) return y; return 0; };
  /* One request of Messages: beside its list when there is room, alone when there is not. */
  const box = (c, line, pick, h) => {
    c = Math.min(c, 64); const wide = c >= 39, keys = ['M', { line }, 900]; if (pick) keys.push(pick);
    return { w: wide ? c + 45 : c + 2, h: 40, keys, cut: () => wide ? [42, 5, c, h] : [1, 7, c, h] };
  };
  const P = {
    head: c => c >= 51 ? { w: 118, h: 30, cut: () => [8, 0, c, 1] } : c >= 44 ? { w: 100, h: 30, cut: () => [8, 0, c, 1] } : { w: 48, h: 30, cut: () => [8, 0, 12, 1] },
    done: c => c >= 84 ? { w: c + 4, h: 40, keys: ['R', 900], cut: g => [2, find(g, 'FINISHED ·'), c, 23] } : { w: Math.min(c, 76) + 2, h: 34, keys: ['R', 900], cut: g => [1, find(g, 'Its work is finished'), Math.min(c, 76), 19] },
    who: c => ({ w: c + 2, h: 36, cut: () => [1, 3, c, 20] }),
    whole: c => ({ w: c, h: 27, cut: () => [0, 0, c, 27] }),
    rail: c => ({ w: c, h: 26, cut: () => [0, 0, c, 26] }),
    ask: c => box(c, 'refunds-api:permission', '1', 24),
    read: c => ({ w: c, h: 27, keys: [{ pick: 'docs-fix' }, 'd'], cut: () => [0, 1, c, 25] }),
    red: c => box(c, 'search-spike:question', '', 12),
    yellow: c => box(c, 'refunds-web:opinion', '', 14),
    merge: c => ({ w: c + 6, h: 12, keys: [{ pick: 'docs-fix' }, 'd', 'd', '2', 'enter', 600], cut: g => [3, find(g, '╔═ merge'), c, 9] }),
  };
  function draw(el) {
    const phone = innerWidth < 700, cw = 7.5, ch = phone ? 18 : 16, most = Number(el.dataset.most ?? 99);
    const c = Math.min(most, Math.floor((el.clientWidth - 24) / cw)), key = [c, ch, site.theme].join(); if (c < 20 || el._k === key) return; el._k = key;
    const spec = P[el.dataset.piece](c), e = new Engine(), look = { beat: 0, moves: false }, shoot = () => Screen.draw(e, spec.w, spec.h, look); let now = 1; e.tick(now); shoot();
    for (const k of spec.keys ?? []) { if (typeof k === 'number') { now += k; e.tick(now); } else if (typeof k === 'string') e.press(k); else e.act(k); shoot(); }
    const whole = shoot(), g = whole.cut(...spec.cut(whole)); g.tall = phone;
    let rows = $('.rows', el); if (!rows) { rows = document.createElement('div'); rows.className = 'rows'; rows.setAttribute('aria-hidden', 'true'); el.append(rows); }
    el.style.setProperty('--px', '12.5px'); el.style.setProperty('--ch', ch + 'px'); el.style.setProperty('--sy', phone ? 1.25 : 1);
    rows.innerHTML = g.rows(PALETTES[site.theme]).map(r => `<div>${r}</div>`).join('');
    el._f ??= []; Demo.portraits(el, g, { cw, ch, x: 12, y: 8 }, el._f, 9);
  }
  function begin() {
    const all = $$('[data-piece]'), go = () => all.forEach(draw); go(); site.on.theme.push(go);
    const seen = sized(go); all.forEach(e => seen.observe(e)); document.fonts?.ready.then(() => { all.forEach(e => { e._k = ''; }); go(); });
  }
  return { begin };
})();
