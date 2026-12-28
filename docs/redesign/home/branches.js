/* The branches of one mission, drawn for the width there is. */
'use strict';
const Branches = (() => {
  const box = $('#branches'); if (!box) return { begin() {} };
  function draw() {
    const w = Math.floor(box.clientWidth); if (w < 200) return; const small = w < 480, H = 178, P = PALETTES[site.theme], out = [];
    const line = (d, c, n = 3) => out.push(`<path d="${d}" fill="none" stroke="#${c}" stroke-width="${n}"/>`), dot = (x, y, c, r = 5) => out.push(`<rect x="${x - r}" y="${y - r}" width="${2 * r}" height="${2 * r}" fill="#${c}"/>`);
    const text = (x, y, s, c, a = 'start', b = '') => out.push(`<text x="${x}" y="${y}" fill="${c}" text-anchor="${a}"${b}>${s}</text>`), mono = ' class="m"';
    [['api', 'refunds-api', [.40, .52], 'sky'], ['web', 'refunds-web', [.44], 'green']].forEach(([repo, worker, commits, coat], i) => {
      const y = i * H, main = y + 150, mission = y + 96, own = y + 48, x = q => Math.round(w * q), end = x(.86);
      text(0, y + 18, repo, 'var(--ink)', 'start', ' class="r"');
      line(`M0 ${main}H${w}`, P.dim); line(`M${x(.12)} ${main}V${mission}H${end}V${main}`, P.mauve); line(`M${x(.27)} ${mission}V${own}H${x(.66)}V${mission}`, P[coat]);
      [.04, .12].forEach(q => dot(x(q), main, P.dim)); dot(x(.27), mission, P.mauve); commits.forEach(q => dot(x(q), own, P[coat])); dot(x(.66), mission, P.mauve); dot(end, main, P.green, 7);
      text(x(.27) + 8, own - 12, worker, `#${P[coat]}`, 'start', mono); text(x(.12) + 8, mission + 20, 'mission/refunds', `#${P.mauve}`, 'start', mono); text(x(.12) + 14, main + 20, 'main', 'var(--soft)', 'start', mono);
      if (!i) text(x(.66) + 8, own + (small ? -12 : 6), t('delivers', 'livre'), 'var(--soft)'); text(small ? w : end, main + 22, t('you merge once', 'vous fusionnez une fois'), 'var(--ink)', small ? 'end' : 'middle');
    });
    box.innerHTML = `<svg width="${w}" height="${2 * H}" viewBox="0 0 ${w} ${2 * H}" shape-rendering="crispEdges" aria-hidden="true">${out.join('')}</svg>`;
  }
  return { begin() { draw(); new ResizeObserver(draw).observe(box); site.on.theme.push(draw); site.on.lang.push(draw); } };
})();
