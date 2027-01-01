/* The drawing of the tree, and nothing else. It gets the agents, and gives back
   cards and links. Another drawing can take its place without touching the
   windows, the keys or the guide: it must offer `rows`, `step` and `draw`. */
import { WORDS } from './words.js';
import { fill, len } from './grid.js';
export const Tree = (() => {
  const W = WORDS, SPIN = '⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏', GAP = 2, LINK = 3;
  const SIZE = { lead: [44, 6], mission: [32, 5], one: [30, 10], worker: [25, 9] };
  /* The activity of the last minutes, on the card of who works. */
  const PULSE = { 'refunds-web': '▂▃▃▅▃▂▃▃▅▅▃▃▂▃', 'refunds-api': '▂▃▃▂▃▅▃▃', 'search-spike': '▂▃▅▃▃▂▃▃▃', 'docs-fix': '▃▂▃▃' };
  const age = m => m < 1 ? '<1 min' : m < 60 ? `${Math.floor(m)} min` : `${Math.floor(m / 60)} h`;
  const tone = s => ({ permission: 'red', question: 'red', finished: 'green', result: 'green', working: 'blue' })[s] ?? 'dim';
  const waits = a => a.status === 'permission' || a.status === 'question';
  const name = a => a.title ?? a.id;
  const kids = (all, a) => all.filter(k => k.parent === a.id).sort((x, y) => (x.role === 'mission' ? 0 : 1) - (y.role === 'mission' ? 0 : 1) || (x.one ? 1 : 0) - (y.one ? 1 : 0) || name(x).localeCompare(name(y)));
  const changes = a => a.add || a.del ? `+${a.add} −${a.del}${a.ahead ? ` ↑${a.ahead}` : ''}` : '';
  /* The tree of the selection; sessions with nobody above them stand side by side. */
  function roots(all, selected) {
    let a = all.find(x => x.id === selected) ?? all[0];
    while (a.parent) a = all.find(x => x.id === a.parent);
    if (kids(all, a).length) return [a];
    return all.filter(x => !x.parent && !kids(all, x).length && x.role === a.role).sort((x, y) => name(x).localeCompare(name(y)));
  }
  function rows(all, selected) {
    const out = [];
    const walk = (a, depth, own, under) => {
      out.push({ a, depth, links: own });
      const d = a.drones ?? [], k = kids(all, a), n = d.length + k.length;
      d.forEach((x, i) => out.push({ drone: x, of: a, depth: depth + 1, links: under + (i + 1 === n ? '╰─ ' : '├─ ') }));
      k.forEach((x, i) => { const last = d.length + i + 1 === n; walk(x, depth + 1, under + (last ? '╰─ ' : '├─ '), under + (last ? '   ' : '│  ')); });
    };
    roots(all, selected).forEach(r => walk(r, 0, '', ''));
    return out;
  }
  /* Along the links with cards, line by line with the outline. */
  function step(all, selected, key, cards) {
    const r = rows(all, selected).filter(x => x.a), at = r.findIndex(x => x.a.id === selected), me = r[at];
    if (!cards) return (key === 'up' ? r[at - 1] : key === 'down' ? r[at + 1] : key === 'left' ? all.find(x => x.id === me.a.parent) && { a: all.find(x => x.id === me.a.parent) } : r.slice(at + 1).find(x => x.a.parent === me.a.id))?.a.id;
    const same = x => x.depth === me.depth;
    if (key === 'up') return me.a.parent;
    if (key === 'down') return r.slice(at + 1).find(x => x.a.parent === me.a.id)?.a.id;
    return (key === 'left' ? r.slice(0, at).reverse().find(same) : r.slice(at + 1).find(same))?.a.id;
  }

  const sizeOf = a => SIZE[a.role === 'lead' ? 'lead' : a.role === 'mission' ? a.one ? 'one' : 'mission' : 'worker'];
  function plan(all, selected) {
    const nodes = [];
    const place = (a, x, y) => {
      const [w, h] = sizeOf(a), k = kids(all, a), top = y + h + (a.drones?.length ?? 0), below = y + h + LINK;
      let at = x, span = 0; const under = k.map((c, i) => { const n = place(c, at + (i ? GAP : 0), below); at = n.x0 + n.span; return n; });
      if (k.length) span = at - x;
      const node = { a, w, h, y, x0: x, span: Math.max(w, span), kids: under };
      if (span && span < w) under.forEach(n => shift(n, Math.floor((w - span) / 2)));
      node.x = x + Math.floor((node.span - w) / 2);
      node.end = Math.max(top, ...under.map(n => n.end)); nodes.push(node); return node;
    };
    const shift = (n, by) => { n.x += by; n.x0 += by; n.kids.forEach(k => shift(k, by)); };
    let x = 0; const tops = roots(all, selected).map((r, i) => { const n = place(r, x + (i ? GAP : 0), 0); x = n.x0 + n.span; return n; });
    return { nodes, tops, w: x, h: Math.max(...tops.map(n => n.end)) };
  }

  function card(g, x, y, n, m) {
    const { a, w, h } = n, on = a.id === m.selected, lit = m.lit === a.id, call = waits(a), W1 = w - 4;
    const frame = lit ? tone(a.status) : call ? 'red' : on ? 'lavender' : a.status === 'finished' || a.status === 'result' ? 'green' : 'faint';
    const title = a.role === 'lead' ? `${name(a)} · ${a.model}` : a.role === 'mission' && !a.one ? `${name(a)} · ${a.model}` : name(a);
    g.box(x, y, w, h, on || lit ? 'heavy' : 'plain', frame, title, [on ? 'lavender' : call ? 'red' : 'mauve']);
    const mark = a.status === 'working' && m.moves ? SPIN[m.beat % 10] : W.glyph[a.status];
    const lines = [[`${mark} ${W.status[a.status]} · ${age(a.min)}`, tone(a.status)]];
    if (a.opinion) lines.push([`◐ ${a.opinion.about}`, 'yellow']);
    const ctx = big => { const n = big ? 12 : 8, f = Math.round(a.ctx / 100 * n); return [`ctx ${'▰'.repeat(f)}${'▱'.repeat(n - f)} ${a.ctx}%`, 'dim']; };
    if (a.role === 'lead') { const k = kids(m.agents, a), one = k.reduce((s, c) => s + kids(m.agents, c).length, 0); lines.push([fill(W.tree.lead, { m: k.length, w: one }), 'text'], ctx(1), [a.repo, 'dim']); }
    else if (a.role === 'mission' && !a.one) lines.push([a.repo, 'text'], ctx(1));
    else {
      if (a.one) lines.push([a.about, 'text']);
      lines.push([a.branch, 'text'], [a.model, 'dim'], a.status === 'working' ? [PULSE[a.id] ?? '', 'blue', 1] : ['', 'text'], ctx(0));
      if (a.status === 'merged') lines.push([fill(W.tree.merged, { tip: a.tip }), 'text']); else if (changes(a)) lines.push([changes(a), 'text']);
      if (a.next) lines.push([a.next, 'dim']);
      if (a.doing) lines.push([a.doing, 'dim']);
    }
    lines.slice(0, h - 2).forEach(([s, c, right], i) => g.put(right ? x + 2 + Math.max(0, W1 - len(s)) : x + 2, y + 1 + i, s, c, { w: W1 }));
    g.hit(x, y, w, h, { pick: a.id });
    if (on) { const C = W.tree.card, t = [C.zoom, call ? C.answer : a.status === 'finished' ? C.read : a.status === 'result' ? C.result : C.detail]; const s = ` ${t.join(' · ')} `; if (len(s) <= w - 4) { g.put(x + 2, y + h - 1, s, 'lavender'); g.hit(x + 2 + s.indexOf(t[1]), y + h - 1, len(t[1]), 1, { key: t[1].split(' ')[0] }); } }
    (a.drones ?? []).forEach((d, i) => { const [still, turn, , what, min, failed] = d, yy = y + h + i; g.put(x + 2, yy, '╰─', 'faint'); const c = failed ? 'red' : 'blue'; g.put(x + 4, yy, m.moves && (Math.floor(m.beat / 4) + i) % 2 ? turn : still, c); g.put(x + 6, yy, what, 'dim', { w: 10 }); g.put(x + 17, yy, `${failed ? '✗' : m.moves ? SPIN[(m.beat + i) % 10] : '●'} ${age(min)}`, c); });
  }

  function cards(g, r, m, p) {
    const ox = r.x + Math.max(1, Math.floor((r.w - p.w) / 2)), on = p.nodes.find(n => n.a.id === m.selected);
    let oy = r.y; if (p.h > r.h && on) oy = r.y - Math.min(Math.max(0, on.end - r.h), p.h - r.h);
    const seen = y => y >= r.y && y < r.y + r.h; g.clip = [r.y, r.y + r.h];
    for (const n of p.nodes) if (n.kids.length) {
      const cx = ox + n.x + Math.floor(n.w / 2), y = oy + n.y + n.h, xs = n.kids.map(k => ox + k.x + Math.floor(k.w / 2));
      const lo = Math.min(cx, ...xs), hi = Math.max(cx, ...xs), bar = y + 1;
      const dot = (x, y, c, f = 'faint') => seen(y) && g.set(x, y, c, f);
      dot(cx, y, '┊'); for (let x = lo; x <= hi; x++) dot(x, bar, '┈'); xs.concat(cx).forEach(x => dot(x, bar, '•')); xs.forEach(x => dot(x, y + 2, '┊'));
      if (m.moves) n.kids.forEach((k, i) => { if (k.a.status !== 'working') return; const path = [[cx, y]]; const d = Math.sign(xs[i] - cx); for (let x = cx; x !== xs[i] + d || !d; x += d) { path.push([x, bar]); if (!d) break; } path.push([xs[i], y + 2]); path.forEach(([x, yy], j) => { if ((((j - Math.floor(m.beat / 2)) % 6) + 6) % 6 === 0) dot(x, yy, '•', 'blue'); }); });
    }
    for (const n of p.nodes) if (oy + n.y + n.h + (n.a.drones?.length ?? 0) > r.y && oy + n.y < r.y + r.h) card(g, ox + n.x, oy + n.y, n, m);
    g.clip = null;
    /* What is not whole on the screen is counted on the border. */
    const above = p.nodes.filter(n => oy + n.y < r.y), below = p.nodes.filter(n => oy + n.y + n.h + (n.a.drones?.length ?? 0) > r.y + r.h), hid = below.filter(n => waits(n.a)).length;
    if (above.length) { const s = ` ${fill(W.tree.above, { n: above.length })} `; if (r.x + r.w - 1 - len(s) >= (m.free ?? 0)) g.put(r.x + r.w - 1 - len(s), r.y - 1, s, 'lavender', { b: 1 }); }
    if (below.length) g.put(r.x + 1, r.y + r.h, ` ${fill(W.tree.below, { n: below.length })}${hid ? fill(W.tree.waits, { n: hid }) : ''} `, hid ? 'red' : 'lavender', { b: 1 });
    return oy + p.h;
  }

  function outline(g, r, m) {
    const list = rows(m.agents, m.selected), at = list.findIndex(x => x.a?.id === m.selected), show = r.h - 1, skip = Math.max(0, at + 1 - show), roomy = r.w >= 66, right = roomy ? 33 : 21, col = r.x + r.w - right, nameW = r.w - right - 4 - (roomy ? 0 : 1);
    list.slice(skip, skip + show).forEach((row, i) => {
      const y = r.y + 1 + i, x = g.put(r.x + 3, y, row.links, 'faint', { w: nameW }), room = r.x + 3 + nameW - x;
      if (row.a) {
        const a = row.a, on = a.id === m.selected;
        if (on) g.put(r.x + 1, y, '▸', 'lavender', { b: 1 });
        const lead = a.role === 'lead' || a.role === 'mission';
        g.put(x, y, lead ? '◆' : a.status === 'working' && m.moves ? SPIN[m.beat % 10] : '●', lead ? 'mauve' : tone(a.status));
        g.put(x + 2, y, name(a), on ? 'lavender' : 'text', { b: on, w: room - 2 });
        let c = col; if (roomy) { g.put(c, y, W.role[a.role], 'dim', { w: 11 }); c += 12; }
        if (a.opinion) g.put(c - 1, y, '◐', 'yellow');
        g.put(c, y, `${a.status === 'working' && m.moves ? SPIN[m.beat % 10] : W.glyph[a.status]} ${W.status[a.status]}`, tone(a.status), { w: 15 });
        g.put(r.x + r.w - 5, y, `${a.ctx}%`.padStart(4), 'dim'); g.hit(r.x, y, r.w, 1, { pick: a.id });
      } else {
        const [still, , kind, what, min, failed] = row.drone, c = failed ? 'red' : 'blue';
        g.put(x, y, still, c); g.put(x + 2, y, kind ? `${kind}: ${what}` : what, 'dim', { w: r.x + r.w - x - 13 }); g.put(r.x + r.w - 10, y, `${failed ? '✗' : m.moves ? SPIN[(m.beat + i) % 10] : '●'} ${age(min)}`, c);
      }
    });
    return r.y + 1 + Math.min(show, list.length);
  }

  /* Under 80 columns: two lines for a finger, a blank one between. Ours. */
  function narrow(g, r, m) {
    const list = [...m.agents.filter(a => !a.parent && a.role === 'lead').flatMap(a => rows(m.agents, a.id)), ...m.agents.filter(a => !a.parent && a.role !== 'lead').map(a => ({ a, depth: 0 }))].filter(x => x.a);
    const at = list.findIndex(x => x.a.id === m.selected), show = Math.max(1, Math.floor(r.h / 3)), skip = Math.min(Math.max(0, at - Math.floor(show / 2)), Math.max(0, list.length - show));
    list.slice(skip, skip + show).forEach(({ a, depth }, i) => {
      const y = r.y + i * 3, x = r.x + 1 + depth * 2, on = a.id === m.selected; if (on) { g.ground(r.x, y, r.w, 2, 'high'); g.put(r.x, y, '▌', 'lavender'); g.put(r.x, y + 1, '▌', 'lavender'); }
      g.put(x + 1, y, a.role === 'lead' || a.role === 'mission' ? '◆' : '●', a.role === 'lead' || a.role === 'mission' ? 'mauve' : tone(a.status));
      const w = `${a.status === 'working' && m.moves ? SPIN[m.beat % 10] : W.glyph[a.status]} ${W.status[a.status]}`, rx = r.x + r.w - len(w) - 1;
      g.put(x + 3, y, name(a), on ? 'lavender' : 'text', { b: 1, w: rx - x - 5 }); if (a.opinion) g.put(rx - 2, y, '◐', 'yellow'); g.put(rx, y, w, tone(a.status));
      g.put(x + 3, y + 1, [a.repo, changes(a), a.next, a.doing].filter(Boolean).join(' · '), 'dim', { w: r.x + r.w - x - 4 }); g.hit(r.x, y, r.w, 3, { pick: a.id });
    });
    const more = list.length - skip - show; if (more > 0) g.put(r.x + r.w - 9, r.y + r.h - 1, `▾ ${more} more`, 'lavender');
    return r.y + r.h;
  }

  /* Draws in `r`; says how it drew, and the first free line. */
  function draw(g, r, m) {
    if (m.narrow) return { cards: false, end: narrow(g, r, m) };
    if (r.w >= 98) { const p = plan(m.agents, m.selected); if (p.w <= r.w - 2) return { cards: true, end: cards(g, r, m, p) }; }
    return { cards: false, end: outline(g, r, m) };
  }
  return { rows, step, draw, kids, age, tone, waits, name, changes, SPIN };
})();
