/* Who does what: a person, a lead, a coordinator and two workers. The words are in the page;
   the birds and the lines are drawn around them. As the page moves, the request goes down,
   each bird wakes up when it reaches it, the two workers work, the news and the two results
   come up. Finished, the drawing says it all without moving. */
'use strict';
const Roles = (() => {
  const box = $('#who ul'); if (!box) return { begin() {} };
  const K = 2, num = s => parseInt(s, 16), { clamp } = Walk, SIZE = { lead: 1.25, refunds: 1.1, 'refunds-api': 1, 'refunds-web': 1 };
  const POSES = { sleep: { pose: 'sleep', eye: 'closed', led: LED.watch }, sit: { pose: 'sit', eye: 'open', led: LED.watch }, twig: { pose: 'sit', eye: 'open', twig: 1, led: LED.work }, peck: { pose: 'peck', eye: 'open', f: 1, led: LED.work }, done: { pose: 'proud', eye: 'happy', led: LED.done } };
  /* The state of each bird for a place in the story, from 0 to 1. */
  const woke = (id, p) => id === 'lead' ? p < .14 ? 'sleep' : 'sit' : id === 'refunds' ? p < .27 ? 'sleep' : 'sit' : p < .39 ? 'sleep' : p < .6 ? Math.floor(p * 50) % 2 ? 'peck' : 'twig' : 'done';
  const cells = [], seats = Object.fromEntries($$('[data-who]', box).map(e => [e.dataset.who, e])); let moving = [], now = 1;

  function person() {
    const g = new G(26, 30, 13, 27), skin = ramp(0xd39a74), hair = ramp(0x6b4a6e), coat = ramp(0x9a7be0);
    g.ell(0, -1, 9, 7.6, coat, { bias: .15 }); g.fill((x, y) => y > 0, -1); g.ell(0, -8, 2.4, 3, skin, { bias: -.2 }); g.ell(0, -17, 6.6, 6.4, hair, { bias: .2 }); g.ell(0, -14.4, 5, 5.4, skin, { bias: .2 }); g.ell(-1.4, -19.4, 5.6, 2.8, hair, { bias: .25 });
    for (const x of [-2.6, 1.6]) g.stamp(x, -15, ['k', 'k'], { k: INK }); g.stroke(-1.4, -11, 1.4, -11, skin[1]); g.outline(INK); return g;
  }
  function make(id, look) {
    const old = GRAIN; grain(K); const a = Demo.E.agent(id), cv = document.createElement('canvas'); cv.hidden = true; cv.setAttribute('aria-hidden', 'true');
    sprite(cv, id === 'you' ? person() : bird({ u: SIZE[id], c: num(PALETTES.dark[a.coat]), scarf: num(PALETTES.dark[a.scarf ?? a.coat]), role: a.role === 'lead' ? 'lead' : a.role === 'mission' ? 'coord' : 'worker', f: 0, twig: 0, d: id === 'refunds-web' ? -1 : 1, ...POSES[look] }), 2);
    grain(old); seats[id].append(cv); return cv;
  }
  const kept = {}, one = (id, look) => kept[`${id} ${look}`] ??= make(id, look);

  function draw() {
    const w = Math.floor(box.clientWidth); if (w < 200) return; const P = PALETTES[site.theme], b = box.getBoundingClientRect(), pale = [], out = [];
    const at = id => { const r = seats[id].getBoundingClientRect(), pair = id.startsWith('refunds-'), h = one(id, 'done').offsetHeight || 64; return pair ? { x: Math.round((r.left + r.right) / 2 - b.left), top: Math.round(r.top - b.top - 6 - h), low: Math.round(r.bottom - b.top) } : { top: Math.round(r.top - b.top), low: Math.round(r.bottom - b.top) }; };
    const you = at('you'), lead = at('lead'), co = at('refunds'), api = at('refunds-api'), web = at('refunds-web'), x = Math.round(parseFloat(getComputedStyle(one('lead', 'sit')).left) || w * .42), right = w - 8, left = 8, fork = co.low + 14;
    const line = (d, c, a, z) => { if (a === undefined) return pale.push(`<path d="${d}" fill="none" stroke="#${c}" stroke-width="2"/>`); pale.push(`<path d="${d}" fill="none" stroke="#${P.dim}" stroke-width="1"/>`); out.push(`<path d="${d}" fill="none" stroke="#${c}" stroke-width="3" pathLength="1" stroke-dasharray="1 2" data-a="${a}" data-b="${z}"/>`); };
    const word = (X, Y, s, c = 'var(--ink)', o = 'middle', k = '') => pale.push(`<text x="${X}" y="${Y}" fill="${c}" text-anchor="${o}"${k}>${s}</text>`), square = (X, Y, c, r, more) => out.push(`<rect x="${X - r}" y="${Y - r}" width="${2 * r}" height="${2 * r}" fill="#${c}" ${more}/>`);
    line(`M${x} ${you.low + 4}V${lead.top}`, P.lavender, .02, .14); line(`M${x} ${lead.low + 4}V${co.top}`, P.lavender, .16, .27); for (const s of [api, web]) line(`M${x} ${co.low + 4}V${fork}H${s.x}V${s.top}`, P.lavender, .29, .39);
    /* A permission goes past everybody; the two results come up on the other side. */
    const mid = api.top + 30, name = seats.refunds.querySelector('code').getBoundingClientRect(), from = Math.min(right - 6, Math.round(name.right - b.left) + 8), row = Math.round((name.top + name.bottom) / 2 - b.top);
    line(`M${api.x - 44} ${mid}H${left}V8H${x - 6}V${you.top - 2}`, P.red); pale.push(`<circle cx="${left}" cy="${Math.round((lead.top + lead.low) / 2)}" r="6" fill="#${P.red}"/>`);
    line(`M${from} ${row}H${right}V8H${x + 6}V${you.top - 2}`, P.green, .82, 1);
    const gap = (a, z) => Math.round((a.low + z.top) / 2) + 2; [['api', gap(you, lead), .97], ['web', gap(lead, co), .91]].forEach(([s, y, a]) => { square(right, y, P.green, 6, `data-a="${a}"`); word(right - 14, y + 5, s, 'var(--ink)', 'end', ' class="m"'); });
    word(x - 14, gap(you, lead) + 5, 1); word(x - 14, gap(lead, co) + 5, 2); word(Math.round((api.x + web.x) / 2), mid + 5, 3); word(x + 14, gap(lead, co) + 5, 4); word(right - 14, 24, 5, 'var(--ink)', 'end');
    /* The news, one small square for each: from the workers, then from the coordinator. */
    for (const s of [api, web]) square(0, 0, P.green, 5, `data-way="${[s.x, s.top, s.x, fork, x, fork, x, co.low + 4]}" data-a=".6" data-b=".71"`); square(0, 0, P.green, 5, `data-way="${[x, co.top, x, lead.low + 4]}" data-a=".73" data-b=".81"`);
    box.querySelector('svg')?.remove(); box.insertAdjacentHTML('afterbegin', `<svg width="${w}" height="${box.offsetHeight}" shape-rendering="crispEdges" aria-hidden="true">${pale.join('')}${out.join('')}</svg>`);
    moving = $$('svg [data-a]', box).map(e => ({ e, a: +e.dataset.a, b: +e.dataset.b, way: e.dataset.way?.split(',').map(Number), was: null })); act(now);
  }
  const along = (W, q) => { const S = []; let all = 0; for (let i = 2; i < W.length; i += 2) { const l = Math.hypot(W[i] - W[i - 2], W[i + 1] - W[i - 1]); S.push(l); all += l; } let d = q * all, i = 0; while (i < S.length - 1 && d > S[i]) d -= S[i++]; const k = S[i] ? d / S[i] : 0, j = i * 2; return [W[j] + (W[j + 2] - W[j]) * k, W[j + 1] + (W[j + 3] - W[j + 1]) * k]; };
  function act(p) {
    now = p; for (const id of Object.keys(SIZE)) { const s = seats[id], cv = one(id, woke(id, p)); if (s._on !== cv) { if (s._on) s._on.hidden = true; cv.hidden = false; s._on = cv; } }
    for (const o of moving) {
      const q = clamp((p - o.a) / (o.b - o.a)), v = o.way ? p > o.a && p < o.b ? `translate(${along(o.way, q).map(Math.round)})` : '' : o.b ? (1 - q).toFixed(3) : p >= o.a ? 'visible' : 'hidden'; if (v === o.was) continue; o.was = v;
      if (o.way) { o.e.setAttribute('visibility', v ? 'visible' : 'hidden'); if (v) o.e.setAttribute('transform', v); } else o.e.setAttribute(o.b ? 'stroke-dashoffset' : 'visibility', v);
    }
  }
  return { act, begin() {
    one('you').hidden = false; act(1); draw(); new ResizeObserver(draw).observe(box); site.on.theme.push(draw); site.on.lang.push(draw); document.fonts?.ready.then(draw); Walk.add(box, act);
    /* The other postures, one at a time while the page rests. */
    const left = Object.keys(SIZE).flatMap(id => ['sleep', ...id.startsWith('refunds-') ? ['twig', 'peck'] : []].map(l => [id, l])), rest = window.requestIdleCallback ?? (f => setTimeout(f, 60)), work = () => { if (!left.length) return; one(...left.shift()); rest(work); }; setTimeout(work, 900);
  } };
})();
