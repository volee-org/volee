/* The drawing of the tree, and nothing else. It gets the agents, and gives back
   cards and links, as volee 0.34.0 draws them: the lead on top, a trunk under it,
   the missions on both sides, the workers under their mission, then who has no
   lead and who is on its own. Another drawing can take its place without touching
   the windows, the keys or the guide: it must offer `rows`, `step` and `draw`. */
import { WORDS } from './words.js';
import { fill, fit, len } from './grid.js';
export const Tree = (() => {
  const W = WORDS, SPIN = '⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏';
  const age = m => m < 1 ? '<1 min' : m < 60 ? `${Math.floor(m)} min` : `${Math.floor(m / 60)} h`;
  const tone = s => ({ permission: 'red', question: 'red', finished: 'green', result: 'green', merged: 'green', working: 'blue' })[s] ?? 'dim';
  const waits = a => a.status === 'permission' || a.status === 'question';
  const name = a => a.title ?? a.id;
  const kids = (all, a) => all.filter(k => k.parent === a.id).sort((x, y) => (x.role === 'mission' ? 0 : 1) - (y.role === 'mission' ? 0 : 1) || (x.one ? 1 : 0) - (y.one ? 1 : 0) || name(x).localeCompare(name(y)));
  const changes = a => a.add || a.del ? `+${a.add} −${a.del}${a.ahead ? ` ↑${a.ahead}` : ''}` : '';
  const failed = a => (a.drones ?? []).filter(d => d[5]);
  /* Everybody, as an outline: the order of the list. */
  function rows(all, selected) {
    const out = [];
    const walk = (a, depth) => { out.push({ a, depth }); kids(all, a).forEach(x => walk(x, depth + 1)); };
    let top = all.find(x => x.id === selected) ?? all[0]; while (top.parent) top = all.find(x => x.id === top.parent);
    (kids(all, top).length ? [top] : all.filter(x => !x.parent && !kids(all, x).length && x.role === top.role).sort((x, y) => name(x).localeCompare(name(y)))).forEach(r => walk(r, 0));
    return out;
  }

  /* Where each card is, in a room `w` cells wide. Two columns on both sides of the trunk. */
  function plan(all, w) {
    const lead = all.find(a => a.role === 'lead'), col = Math.min(52, Math.floor((w - 8) / 2)), tier = col >= 40 ? 2 : col >= 28 ? 1 : 0;
    const ox = Math.max(1, Math.floor((w - 2 * col - 5) / 2)), trunk = ox + col + 2, rx = trunk + 3, mh = tier === 2 ? 5 : 4, lw = Math.min(64, w - 2), nodes = [], heads = [];
    nodes.push({ a: lead, x: Math.max(1, trunk - Math.floor(lw / 2)), y: 0, w: lw, h: 5, kind: 'lead' });
    let yl = 6, yr = 6; const under = kids(all, lead);
    for (const m of under.filter(m => !kids(all, m).length)) { nodes.push({ a: m, x: ox, y: yl, w: col, h: mh, kind: 'mission', side: 'L', link: 1 }); yl += mh + 1; }
    for (const m of under.filter(m => kids(all, m).length)) {
      nodes.push({ a: m, x: rx, y: yr, w: col, h: mh, kind: 'mission', side: 'R', link: 1 }); yr += mh;
      for (const k of kids(all, m)) { const lost = failed(k).length, h = tier === 2 && k.note ? 5 : 4; nodes.push({ a: k, x: rx + 2, y: yr, w: col - 2, h, kind: 'worker', side: 'R', up: m.id, lost }); yr += h + lost; }
      yr += 1;
    }
    const alone = all.filter(a => !a.parent && a.role === 'mission').sort((x, y) => name(x).localeCompare(name(y))), own = all.filter(a => a.role === 'own').sort((x, y) => name(x).localeCompare(name(y)));
    if (alone.length) { yl += 1; heads.push({ x: ox, y: yl, w: col, s: W.tree.noLead }); yl += 1; for (const m of alone) { nodes.push({ a: m, x: ox, y: yl, w: col, h: mh, kind: 'mission', side: 'L' }); yl += mh + 1; } }
    if (own.length) { yr += 1; heads.push({ x: rx, y: yr, w: col - 2, s: W.tree.own }); yr += 1; for (const o of own) { nodes.push({ a: o, x: rx, y: yr, w: col - 2, h: mh, kind: 'own', side: 'R' }); yr += mh; } }
    return { nodes, heads, trunk, rx, tier, w, h: Math.max(yl, yr) };
  }
  /* Up and down stay in a column, left and right change it, and a worker has its mission on its left. */
  function step(all, selected, way) {
    const p = plan(all, 114), me = p.nodes.find(n => n.a.id === selected), L = p.nodes.filter(n => n.side === 'L'), R = p.nodes.filter(n => n.side === 'R'); if (!me) return null;
    const near = list => list.reduce((best, n) => !best || Math.abs(n.y - me.y) < Math.abs(best.y - me.y) ? n : best, null), tops = R.filter(n => n.kind !== 'worker');
    let to; if (me.kind === 'lead') to = way === 'left' ? L[0] : way === 'up' ? null : R[0] ?? L[0];
    else { const mine = me.side === 'L' ? L : R, i = mine.indexOf(me);
      to = way === 'up' ? (i ? mine[i - 1] : p.nodes[0]) : way === 'down' ? mine[i + 1] : way === 'left' ? (me.kind === 'worker' ? p.nodes.find(n => n.a.id === me.up) : me.side === 'R' ? near(L) : null) : me.side === 'L' ? near(tops) : R.find(n => n.up === me.a.id); }
    return to?.a.id;
  }

  /* The small bird before the first line: its coat, its eye, its beak. */
  function bird(g, x, y, a, kind) {
    if (kind === 'lead' || kind === 'own') g.put(x, y, '█', a.coat); else g.put(x, y, '▄', a.scarf ?? a.coat, { g: a.coat });
    g.put(x + 1, y, '•', 'base', { g: a.coat, b: 1 }); g.put(x + 2, y, '▸', 'yellow');
  }
  function card(g, n, m, p, ox, oy) {
    const { a, w, h, kind } = n, x = ox + n.x, y = oy + n.y, on = a.id === m.selected, lit = m.lit === a.id, call = waits(a), W1 = w - 4, T = W.tree, tier = p.tier;
    const done = ['finished', 'result', 'merged'].includes(a.status), frame = call ? 'red' : lit ? tone(a.status) : on ? 'lavender' : kind === 'lead' ? 'nest-mauve' : done ? 'green' : kind === 'own' ? 'nest-' + a.coat : 'faint';
    g.box(x, y, w, h, kind === 'lead' ? 'window' : on || call && kind === 'worker' && on ? 'heavy' : kind === 'own' ? 'dash' : kind === 'mission' ? 'square' : 'plain', frame);
    /* the border: who it is on the left, how it is on the right */
    const mark = a.status === 'working' && m.moves ? SPIN[m.beat % 10] : W.glyph[a.status], shown = a.status === 'merged' || a.status === 'result' ? 'finished' : a.status;
    const state = tier === 0 && kind !== 'lead' ? mark : tier === 2 && a.status !== 'result' && a.status !== 'merged' || kind === 'lead' ? `${mark} ${W.status[shown]} · ${age(a.min)}` : `${mark} ${W.status[shown]}`;
    const runs = tier === 2 && a.drones ? `▷${a.drones.filter(d => !d[5]).length} ` : '', right = len(runs) + len(state) + 2, rxx = x + w - 2 - right;
    g.put(rxx, y, ' ' + runs, 'blue'); g.put(rxx + 1 + len(runs), y, state + ' ', kind === 'own' && !call ? 'dim' : tone(a.status), { b: kind !== 'own' || call });
    const label = kind === 'lead' ? T.LEAD : kind === 'mission' ? tier === 2 ? T.MISSION : '▣ ' : '', room = rxx - x - 5 - len(label);
    let i = g.put(x + 2, y, ' ' + label, 'mauve', { b: 1 }); i = g.put(i, y, fit(name(a), Math.max(3, room)), kind === 'lead' ? 'mauve' : a.coat, { b: 1 }); g.put(i, y, ' ');
    /* inside */
    const lines = [], ctx = `${a.ctx}%`, delta = () => { const s = []; if (a.status === 'merged') return [[fill(T.merged, { tip: a.tip }), 'text']]; if (a.add || a.del) s.push([`+${a.add}`, 'green'], [` −${a.del}`, 'maroon']); if (a.ahead) s.push([` ↑${a.ahead}`, 'text']); return s; };
    const first = kind === 'lead' ? [a.doing, 'text'] : kind === 'mission' ? [a.task, 'text'] : kind === 'own' ? a.ask ? [a.ask.ask ?? a.doing, 'text'] : [a.branch, 'dim'] : [a.doing || a.task, 'text'];
    lines.push({ bird: tier > 0 || kind !== 'worker' && kind !== 'own', parts: [first] });
    if (kind === 'lead') { const k = kids(m.agents, a); lines.push({ parts: [[fill(T.lead, { m: k.length, w: k.reduce((s, c) => s + kids(m.agents, c).length, 0) }), 'text']], right: ctx }, { parts: [[a.note ?? a.repo, 'text']] }); }
    else if (kind === 'mission' && kids(m.agents, a).length) { const k = kids(m.agents, a), n1 = k.filter(waits).length, n2 = k.filter(c => c.status === 'working').length; lines.push({ parts: [[a.doing, 'dim']] }, { parts: [[[n1 && fill(T.nWaits, { n: n1 }), n2 && fill(T.nWork, { n: n2 })].filter(Boolean).join(' · '), 'text']], right: ctx }); }
    else if (kind === 'mission') { const d = delta(); lines.push({ parts: d.length ? d : [[a.progress ?? '', 'text']], right: ctx }, { parts: [[d.length && a.progress ? a.progress : a.repo, 'text']] }); }
    else if (kind === 'own') { if (a.ask) lines.push({ parts: [[a.task, 'text']] }, { parts: [[a.branch, 'text']] }); else { const nb = tier === 2 ? 12 : 8, f = Math.round(a.ctx / 100 * nb); lines.push({ parts: [[`ctx ${'▰'.repeat(f)}${'▱'.repeat(nb - f)} ${ctx}`, 'dim']] }, { parts: [[a.model, 'dim']] }); } }
    else { if (a.opinion && h > 4) lines.push({ parts: delta(), right: ctx }, { parts: [[`◐ ${a.opinion.about}`, 'yellow']] }); else lines.push({ parts: delta(), right: ctx }, { parts: [[a.note ?? '', 'text']] }); }
    lines.slice(0, h - 2).forEach((l, j) => {
      let at = x + 2, end = x + 2 + W1; const yy = y + 1 + j; if (l.right && W1 > 14) { end -= len(l.right) + 1; g.put(end + 1, yy, l.right, 'dim'); }
      if (l.bird) { bird(g, at, yy, a, kind); at += 4; } for (const [s, c] of l.parts) at = g.put(at, yy, s ?? '', c, { w: Math.max(0, end - at) });
    });
    g.hit(x, y, w, h, { pick: a.id });
    if (on) { const t = [T.card.zoom, ...(call ? [T.card.answer, T.card.open, T.card.settings] : [T.card.settings, a.status === 'finished' || a.status === 'result' ? T.card.result : T.card.detail, T.card.open])]; while (t.length > 1 && len(t.join(' · ')) + 2 > w - 4) t.pop(); const s = ` ${t.join(' · ')} `; if (len(s) <= w - 4) { g.put(x + 2, y + h - 1, s, 'lavender'); let at = x + 3; for (const one of t) { const key = one.split(' ')[0]; if ('Mo↵'.includes(key)) g.hit(at, y + h - 1, len(one), 1, { key }); at += len(one) + 3; } } }
    failed(a).forEach((d, j) => { const yy = y + h + j, s = tier === 2 ? W.tree.failed : W.tree.failedShort; g.put(x + 2, yy, '✗', 'red'); g.put(x + 4, yy, d[3], 'red', { w: Math.max(0, w - 6 - len(s)) }); g.put(x + w - len(s), yy, s, 'red'); });
  }

  function cards(g, r, m, p) {
    const on = p.nodes.find(n => n.a.id === m.selected), ox = r.x; let oy = r.y; if (p.h > r.h && on) oy = r.y - Math.min(Math.max(0, on.y + on.h + (on.lost ?? 0) + 1 - r.h), p.h - r.h);
    const seen = y => y >= r.y && y < r.y + r.h, dot = (x, y, c, f = 'faint') => seen(y) && g.set(x, y, c, f); g.clip = [r.y, r.y + r.h];
    /* the trunk, and a link from it to each mission of the lead */
    const linked = p.nodes.filter(n => n.link), tx = ox + p.trunk; if (linked.length) { const low = Math.max(...linked.map(n => n.y + 1)); for (let y = 5; y <= low; y++) dot(tx, oy + y, '┃'); if (m.moves) dot(tx, oy + 5 + Math.floor(m.beat / 3) % (low - 4), '•', 'blue'); }
    for (const n of linked) { const y = oy + n.y + 1, from = n.side === 'L' ? ox + n.x + n.w : tx + 1, to = n.side === 'L' ? tx : ox + n.x; for (let x = from; x < to; x++) dot(x, y, '┈', n.a.coat); }
    /* the workers hang from a thin line under their mission */
    for (const n of p.nodes.filter(n => n.kind === 'mission' && n.side === 'R')) { const k = p.nodes.filter(c => c.up === n.a.id); if (!k.length) continue; const x = ox + n.x; for (let y = n.y + n.h; y <= k.at(-1).y + 1; y++) dot(x, oy + y, '┊'); k.forEach(c => { dot(x, oy + c.y + 1, '•', tone(c.a.status)); dot(x + 1, oy + c.y + 1, '┈', c.a.coat); }); }
    for (const hd of p.heads) if (seen(oy + hd.y)) { const e = g.put(ox + hd.x, oy + hd.y, hd.s, 'dim', { w: hd.w }); for (let x = e + 1; x < ox + hd.x + hd.w; x++) g.set(x, oy + hd.y, '─', 'faint'); }
    for (const n of p.nodes) if (oy + n.y + n.h + (n.lost ?? 0) > r.y && oy + n.y < r.y + r.h) card(g, n, m, p, ox, oy);
    g.clip = null;
    /* What is not whole on the screen is counted on the border. */
    const above = p.nodes.filter(n => oy + n.y < r.y), below = p.nodes.filter(n => oy + n.y + n.h > r.y + r.h), hid = below.filter(n => waits(n.a)).length;
    if (above.length) { const s = ` ${fill(W.tree.above, { n: above.length })} `; if (r.x + r.w - 1 - len(s) >= (m.free ?? 0)) g.put(r.x + r.w - 1 - len(s), r.y - 1, s, 'lavender', { b: 1 }); }
    if (below.length) g.put(r.x + 1, r.y + r.h, ` ${fill(W.tree.below, { n: below.length })}${hid ? fill(W.tree.waits, { n: hid }) : ''} `, hid ? 'red' : 'lavender', { b: 1 });
    return oy + p.h;
  }

  /* The list on a phone: two lines for a finger, a blank one between. Ours. */
  function narrow(g, r, m) {
    const list = m.agents.map(a => ({ a, depth: 0 }));
    const at = list.findIndex(x => x.a.id === m.selected), show = Math.max(1, Math.floor(r.h / 3)), skip = Math.min(Math.max(0, at - Math.floor(show / 2)), Math.max(0, list.length - show));
    list.slice(skip, skip + show).forEach(({ a, depth }, i) => {
      const y = r.y + i * 3, x = r.x + 1 + depth * 2, on = a.id === m.selected, lead = a.role === 'lead' || a.role === 'mission'; if (on) { g.ground(r.x, y, r.w, 2, 'high'); g.put(r.x, y, '▌', 'lavender'); g.put(r.x, y + 1, '▌', 'lavender'); }
      g.put(x + 1, y, a.role === 'lead' ? '◆' : lead ? '▣' : '●', lead ? 'mauve' : tone(a.status));
      const w = `${a.status === 'working' && m.moves ? SPIN[m.beat % 10] : W.glyph[a.status]} ${W.status[a.status]}`, rx = r.x + r.w - len(w) - 1;
      g.put(x + 3, y, name(a), on ? 'lavender' : 'text', { b: 1, w: rx - x - 5 }); if (a.opinion) g.put(rx - 2, y, '◐', 'yellow'); g.put(rx, y, w, tone(a.status));
      g.put(x + 3, y + 1, [a.repo, changes(a), a.next, a.doing].filter(Boolean).join(' · '), 'dim', { w: r.x + r.w - x - 4 }); g.hit(r.x, y, r.w, 3, { pick: a.id });
    });
    const more = list.length - skip - show; if (more > 0) g.put(r.x + r.w - 9, r.y + r.h - 1, `▾ ${more} more`, 'lavender');
    return r.y + r.h;
  }

  /* Draws in `r`; says the first free line. `m.flat`: the list, on a narrow screen. */
  function draw(g, r, m) { return m.flat ? { end: narrow(g, r, m) } : { end: cards(g, r, m, plan(m.agents, r.w)) }; }
  return { rows, step, draw, plan, kids, age, tone, waits, name, changes, SPIN };
})();
