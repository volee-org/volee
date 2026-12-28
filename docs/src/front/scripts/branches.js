/* The branches of one mission, drawn for the width there is. The whole drawing is there in a
   pale line; as the page moves, the branches grow over it, the commits settle on them, the
   second agent delivers, and the person merges. */
import { $, $$, site, t } from './base.js';
import { PALETTES } from '../demo/grid.js';
import { Walk } from './walk.js';
export const Branches = (() => {
  const box = $('#branches'); if (!box) return { begin() {} }; let parts = [], now = 1;
  function draw() {
    const w = Math.floor(box.clientWidth); if (w < 200) return; const small = w < 480, P = PALETTES[site.theme], pale = [], out = [], when = x => .03 + .72 * (x - .1) / .76;
    const line = (d, c, a, b) => { if (a === undefined) return pale.push(`<path d="${d}" fill="none" stroke="#${c}" stroke-width="3"/>`); pale.push(`<path d="${d}" fill="none" stroke="#${P.dim}" stroke-width="1"/>`); out.push(`<path d="${d}" fill="none" stroke="#${c}" stroke-width="3" pathLength="1" stroke-dasharray="1 2" data-a="${a}" data-b="${b}"/>`); };
    const dot = (x, y, c, a, r = 5) => out.push(`<rect x="${x - r}" y="${y - r}" width="${2 * r}" height="${2 * r}" fill="#${c}"${a === undefined ? '' : ` data-a="${a}"`}/>`);
    const text = (x, y, s, c, a = 'start', b = '') => out.push(`<text x="${x}" y="${y}" fill="${c}" text-anchor="${a}"${b}>${s}</text>`), mono = ' class="m"';
    let top = 0;
    [['api', 'refunds-api', 'peach', 'refunds-tests'], ['web', 'refunds-web', 'yellow']].forEach(([repo, first, coat, second]) => {
      const x = q => Math.round(w * q), end = x(.86), own = top + 52, mission = top + (second ? 104 : 52), main = mission + 56, away = small ? .47 : .34;
      text(0, top + 18, repo, 'var(--ink)', 'start', ' class="r"');
      line(`M0 ${main}H${w}`, P.dim); line(`M${x(.1)} ${main}V${mission}H${end}`, P[coat], when(.1), when(.86)); line(`M${end} ${mission}V${main}`, P[coat], .82, .94);
      if (second) { line(`M${x(away)} ${mission}V${own}H${x(.66)}V${mission}`, P.sky, when(away), when(.66)); [.75, .25].map(q => away * q + .66 * (1 - q)).forEach(q => dot(x(q), own, P.sky, when(q) + .03)); text(x(away) + 8, own - 12, second, `#${P.sky}`, 'start', mono); text(x(.66) + 8, own + 5, t('delivers', 'livre'), 'var(--soft)'); }
      [.03, .1].forEach(q => dot(x(q), main, P.dim)); [.2, away, .5, .66, .77].forEach(q => dot(x(q), mission, P[coat], when(q) + .02)); dot(end, main, P.green, .94, 7);
      text(x(.1) + 8, mission - 12, first, `#${P[coat]}`, 'start', mono);
      text(x(.1) + 10, mission + 20, 'mission/refunds', 'var(--soft)', 'start', mono); text(0, main + 20, 'main', 'var(--soft)', 'start', mono);
      text(w, main + 22, t('you merge once', 'vous fusionnez une fois'), 'var(--ink)', 'end'); top = main + 36;
    });
    box.innerHTML = `<svg width="${w}" height="${top}" viewBox="0 0 ${w} ${top}" shape-rendering="crispEdges" aria-hidden="true">${pale.join('')}${out.join('')}</svg>`; parts = $$('[data-a]', box).map(e => ({ e, a: +e.dataset.a, b: e.dataset.b && +e.dataset.b, was: null })); at(now);
  }
  function at(p) { now = p; for (const o of parts) { const v = o.b ? (1 - Walk.clamp((p - o.a) / (o.b - o.a))).toFixed(3) : p >= o.a ? 'visible' : 'hidden'; if (v === o.was) continue; o.was = v; o.b ? o.e.setAttribute('stroke-dashoffset', v) : o.e.setAttribute('visibility', v); } }
  return { begin() { draw(); new ResizeObserver(draw).observe(box); site.on.theme.push(draw); Walk.add(box, at); } };
})();
/* The guards close one after the other, each beside its sentence. */
export const Guards = { begin() { const box = $('.checks'); Walk.add(box, p => { const all = $$('li', box); all.forEach((li, i) => { const q = Walk.clamp(p * all.length - i); li.style.setProperty('--shut', q.toFixed(2)); li.classList.toggle('is-open', q < 1); }); }, 60); } };
