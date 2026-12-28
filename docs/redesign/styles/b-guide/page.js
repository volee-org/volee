'use strict';
Object.assign(FR, {
  h1: 'Lisez vos agents d’un coup d’œil', sameh: 'Là où vous les verrez',
  samep: 'Dans votre terminal, chaque agent a une carte. Rouge vous attend, vert a un travail à lire ; les autres avancent sans vous.',
  termalt: 'Dessin de volee dans un terminal : la liste des agents à gauche, leur arbre à droite, et la question de timetable.',
  tabs: 'Les six oiseaux du guide', askl: 'La question de timetable',
  k1: 'vous attend', k2: 'travaille', k3: 'a fini', k4: 'se repose', k5: 'mène une mission', k6: 'dirige',
});
grain(2);
let T = 0, kind = 'wait', answer = 0, turn = 0;
// p: the point of the bird a note speaks of, in pixels of the drawing from its feet; at: where the note stands (part of the plate)
const N = (p, at, en, fr) => ({ p, at, en, fr });
const TWIG = N([13, -14], [.60, .15], ['A twig in the beak', 'One more commit.'], ['Une brindille au bec', 'Un commit de plus.']), NEST = N([21, -1], [.60, .85], ['The nest', 'It grows with the work.'], ['Le nid', 'Il grandit avec le travail.']);
const GUIDE = {
  wait: { b: { name: 'timetable', c: M.blue, state: 'wait', off: 7, nest: 6 }, title: ['It waits for you', 'Il vous attend'],
    notes: [N([9, -26], [.75, .115], ['A question', 'It wrote to you.'], ['Une question', 'Il vous a écrit.']), N([8, -12], [.62, .77], ['Beating wings', 'You see it from the corner of your eye.'], ['Il bat des ailes', 'On le voit du coin de l’œil.']), N([-9, -3], [.04, .85], ['Red feathers', 'Only a bird that waits is red.'], ['Des plumes rouges', 'Seul un oiseau qui attend est rouge.'])],
    means: ['Its agent stopped at a choice that is yours. Answer here: it goes on by itself.', 'Son agent s’est arrêté devant un choix qui vous revient. Répondez ici : il repart seul.'], card: ['red', '◉ 4 min', 'red'] },
  work: { b: { name: 'search', c: M.yellow, state: 'work', off: 0, nest: 9 }, title: ['It works', 'Il travaille'],
    notes: [TWIG, N([-4, -10], [.03, .24], ['Its own colour', 'Kept for as long as it lives.'], ['Sa couleur', 'La sienne, du début à la fin.']), NEST],
    means: ['Nothing to do. You can read what it changes, or leave it alone.', 'Rien à faire. Vous pouvez lire ce qu’il change, ou le laisser tranquille.'], card: ['yellow', '● 6 min', 'dim'], lines: [['change src/search/ports.ts'], ['+57 -3', 'green'], ['▁▂▅▃▂▁▃▂▅▇▅▂▁▃▅', 'blue']] },
  done: { b: { name: 'tickets', c: M.green, state: 'done', off: 22, nest: 18 }, title: ['It has finished', 'Il a fini'],
    notes: [N([0, -5], [.03, .87], ['Chest out', 'It is proud of it.'], ['Il bombe le torse', 'Il en est fier.']), N([21, -9], [.72, .36], ['An egg', 'The work, to read.'], ['Un œuf', 'Le travail, à lire.']), N([21, -1], [.60, .85], ['A full nest', 'Every commit is in.'], ['Un nid plein', 'Tous les commits y sont.'])],
    means: ['Read the summary and the changes, ask for a fix, or merge. When you merge, the egg opens.', 'Lisez le résumé et les changements, demandez une correction, ou fusionnez. À la fusion, l’œuf éclot.'], card: ['green', '✓ to read', 'green'], lines: [[['Tickets kept without network', 'Les billets sans réseau']], ['+96 -4', 'green'], ['Low risk', 'dim']] },
  sleep: { b: { name: 'map', c: M.sapphire, state: 'sleep', off: 17, nest: 14 }, title: ['It rests', 'Il se repose'],
    notes: [N([5, -10], [.60, .22], ['Eyes closed', 'It has nothing to do.'], ['Les yeux fermés', 'Il n’a rien à faire.']), N([-4, -7], [.03, .26], ['Grey feathers', 'Out of the way, not gone.'], ['Des plumes grises', 'À l’écart, pas parti.'])],
    means: ['Its session is still there. Write to it and it wakes up.', 'Sa session est toujours là. Écrivez-lui, il se réveille.'], card: ['sky', '○ rests', 'dim'], lines: [[['The map is ready.', 'La carte est prête.']], ['+31 -2', 'green']] },
  coord: { b: { name: 'crossings', c: M.pink, scarf: M.sky, role: 'coord', state: 'watch', off: 11 }, title: ['It runs a mission', 'Il mène une mission'],
    notes: [N([9, -7], [.68, .60], ['A scarf', 'In the colour of the mission.'], ['Une écharpe', 'De la couleur de la mission.']), N([-4, -9], [.03, .24], ['A step above', 'It hands out the work and reads it back.'], ['Un cran au-dessus', 'Il répartit le travail et le relit.'])],
    means: ['A mission is one goal shared by several agents. Talk to this one; it talks to the others.', 'Une mission, c’est un but et plusieurs agents. Parlez à celui-ci, il parle aux autres.'], card: ['pink', '● 41 min', 'dim'], lines: [[['Ferry times on every phone', 'Les horaires sur mobile']], [['waits for timetable', 'attend timetable'], 'dim'], ['+280 -16', 'green']] },
  lead: { b: { name: 'captain', c: M.mauve, role: 'lead', state: 'watch', off: 3 }, title: ['It leads', 'Il dirige'],
    notes: [N([4, -27], [.68, .16], ['A crest', 'Only the lead has one.'], ['Une huppe', 'Seul le lead en a une.']), N([-5, -10], [.03, .28], ['The largest bird', 'At the top of the tree.'], ['Le plus grand', 'En haut de l’arbre.'])],
    means: ['One session you talk to, that starts the others. It never gives a permission in your place.', 'Une session à qui vous parlez, et qui lance les autres. Elle ne donne jamais une permission à votre place.'], card: ['mauve', '● 24 min', 'dim'], lines: [[['hands out the crossings', 'répartit les traversées']], ['1 mission  4 agents', 'dim']] },
};
const pick = v => Array.isArray(v) ? t(v[0], v[1]) : v;
// once answered, timetable is a bird that works, in its own colour
const entry = k => k === 'wait' && answer ? { ...GUIDE.wait, b: { ...GUIDE.wait.b, state: 'work', nest: 9, joy: turn }, title: ['It goes back to work', 'Il se remet au travail'], notes: [TWIG, N([-4, -10], [.03, .24], ['Blue again', 'The red goes with your answer.'], ['Bleu à nouveau', 'Le rouge part avec votre réponse.']), NEST], means: ['Your answer went to its agent. You did not have to look for it.', 'Votre réponse est partie à son agent. Vous n’avez pas eu à le chercher.'], card: ['blue', '● works', 'dim'], lines: [[answer === 1 ? ['In UTC, as you said.', 'En heure universelle.'] : ['In local time, as you said.', 'En heure locale.']], ['+184 -12', 'green']] } : GUIDE[k];

// ------------------------------------------------------------------ the plate
function put(cv, w, h, cell, list) { // list of [sprite, x, y] in pixels of the drawing
  const K = 2, W = Math.ceil(w / cell) * K, H = Math.ceil(h / cell) * K, im = new ImageData(W, H);
  for (const [g, x, y] of list) { const X0 = Math.round(x * K) - g.ax, Y0 = Math.round(y * K) - g.ay; for (let j = 0, k = 0; j < g.h; j++) for (let i = 0; i < g.w; i++, k++) { const c = g.px[k], X = X0 + i, Y = Y0 + j; if (c >= 0 && X >= 0 && Y >= 0 && X < W && Y < H) { const q = (Y * W + X) * 4; im.data[q] = c >> 16; im.data[q + 1] = c >> 8 & 255; im.data[q + 2] = c & 255; im.data[q + 3] = 255; } } }
  if (cv.width !== W || cv.height !== H) { cv.width = W; cv.height = H; cv.style.width = W * cell / K + 'px'; cv.style.height = H * cell / K + 'px'; } cv.getContext('2d').putImageData(im, 0, 0);
}
// small stamps: the question mark and the z, made of plain pixels
const stamp = (rows, map) => { const g = { w: rows[0].length * 2, h: rows.length * 2, ax: rows[0].length, ay: rows.length * 2, px: null }; g.px = new Int32Array(g.w * g.h).fill(-1); rows.forEach((r, j) => [...r].forEach((c, i) => { if (map[c] !== undefined) for (const [a, b] of [[0, 0], [1, 0], [0, 1], [1, 1]]) g.px[(j * 2 + b) * g.w + i * 2 + a] = map[c]; })); return g; };
const MARK = stamp(['.rrrrrrr.', 'rrwwwwwrr', 'rrrrrrwwr', 'rrrrwwwrr', 'rrrrrrrrr', 'rrrrwwrrr', '.rrrrrrr.', '....rr...'], { r: 0xc92c4f, w: 0xffffff });
const ZED = { dark: stamp(['####', '..#.', '.#..', '####'], { '#': 0xbfe3f5 }), light: stamp(['####', '..#.', '.#..', '####'], { '#': 0x2f6d94 }) };
// `cell`: css pixels for one pixel of the drawing, chosen for each size of the page
function place() { const r = $('#specimen').getBoundingClientRect(), small = r.width < 380, n = !!entry(kind).b.nest && kind !== 'wait' || !!answer && kind === 'wait', U = zoom(), big = kind !== 'lead' && kind !== 'wait', cell = small ? (n ? 6 : 7) : U >= 1.5 ? (n ? 13 : big ? 16 : 15) : U > 1 ? (n ? 11 : big ? 14 : 12) : n ? 9 : big ? 11 : 10; return { r, cell, nested: n, x: r.width / cell * (n ? .37 : kind === 'wait' ? .47 : .49), y: r.height / cell * (small ? .66 : .74) }; }
function drawBig() {
  const e = entry(kind), { r, cell, x, y, nested } = place(); if (!r.width) return;
  const b = { role: 'worker', d: 1, u: e.b.role === 'lead' ? 1.5 : 1.3, ...e.b }, { sprite: g, dy } = look(b, T), L = [];
  if (nested) { if (b.state === 'done') L.push([egg(1.4, b.c), x + 21, y - 4]); L.push([nest(1.1, b.nest, b.off + 3), x + 21, y + 1]); }
  L.push([g, x, y + dy]);
  if (b.state === 'wait') L.push([MARK, x + 4, y - 22]);
  if (b.state === 'sleep') { const q = still() ? 14 : T % 30; if (q < 24) L.push([ZED[site.theme], x + 14 + q / 8, y - 17 - (q >> 2)]); }
  put($('#big'), r.width, r.height, cell, L);
}
const PHONE = { done: { 1: .22 }, sleep: { 0: .06 }, lead: { 0: .03 } }; // on a phone these notes sit higher, clear of the bird
function drawNotes() {
  const e = entry(kind), { r, cell, x, y } = place(), W = r.width, H = r.height, list = kind === 'wait' && !answer && W < 380 ? e.notes.slice(1) : e.notes; let d = ''; // on a phone the raised wing needs the place of the first note
  $('#notes').innerHTML = list.map((n, i) => { const [a, b] = t(n.en, n.fr); return `<li style="left:${Math.round(n.at[0] * W)}px;top:${Math.round((W < 380 && PHONE[kind]?.[i] || n.at[1]) * H)}px"><b>${a}</b>${b}</li>`; }).join('');
  $$('#notes li').forEach((li, i) => {
    if (li.offsetLeft + li.offsetWidth > W - 6) li.style.left = W - 6 - li.offsetWidth + 'px';
    if (li.offsetTop + li.offsetHeight > H - 6) li.style.top = H - 6 - li.offsetHeight + 'px';
    const n = list[i], px = Math.round((x + n.p[0]) * cell), py = Math.round((y + n.p[1]) * cell), l = li.offsetLeft, u = li.offsetTop, w = li.offsetWidth, h = li.offsetHeight;
    // an elbow: from the nearest side of the note to the point it speaks of
    if (px < l || px > l + w) { const sx = px < l ? l - 2 : l + w + 2, sy = u + 13 * zoom(); d += `<path d="M${sx} ${sy}H${px}V${py}"/>`; } else { const sy = py < u ? u - 2 : u + h + 2; d += `<path d="M${px} ${sy}V${py}"/>`; }
    d += `<rect x="${px - 4}" y="${py - 4}" width="8" height="8"/>`;
  });
  $('#leads').innerHTML = d;
}
function drawPlate() {
  const e = entry(kind), q = kind === 'wait', [nk, state, k] = e.card;
  $('#title').textContent = pick(e.title); $('#means').textContent = pick(e.means); $('#ask').hidden = !q;
  const lines = e.lines || [[['How should I store', 'Je range les horaires'], 'b'], [['the ferry times?', 'des ferries comment ?'], 'b']];
  drawCard($('#card'), e.b.name, nk, state, k, lines.map(([l, c]) => [pick(l), c])); $('#card').setAttribute('aria-label', t('The card of this agent in volee', 'La carte de cet agent dans volee'));
  $('#plate').setAttribute('aria-labelledby', 'k-' + kind);
  for (const b of $$('[data-kind]')) { const on = b.dataset.kind === kind; b.setAttribute('aria-selected', on); b.tabIndex = on ? 0 : -1; }
  drawNotes(); drawBig();
}

// ------------------------------------------------------------------ the wire
const SKY = { dark: { pole: [0x0b222c, 0x2c5a6b, 0x42788c], line: 0x7fb0c4, far: [0x173b4b, 0x1c4657], sky: 0x12313f }, light: { pole: [0x4a3328, 0x7a5640, 0xa57a58], line: 0x2c4c62, far: [0xb5dbc3, 0x8fc6a3], sky: 0xd5ebf7 } };
function spots() { const r = $('.wire').getBoundingClientRect(), two = r.width <= 760; return Object.keys(GUIDE).map((k, i) => { const col = two ? i % 3 : i, n = two ? 3 : 6, row = two ? i / 3 | 0 : 0, pad = two ? 0 : Math.max(0, (r.width - 1312 * zoom()) / 2 + 40), w = (r.width - 2 * pad) / n; return { k, x: pad + w * (col + .5), y: (two ? 102 : 113 * zoom()) + row * 192, two }; }); }
function drawWire() {
  const r = $('.wire').getBoundingClientRect(); if (!r.width) return;
  const Z = zoom(), cell = Z > 1 ? 4 : 3, big = Math.max(1, Z * 3 / cell), K = 2, W = Math.ceil(r.width / cell) * K, H = Math.ceil(r.height / cell) * K, C = SKY[site.theme], im = new ImageData(W, H), S = spots();
  const F = (X, Y, c) => { X |= 0; Y |= 0; if (X < 0 || Y < 0 || X >= W || Y >= H) return; const q = (Y * W + X) * 4; im.data[q] = c >> 16; im.data[q + 1] = c >> 8 & 255; im.data[q + 2] = c & 255; im.data[q + 3] = 255; };
  // two rows of hedges, then the poles and their wires
  [[.80, 3, .05, 0], [.90, 2.4, .08, 1]].forEach(([b, a, f, i]) => { for (let X = 0; X < W; X++) { const y = H * b + Math.sin(X / K * f + i * 3) * a * K + Math.sin(X / K * f * 2.9) * a * .5 * K - hash((X / 3 | 0) + i * 99) * 3 * K; for (let Y = Math.max(0, y); Y < H; Y++) F(X, Y, C.far[i]); } });
  const on = S.find(s => s.k === kind), hw = (on.two ? r.width / 3 : 168 * Z) / 2, top = on.y - (on.two ? 98 : 109 * Z), bh = on.two ? 174 : 196 * Z; // the plate behind the chosen bird
  for (let Y = top / cell * K; Y < (top + bh) / cell * K; Y++) for (let X = (on.x - hw) / cell * K; X < (on.x + hw) / cell * K; X++) F(X, Y, site.theme === 'light' ? 0xffffff : 0x1a4355);
  const ys = [...new Set(S.map(s => s.y))], sag = X => Math.abs(Math.sin(X / W * Math.PI * 2)) * 4;
  const poles = on.two ? [.008, .992] : [.004, .5, .996]; for (const px of poles) for (let Y = 6; Y < H; Y++) for (let i = -3; i <= 3; i++) F(px * W + i, Y, C.pole[i < -1 ? 2 : i < 2 ? 1 : 0]);
  for (const y of ys) { for (const px of poles) for (let i = -16; i <= 16; i++) for (let j = 0; j < 4; j++) F(px * W + i, y / cell * K - 1 + j, C.pole[j ? 1 : 2]); for (let X = 0; X < W; X++) for (const [o, h] of [[0, 2], [-34, 1]]) for (let j = 0; j < h; j++) F(X, y / cell * K + o + sag(X) * (o ? 1.4 : 1) + j, C.line); }
  const blit = (g, x, y) => { const X0 = Math.round(x * K) - g.ax, Y0 = Math.round(y * K) - g.ay; for (let j = 0, k = 0; j < g.h; j++) for (let i = 0; i < g.w; i++, k++) if (g.px[k] >= 0) F(X0 + i, Y0 + j, g.px[k]); };
  for (const s of S) { const e = entry(s.k), b = { role: 'worker', d: 1, u: big * (e.b.role === 'lead' ? 1.35 : e.b.role === 'coord' ? 1.1 : 1), ...e.b }, { sprite: g, dy } = look(b, T), x = s.x / cell, y = s.y / cell + sag(s.x / cell * K) / K; blit(g, x, y + dy); if (b.state === 'wait') blit(MARK, x + 14, y - 22); }
  const cv = $('#wire'); if (cv.width !== W || cv.height !== H) { cv.width = W; cv.height = H; cv.style.width = W * cell / K + 'px'; cv.style.height = H * cell / K + 'px'; } cv.getContext('2d').putImageData(im, 0, 0);
}
function setTabs() { for (const s of spots()) { const b = $('#k-' + s.k); b.style.left = s.x + 'px'; b.style.top = s.y - (s.two ? 98 : 109 * zoom()) + 'px'; b.style.height = (s.two ? 174 : 196 * zoom()) + 'px'; } }

// ------------------------------------------------------------------ what the person does
function choose(k, focus) { kind = k; drawPlate(); drawWire(); if (focus) $('#k-' + k).focus(); }
function words() {
  $('#reply').textContent = answer === 2 ? t('“Local time, then. I will handle the day the clock changes.”', '« Heure locale, alors. Je m’occupe du jour où l’heure change. »') : t('“UTC it is. I carry on.”', '« Va pour l’heure universelle. Je continue. »');
  $('#k-wait span').innerHTML = answer ? t('works again', 'retravaille') : t('waits for you', 'vous attend'); drawTerminal($('#term'), answer); drawPlate();
}
function give(n) { if (answer) return; answer = n; turn = T + 34; $('#open').hidden = true; $('#closed').hidden = false; $('#ask').classList.add('calm'); words(); drawWire(); $('#again').focus({ preventScroll: true }); say('timetable: ' + $('#reply').textContent); }
function again() { answer = 0; $('#open').hidden = false; $('#closed').hidden = true; $('#ask').classList.remove('calm'); kind = 'wait'; words(); drawWire(); $('.answer').focus({ preventScroll: true }); }
for (const b of $$('[data-answer]')) b.addEventListener('click', () => give(+b.dataset.answer));
$('#again').addEventListener('click', again);
$('#ask').addEventListener('keydown', e => { if (!answer && !e.metaKey && !e.ctrlKey && !e.altKey && (e.key === '1' || e.key === '2')) { e.preventDefault(); give(+e.key); } });
$('#demo').addEventListener('click', () => { again(); $('#plate').scrollIntoView({ block: 'nearest', behavior: still() ? 'auto' : 'smooth' }); });
$('#kinds').addEventListener('click', e => { const b = e.target.closest('[data-kind]'); if (b) choose(b.dataset.kind); });
$('#kinds').addEventListener('keydown', e => { const l = Object.keys(GUIDE), i = l.indexOf(kind), n = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: l.length - 1 }[e.key]; if (n === undefined) return; e.preventDefault(); choose(l[(n + l.length) % l.length], true); });
site.on.lang.push(words); site.on.theme.push(() => { drawPlate(); drawWire(); }); site.on.tick.push(f => { if (!f) T++; drawBig(); drawWire(); });
start(); setTabs();
new ResizeObserver(() => { setTabs(); drawPlate(); drawWire(); drawTerminal($('#term'), answer); }).observe(document.body);
document.fonts.ready.then(drawNotes);
grain(3); sprite($('#noteb'), bird({ u: 1, c: M.blue, pose: 'sit', eye: 'open', f: 0, twig: 0, led: LED.watch, role: 'worker', d: 1 }), 3); grain(2);
