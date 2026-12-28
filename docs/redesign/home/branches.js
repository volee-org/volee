/* The branches of one mission, drawn for the width there is. */
'use strict';
const Branches = (() => {
  const box = $('#branches'); if (!box) return { begin() {} };
  function draw() {
    const w = Math.floor(box.clientWidth); if (w < 200) return; const small = w < 480, P = PALETTES[site.theme], out = [];
    const line = (d, c, n = 3) => out.push(`<path d="${d}" fill="none" stroke="#${c}" stroke-width="${n}"/>`), dot = (x, y, c, r = 5) => out.push(`<rect x="${x - r}" y="${y - r}" width="${2 * r}" height="${2 * r}" fill="#${c}"/>`);
    const text = (x, y, s, c, a = 'start', b = '') => out.push(`<text x="${x}" y="${y}" fill="${c}" text-anchor="${a}"${b}>${s}</text>`), mono = ' class="m"';
    let top = 0;
    [['api', 'refunds-api', 'sky', 'refunds-tests'], ['web', 'refunds-web', 'green']].forEach(([repo, first, coat, second]) => {
      const x = q => Math.round(w * q), end = x(.86), own = top + 52, mission = top + (second ? 104 : 52), main = mission + 56, away = small ? .42 : .34;
      text(0, top + 18, repo, 'var(--ink)', 'start', ' class="r"');
      line(`M0 ${main}H${w}`, P.dim); line(`M${x(.1)} ${main}V${mission}H${end}V${main}`, P[coat]);
      if (second) { line(`M${x(away)} ${mission}V${own}H${x(.66)}V${mission}`, P.peach); [away + .08, .58].forEach(q => dot(x(q), own, P.peach)); text(x(away) + 8, own - 12, second, `#${P.peach}`, 'start', mono); text(x(.66) + 8, own + 5, t('delivers', 'livre'), 'var(--soft)'); }
      [.03, .1].forEach(q => dot(x(q), main, P.dim)); [.2, away, .5, .66, .77].forEach(q => dot(x(q), mission, P[coat])); dot(end, main, P.green, 7);
      text(x(.1) + 8, mission - 12, first, `#${P[coat]}`, 'start', mono);
      text(x(.1) + 10, mission + 20, 'mission/refunds', 'var(--soft)', 'start', mono); text(0, main + 20, 'main', 'var(--soft)', 'start', mono);
      text(w, main + 22, t('you merge once', 'vous fusionnez une fois'), 'var(--ink)', 'end'); top = main + 36;
    });
    box.innerHTML = `<svg width="${w}" height="${top}" viewBox="0 0 ${w} ${top}" shape-rendering="crispEdges" aria-hidden="true">${out.join('')}</svg>`;
  }
  return { begin() { draw(); new ResizeObserver(draw).observe(box); site.on.theme.push(draw); site.on.lang.push(draw); } };
})();
