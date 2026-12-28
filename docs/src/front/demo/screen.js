/* The screen: the header, the rail, the panel, the windows. The tree is drawn by
   tree.js. `Screen.draw(engine, w, h, look)` gives back a Grid. */
import { Grid, fill, fit, len, wrap } from './grid.js';
import { READ_MS, UNDO_MS } from './engine.js';
import { SHADES } from './shades.js';
import { TALK, TEAM, WORDS } from './words.js';
import { Tree } from './tree.js';
export const Screen = (() => {
  const W = WORDS, B = W.box, { age, tone, waits, name, changes, kids, SPIN } = Tree;
  let E, G, V; // the engine, the grid, and how to show: { beat, moves, coat }
  const colour = a => a.coat, mark = a => a.status === 'working' && V.moves ? SPIN[V.beat % 10] : W.glyph[a.status];
  const calls = a => waits(a) || kids(E.agents, a).some(calls);
  const role = a => a.mission ? fill(B.of, { role: W.role[a.role], mission: a.mission }) : `${W.role[a.role]} · ${a.repo}`;
  const n1 = (list, one, many) => fill(list === 1 ? one : many, { n: list });

  function header(narrow) {
    const items = E.items(), ask = items.filter(i => i.group === 'ask'), op = items.filter(i => i.group === 'opinion'), read = items.filter(i => i.group === 'read'), H = W.head;
    G.put(0, 0, H.badge, 'base', { b: 1, g: 'lavender' }); let x = 9;
    const head = ask.length ? narrow ? fill(H.few, { n: ask.length }) : n1(ask.length, H.one, H.many) : narrow ? '✓' : H.nobody, x0 = x;
    x = G.put(x, 0, head, ask.length ? 'red' : 'green', { b: 1 }); if (ask.length) G.hit(x0, 0, x - x0, 1, { line: ask[0].line }); x += 2;
    const right = []; if (op.length) right.push([narrow ? `◐ ${op.length}` : G.w >= 150 ? `◐ ${op.map(o => name(o.a)).join(', ')}: ${H.yours}` : n1(op.length, H.opinion1, H.opinions), 'yellow', op[0]]);
    if (read.length) right.push([narrow ? `✓ ${read.length}` : fill(H.read, { n: read.length }), 'green', read[0]]);
    if (G.w >= 118) right.push([`${fill(H.work, { n: E.agents.filter(a => a.status === 'working').length })} · ${fill(H.missions, { n: E.agents.filter(a => a.role === 'mission').length })}`, 'dim']);
    let rx = G.w - right.reduce((s, r) => s + len(r[0]) + 3, -2); const stop = rx - 2;
    if (!narrow) for (const i of ask) { const since = G.w >= 118 ? ` ${age(i.min)}` : ''; if (x + len(name(i.a)) + len(since) > stop) break; const at = x; x = G.put(x, 0, name(i.a), colour(i.a), { b: 1 }); x = G.put(x, 0, since, 'dim'); G.hit(at, 0, x - at, 1, { line: i.line }); x += 3; }
    for (const [s, c, i] of right) { G.put(rx, 0, s, c, { b: c !== 'dim' }); if (i) G.hit(rx, 0, len(s), 1, { line: i.line }); rx += len(s) + 3; }
    G.put(1, 1, G.w < 84 ? H.demoShort : H.demo, 'yellow', { b: 1 });
    const g = E.given.findLast(g => !g.sent); if (g && E.win !== 'messages') { const s = fill(W.foot.leaves, { name: g.name, s: Math.ceil((g.leaves - E.now) / 1000) }), at = Math.max(0, G.w - len(s) - 12); G.put(at, 1, ' ' + s + '  ', 'peach', { b: 1 }); G.keys(at + len(s) + 3, 1, W.foot.undo, 9, 1); }
  }

  function rail(x, y, w, h) {
    const r = G.box(x, y, w, h, 'plain', 'faint', W.rail.title, ['mauve']); G.put(x + 2, y + h - 1, W.rail.keys, 'dim'); G.hit(x + 2, y + h - 1, 8, 1, { key: '?' });
    const all = [...E.agents].sort((a, b) => name(a).localeCompare(name(b))); let j = r.y;
    for (const [key, of] of [['LEADS', all.filter(a => a.role === 'lead')], ['MISSIONS', all.filter(a => a.role === 'mission')], ['OWN', all.filter(a => a.role === 'own')]]) {
      if (j > r.y) j++; const e = G.put(r.x + 1, j, `▾ ${W.rail[key]}`, 'mauve', { b: 1 }); for (let i = e + 1; i < r.x + r.w - 1; i++) G.set(i, j, '─', 'faint'); j++;
      for (const a of of) {
        if (j >= r.y + r.h) return; const on = a.id === E.selected, lead = a.role !== 'own', end = r.x + r.w;
        if (on) G.put(r.x, j, '▸', 'lavender', { b: 1 }); G.put(r.x + 3, j, lead ? '◆' : mark(a), lead ? 'mauve' : tone(a.status));
        let room = end - 3; if (a.next) { room -= len(a.next); G.put(room, j, a.next, 'dim'); } if (a.opinion || kids(E.agents, a).some(k => k.opinion)) { room -= 2; G.put(room, j, '◐', 'yellow'); }
        G.put(r.x + 5, j, name(a), on ? 'lavender' : 'text', { b: on, w: room - r.x - 6 });
        const call = calls(a); G.put(end - 2, j, call ? '◉' : a.status === 'working' ? mark(a) : '○', call ? 'red' : tone(a.status)); G.hit(r.x, j, r.w, 1, { pick: a.id }); j++;
      }
    }
  }

  function panel(x, y, w, h) {
    const a = E.me, call = waits(a), r = G.box(x, y, w, h, 'plain', call ? 'red' : 'faint', name(a), [call ? 'red' : 'mauve']); let j = r.y; const w1 = r.w - 2, F = W.facts;
    const line = (s, c) => { for (const l of wrap(s, w1)) if (j < r.y + r.h) G.put(r.x + 1, j++, l, c); };
    line(`${mark(a)} ${W.status[a.status]}${a.status === 'working' ? ` · ${age(a.min)}` : ''}`, tone(a.status));
    if (a.status === 'finished') line(E.files(a), 'green');
    if (a.ask?.command) { line(`Bash  ${a.ask.command}`, 'text'); line(a.ask.why, 'dim'); } else if (a.ask) line(a.ask.ask, 'text'); else if (a.status === 'merged') { /* the card says it all */ } else if (a.doing) line(a.doing, 'dim'); else if (a.about) line(fill(W.panel.did, { about: a.about }), 'dim');
    if (a.opinion) line(`◐ ${a.opinion.about}`, 'yellow');
    for (const [k, v] of [[F.repo, a.repo], [F.branch, a.role === 'mission' && !a.one ? '' : a.branch], [F.changes, a.status === 'merged' ? W.panel.merged : changes(a)], [F.mission, a.mission ?? (a.role === 'mission' ? name(a) : '')], [F.role, W.role[a.role]], [F.model, a.model], [F.ctx, `${a.ctx}%`], [F.where, F.terminal]]) if (v && j < r.y + r.h) { G.put(r.x + 1, j, k, 'text'); G.put(r.x + 10, j++, v, 'text', { w: w1 - 9 }); }
    const keys = [call || a.opinion ? W.panel.answer : ['finished', 'result'].includes(a.status) ? W.panel.read : '', W.panel.open, TEAM.diff[a.id] && a.status !== 'merged' ? W.panel.diff : call ? '' : W.panel.detail].filter(Boolean).join('  '); edge(x + 1, y + h - 1, keys, w - 2, 2);
  }
  /* Keys written on a border. */
  const edge = (x, y, keys, room, gap = 3) => { const e = G.keys(x + 1, y, keys, room - 2, 1, { gap }); G.set(x, y, ' '); G.set(e, y, ' '); for (let i = x; i < e; i++) if ('═─━'.includes(G.cells[y * G.w + i].c)) G.set(i, y, ' '); };

  const FILTERS = { all: () => true, waits: a => waits(a), work: a => a.status === 'working', read: a => ['finished', 'result'].includes(a.status), opinion: a => !!a.opinion };
  function main(x, y, w, h, narrow) {
    G.box(x, y, w, h, 'heavy', 'lavender'); let i = x + 1; const end = x + w - 2;
    const chip = (s, on, c, act, key) => { if (i + len(s) + 2 > end) return; G.put(i, y, ` ${s} `, on ? 'base' : c, { b: on || key, g: on ? 'lavender' : 0 }); G.hit(i, y, len(s) + 2, 1, act); i += len(s) + 2; };
    chip(W.view.tree, E.shape === 'tree', 'dim', { shape: 'tree' }); chip(W.view.list, E.shape === 'list', 'dim', { shape: 'list' });
    if (!narrow) { chip('v', 0, 'lavender', { key: 'v' }, 1); i += 1; for (const [k, f] of Object.entries(FILTERS)) { const n = E.agents.filter(f).length; if (k === 'opinion' && !n) continue; chip(`${W.view[k]} ${n}`, E.filter === k, { waits: 'red', work: 'blue', read: 'green', opinion: 'yellow' }[k] ?? 'dim', { filter: k }); } for (const k of ['repo', 'mission']) if (i + len(W.view[k]) + 6 <= end) chip(W.view[k], 0, 'dim', { key: '/' }); chip('/', 0, 'lavender', { key: '/' }, 1); }
    const r = { x: x + 1, y: y + 1, w: w - 2, h: h - 2 }, agents = E.agents.filter(FILTERS[E.filter]); E.order = null; E.narrow = narrow;
    if (!agents.length) { W.view.none.forEach((s, j) => G.put(r.x + 3, r.y + 1 + j, s, 'dim')); return; }
    const m = { agents: E.agents, selected: E.selected, beat: V.beat, moves: V.moves, lit: E.lit?.id, narrow, free: i };
    if (E.shape === 'list' || E.filter !== 'all') { if (!agents.includes(E.me)) E.selected = agents[0].id; if (narrow) { const flat = agents.map(a => ({ ...a, parent: null, role: a.role === 'lead' ? 'mission' : a.role })); E.order = agents.map(a => a.id); Tree.draw(G, r, { ...m, agents: flat, selected: E.selected }); } else list(r, agents); return; }
    const out = Tree.draw(G, r, m); E.cards = out.cards; if (!out.cards) E.order = narrow ? narrowOrder() : Tree.rows(E.agents, E.selected).filter(l => l.a).map(l => l.a.id);
    if (!narrow && out.end <= r.y + r.h - 3) { G.put(r.x + 2, r.y + r.h - 3, W.tree.notes[0], 'dim', { w: r.w - 4 }); if (E.agent('docs-fix').status === 'finished') G.put(r.x + 2, r.y + r.h - 2, W.tree.notes[1], 'dim', { w: r.w - 4 }); }
  }
  const narrowOrder = () => { const lead = E.agents.filter(a => a.role === 'lead'); return [...lead.flatMap(a => Tree.rows(E.agents, a.id).filter(l => l.a).map(l => l.a.id)), ...E.agents.filter(a => !a.parent && a.role !== 'lead').map(a => a.id)]; };

  function list(r, agents) {
    const L = W.list, wide = r.w >= 130, cols = wide ? [['NAME', 28], ['ROLE', 11], ['STATE', 13], ['SINCE', 8], ['REPOSITORY', 16], ['BRANCH', 20], ['CTX', 6], ['CHANGES', 14]] : r.w >= 84 ? [['NAME', 24], ['STATE', 13], ['SINCE', 8], ['REPOSITORY', 16], ...(r.w >= 98 ? [['MODEL', 11]] : []), ['CTX', 6], ['CHANGES', 14]] : r.w >= 76 ? [['NAME', 18], ['STATE', 13], ['SINCE', 8], ['REPOSITORY', 11], ['CTX', 6], ['CHANGES', 14]] : [['NAME', 18], ['STATE', 11], ['SINCE', 7], ['REPOSITORY', 9], ['CTX', 5], ['CHANGES', 14]];
    let x = r.x + 6; for (const [k, w] of cols) { G.put(x, r.y, k === 'REPOSITORY' && w < 10 ? 'REPO' : L[k], 'mauve', { b: 1 }); x += w; }
    const rows = [], own = agents.filter(a => a.role === 'own').sort((a, b) => waits(b) - waits(a)); if (own.length) { rows.push({ head: W.rail.OWN }); own.forEach(a => rows.push({ a, d: 1 })); }
    const walk = (a, d) => { if (agents.includes(a)) rows.push({ a, d, fold: kids(E.agents, a).length > 0 }); kids(E.agents, a).forEach(k => walk(k, d + 1)); }; E.agents.filter(a => a.role === 'lead').forEach(a => walk(a, 0)); E.agents.filter(a => !a.parent && a.role === 'mission').forEach(a => walk(a, 1));
    E.order = rows.filter(q => q.a).map(q => q.a.id);
    rows.slice(0, r.h - 2).forEach((q, i) => {
      const y = r.y + 2 + i; if (q.head) return G.put(r.x + 2, y, `▾ ${q.head}`, 'mauve', { b: 1 });
      const a = q.a, on = a.id === E.selected, lead = a.role === 'lead' || a.role === 'mission'; if (on) G.put(r.x, y, '▸', 'lavender', { b: 1 });
      let x = r.x + 2 + q.d * 2; if (q.fold) G.put(x, y, '▾', 'mauve'); G.put(x + 2, y, lead ? '◆' : mark(a), lead ? 'mauve' : tone(a.status)); G.put(x + 4, y, name(a), on ? 'lavender' : 'text', { b: on, w: cols[0][1] - q.d * 2 - 1 });
      x = r.x + 6 + cols[0][1]; const v = { ROLE: [W.role[a.role], 'dim'], STATE: [W.status[a.status], tone(a.status)], SINCE: [age(a.min), 'dim'], REPOSITORY: [a.repo.split(',')[0], 'text'], BRANCH: [a.branch, 'dim'], MODEL: [a.model, 'dim'], CTX: [`${a.ctx}%`, 'dim'], CHANGES: [changes(a), 'text'] };
      for (const [k, w] of cols.slice(1)) { G.put(x, y, v[k][0], v[k][1], { w: w - 1 }); x += w; } if (a.opinion) G.put(r.x + 3 + cols[0][1], y, '◐', 'yellow'); G.hit(r.x, y, r.w, 1, { pick: a.id });
    });
  }

  /* ------------------------------------------------------------------- windows */
  function drawer(title, keys, others) {
    const y0 = 2, H = G.h - 3, full = G.w < 110; let w = full ? G.w : Math.min(156, G.w - 8), h = full ? H : Math.min(40, H - 2); const x = Math.floor((G.w - w) / 2), y = y0 + (full ? 0 : Math.floor((H - h) / 2));
    G.fade({ x, y, w, h }, 1); G.hit(0, y0, G.w, H, { close: 1 }); G.hit(x, y, w, h, {}); G.box(x, y, w, h, 'window', 'mauve', title, ['base', 'mauve']);
    let i = x + 2 + len(title) + 3; if (G.w >= 60) for (const o of others) { edge(i, y, o, len(o) + 2); i += len(o) + 3; } edge(x + w - len(B.close) - 4, y, B.close, len(B.close) + 2);
    if (keys) edge(x + 2, y + h - 1, keys, w - 4); const p = G.w < 60 ? 1 : 3; return { x: x + p, y: y + 1, w: w - 2 * p, h: h - 2 };
  }
  const rule = r => { for (let i = r.x; i < r.x + r.w; i++) G.set(i, r.y, '─', 'faint'); };

  function boxKeys(it, f) {
    const K = B.keys; if (E.field) return `${K.sendWords}   ${K.backWords}`; if (E.between) return '↑↓ choose   ← → what waits for you'; if (!it && f) return [K.on, f.sent ? '' : K.undo, K.talk].filter(Boolean).join('   '); if (!it) return '';
    const n = it.choices.length, sel = E.picks[it.line] !== undefined || E.words[it.line]; return [n > 1 ? fill(K.choose, { n }) : '', sel ? K[{ merge: 'merge', read: 'read', fix: 'fix', talk: 'talk1' }[E.words[it.line] ? '' : it.choices[E.picks[it.line]]?.go]] ?? K.send : '', K.write, E.given.some(g => !g.sent) ? K.undo : '', it.kind === 'opinion' ? `${K.see}   ${K.aside}` : '', it.delta ? K.changes : '', K.next, K.talk, K.part].filter(Boolean).join('   ');
  }
  function messages() {
    const items = E.items(), it = E.item, f = it ? null : E.flown, r = drawer(B.name, boxKeys(it, f), [B.journal, B.worktrees]), slim = r.w < 78, by = g => items.filter(i => i.group === g);
    /* the two parts */
    const parts = [by('ask').length && [fill(B.toAnswer, { n: by('ask').length }), 'red', 1], by('opinion').length && [n1(by('opinion').length, B.opinion, B.opinions), 'yellow', 1], by('read').length && [fill(B.toRead, { n: by('read').length }), 'green']].filter(Boolean), said = TEAM.between.filter(t => t[1] !== 'docs-fix'); if (!parts.length) parts.push([B.nothing, 'dim']);
    const tab = (x, on, label, sums, act) => { const x0 = x; x = G.put(x, r.y, on ? '▌ ' : '  ', 'lavender', { b: 1 }); x = G.put(x, r.y, label, on ? 'text' : 'dim', { b: 1 }); if (G.w >= 60) sums.forEach(([s, c, b], i) => { x = G.put(x, r.y, i ? ' · ' : '  ', 'dim'); x = G.put(x, r.y, s, c, { b }); }); x += on ? 2 : 0; if (on) G.ground(x0, r.y, x - x0, 1, 'high'); G.hit(x0, r.y, x - x0, 1, act); return x + 1; };
    const x = tab(r.x, !E.between, B.forYou, parts, { tab: false }), bx = tab(x, E.between, B.between, E.between && r.w >= 100 ? [[fill(TEAM.betweenWords.title, { n: said.length }), 'dim'], [fill(TEAM.betweenWords.lost, { f: 1 }), 'red', 1]] : [], { tab: true });
    if (bx + len(B.other) + 1 <= r.x + r.w) G.keys(r.x + r.w - len(B.other), r.y, B.other, 30); rule({ ...r, y: r.y + 1 });
    if (E.between) return between({ x: r.x, y: r.y + 2, w: r.w, h: r.h - 2 });
    const top = r.y + 2, bottom = r.y + r.h; let body;
    const line = i => i.line === E.line;
    if (slim) {
      let i = r.x + 1; const all = [...items, ...E.given.filter(g => !items.some(q => q.line === g.line)).map(g => ({ ...g, a: E.agent(g.id), done: 1 }))];
      for (const q of all) { const on = line(q), g = q.done ? (q.sent ? '✓' : '◷') : q.group === 'ask' ? '◉' : q.group === 'opinion' ? '◐' : '✓', c = q.done ? 'dim' : q.group === 'ask' ? 'red' : q.group === 'opinion' ? 'yellow' : 'green', s = on ? `${g} ${fit(name(q.a), 16)}` : g; if (i + len(s) + 9 > r.x + r.w) break; G.put(i, top, s, c, { b: on }); G.hit(i - 1, top - 1, len(s) + 2, 3, { line: q.line }); i += len(s) + 3; }
      G.keys(r.x + r.w - 6, top, B.keys.nextShort, 7, 1); body = { x: r.x, y: top + 2, w: r.w, h: bottom - top - 2 };
    } else {
      const lw = r.w >= 130 ? 45 : 35; let y = top; for (let j = top; j < bottom; j++) G.set(r.x + lw, j, '│', 'faint');
      const row = (q, g, c, title, min) => { if (y + 1 >= bottom) return; const on = q.line === E.line; if (on) { G.ground(r.x, y, lw - 1, 2, 'high'); G.put(r.x, y, '▌', 'lavender', { b: 1 }); G.put(r.x, y + 1, '▌', 'lavender', { b: 1 }); } tile(q.a, r.x + 2, y); const s = age(min); G.put(r.x + 8, y, g, c); G.put(r.x + 10, y, name(q.a), colour(q.a), { b: on, w: lw - 13 - len(s) }); G.put(r.x + lw - 2 - len(s), y, s, 'dim'); G.put(r.x + 8, y + 1, words(title, lw - 10), 'soft'); G.hit(r.x, y, lw, 2, { line: q.line }); y += 3; };
      const group = (k, n, c) => { if (y < bottom) G.put(r.x + 1, y++, B.groups[k] + (n ? ` · ${n}` : ''), c, { b: 1 }); };
      for (const [k, g, c] of [['ask', '◉', 'red'], ['opinion', '◐', 'yellow'], ['read', '✓', 'green']]) { const l = by(k); if (!l.length) continue; group(k, l.length, c); l.forEach(q => row(q, g, c, q.title, q.min)); }
      const done = E.given.filter(g => !items.some(q => q.line === g.line)).slice(-3).reverse(); if (done.length) { group('done', 0, 'dim'); done.forEach(g => row({ ...g, a: E.agent(g.id) }, g.aside ? '·' : g.sent ? '✓' : '◷', g.aside ? 'dim' : g.sent ? 'green' : 'peach', g.label, (E.now - g.leaves + UNDO_MS) / 60000)); }
      body = { x: r.x + lw + 2, y: top, w: r.w - lw - 2, h: bottom - top };
    }
    if (it) request(it, body, slim); else if (f) flown(f, body, slim); else { const n = E.agents.filter(a => a.status === 'working').length; [E.given.length ? B.answeredAll : B.empty[0], fill(B.works[Math.min(2, n)], { n }), B.empty[2]].forEach((s, j) => G.put(body.x, body.y + 1 + j, s, j ? 'dim' : 'text', { b: !j, w: body.w })); }
  }
  /* An agent on two lines: how it is, and its two letters, on the colour of its mission. */
  const LOOK = { permission: 'O>', question: 'O>', finished: '^>', working: '•>', merged: '^>' };
  const letters = a => { const p = name(a).split(/[ -]/); return (p[1] ? p[0][0] + p[1][0] : p[0].slice(0, 2)).toUpperCase(); };
  /* Cut between two words. */
  const words = (s, w) => { if (len(s) <= w) return s; const c = [...s].slice(0, w).join(''), at = c.lastIndexOf(' '); return (at > 0 ? c.slice(0, at) : c.slice(0, w - 1)) + '…'; };
  function tile(a, x, y) { G.ground(x, y, 5, 2, 'tile-' + (a.scarf ?? a.coat)); G.put(x + 1, y, LOOK[a.status] ?? '->', colour(a), { b: 1 }); G.put(x + 1, y + 1, letters(a), colour(a), { b: 1 }); }
  function who(a, r, slim, words, c, more, since) {
    const fw = slim ? 5 : 8; G.faces.push({ x: r.x + 1, y: r.y, w: fw, h: slim ? 2 : 3, a }); const x = r.x + fw + 3; let i = G.put(x, r.y, name(a), colour(a), { b: 1, w: r.w - fw - 4 }); G.put(i, r.y, ` · ${role(a)}`, 'dim', { w: r.x + r.w - i }); i = G.put(x, r.y + 1, words, c, { b: 1, w: r.w - fw - 4 }); if (since) G.put(i, r.y + 1, ` · ${since}`, 'dim', { w: Math.max(0, r.x + r.w - i) }); if (more) G.put(x, r.y + 2, more[0], more[1], { w: r.w - fw - 4 });
  }
  function request(it, r, slim) {
    const a = it.a, say = { permission: B.permission, question: B.question, opinion: B.asksOpinion, finished: B.finished, result: B.result }[it.kind], g = it.group === 'ask' ? ['◉', 'red'] : it.group === 'opinion' ? ['◐', 'yellow'] : ['✓', 'green'];
    who(a, r, slim, `${g[0]} ${say}`, g[1], it.delta ? [it.title, 'dim'] : null, age(it.min));
    let y = r.y + (slim ? it.delta ? 4 : 3 : 4); const end = r.y + r.h, foot = end - 1, out = (s, c, o = {}) => { for (const l of wrap(s, r.w - (o.in ?? 0) - 1)) if (y < foot) G.put(r.x + (o.in ?? 0), y++, l, c, o); };
    /* With little room, what a choice does is left out, and the lines close up. */
    const tight = it.choices.reduce((n, c) => n + 1 + (c.what ? wrap(c.what, r.w - 6).length : 0), (it.command ? 7 : 3) + (it.effect ? 2 : 0)) > foot - y;
    out(it.ask, 'text', { b: 1 }); if (y < foot && !(tight && it.command)) y++;
    if (it.command) { const l = wrap(it.command, r.w - 6); G.ground(r.x, y, r.w - 1, l.length, 'low'); l.forEach((s, j) => { if (!j) G.put(r.x + 1, y, '$', 'dim', { g: 'low' }); G.put(r.x + 3, y++, s, 'yellow', { b: 1, g: 'low' }); }); if (!tight) y++; out(it.why, 'soft'); y++; if (it.effect) { out(it.effect.text, it.effect.tone, { b: 1 }); y++; } }
    if (!it.command && it.why) { out(it.why, 'dim'); y++; }
    if (it.look) { G.put(r.x, y, 'e', 'lavender', { b: 1 }); G.put(r.x + 3, y, it.look, 'blue'); G.hit(r.x, y, r.w, 1, { key: 'e' }); y += 2; }
    const picked = E.picks[it.line], own = E.words[it.line], F = E.field?.kind === 'answer' ? E.field : null;
    /* Air between the choices when there is room for it. */
    const need = it.choices.reduce((n, c) => n + 1 + (c.what && !tight ? wrap(c.what, r.w - 6).length : 0), 2), air = y + need + it.choices.length <= foot ? 1 : 0;
    it.choices.forEach((c, i) => {
      if (y >= foot) return; const on = picked === i && !own, l = c.what && !tight ? wrap(c.what, r.w - 6) : []; if (on) G.ground(r.x, y, r.w - 1, 1 + l.length, 'high');
      if (on) G.put(r.x + 1, y, '▸', 'lavender', { b: 1 }); G.put(r.x + 3, y, String(i + 1), 'lavender', { b: 1 }); G.put(r.x + 5, y, c.label, on ? 'lavender' : 'text', { b: 1, w: r.w - 7 }); l.forEach((s, j) => { if (y + 1 + j < foot) G.put(r.x + 5, y + 1 + j, s, 'dim'); });
      G.hit(r.x, y, r.w - 1, 1 + l.length + (slim ? 1 : 0), { choice: i }); y += 1 + l.length + air;
    });
    if (F) { G.put(r.x + 1, y, '▸', 'lavender', { b: 1 }); G.put(r.x + 3, y++, B.field, 'lavender', { b: 1 }); const l = wrap(F.text + '▏', r.w - 7); G.ground(r.x + 3, y, r.w - 5, l.length, 'low'); l.forEach(s => { if (y < foot) G.put(r.x + 4, y++, s, 'text', { g: 'low' }); }); }
    else if (y < foot) { if (own) G.put(r.x + 1, y, '▸', 'lavender', { b: 1 }); G.put(r.x + 3, y, 'i', 'lavender', { b: 1 }); wrap(own ? `“${it.kind === 'permission' ? `${B.deny}: ` : ''}${own}”` : it.own, r.w - 7).forEach((l, j) => { if (y + j < foot) G.put(r.x + 5, y + j, l, own ? 'lavender' : 'soft'); }); G.hit(r.x, y, r.w - 1, 1, { key: 'i' }); }
    const label = own ? (it.kind === 'permission' ? `${B.deny}: ${own}` : own) : it.choices[picked]?.label, here = !own && ['merge', 'read', 'fix', 'talk'].includes(it.choices[picked]?.go); if (F) G.put(r.x, foot, B.fieldFoot, 'dim', { w: r.w }); else if (E.now - E.shownAt < READ_MS && label === undefined) G.put(r.x, foot, B.came, 'peach', { w: r.w }); else if (here) { G.put(r.x, foot, fill(B.does, { what: label }), 'base', { b: 1, g: 'lavender' }); G.hit(r.x, foot - (slim ? 1 : 0), r.w, 1 + (slim ? 1 : 0), { key: '↵' }); } else if (label !== undefined) { const e = G.put(r.x, foot, B.send, 'base', { b: 1, g: 'lavender' }); G.put(e + 2, foot, fill(B.chosen, { label }), 'text', { w: r.x + r.w - e - 3 }); G.hit(r.x, foot - (slim ? 1 : 0), r.w, 1 + (slim ? 1 : 0), { key: '↵' }); } else G.put(r.x, foot, slim && len(B.choose) > r.w ? B.chooseShort : B.choose, 'dim', { w: r.w });
  }
  function flown(f, r, slim) {
    const a = E.agent(f.id), left = Math.max(0, f.leaves - E.now); who(a, r, slim, f.aside ? B.asideHead : f.sent ? `✓ ${B.has}` : `◷ ${B.leaves}`, f.aside ? 'dim' : f.sent ? 'green' : 'peach'); let y = r.y + 4;
    for (const l of wrap(f.aside ? f.label : fill(B.yours, { label: f.label }), r.w - 1)) G.put(r.x, y++, l, 'text', { b: 1 }); y++;
    if (f.aside) y--; else if (f.sent) { G.put(r.x, y++, B.arrived, 'green', { b: 1 }); for (const l of wrap(B.final, r.w - 1)) G.put(r.x, y++, l, 'dim'); }
    else { const n = Math.min(30, r.w - 26), k = Math.ceil(left / UNDO_MS * n); for (let i = 0; i < n; i++) G.set(r.x + i, y, '█', i < k ? 'peach' : 'low'); const e = G.put(r.x + n + 2, y, fill(B.bar, { s: Math.ceil(left / 1000) }), 'peach'); G.keys(e + 3, y++, W.foot.undo, 8, 1); }
    y++; const all = E.items(), next = all.find(i => i.group === 'ask') ?? all[0]; if (next) { const e = G.put(r.x, y, B.next, 'base', { b: 1, g: 'lavender' }), z = G.put(e + 2, y, name(next.a), colour(next.a), { b: 1 }); G.put(z + 2, y, next.title, 'dim', { w: r.x + r.w - z - 3 }); G.hit(r.x, y, r.w, 1, { key: '↵' }); } else G.put(r.x, y, B.nobody, 'dim');
  }
  function between(r) {
    const T = TEAM.between, X = TEAM.betweenWords; let y = r.y;
    T.forEach(([min, from, to, title, text, failed], i) => { if (y + 2 > r.y + r.h) return; const on = i === E.at.between, a = E.agent(from), x = r.x + 16; if (on) for (let j = 0; j < 3; j++) G.put(r.x, y + j, '▌', 'lavender'); G.put(r.x + 2, y, age(min + E.now / 60000), 'dim'); tile(a, r.x + 9, y); const s = failed ? X.failed : ''; G.put(x, y, title, on ? 'lavender' : 'text', { b: 1, w: r.w - 18 - len(s) }); if (failed) G.put(r.x + r.w - len(s) - 1, y, s, 'red'); const e = G.put(x, y + 1, from, colour(a)); G.put(e + 2, y + 1, text, 'dim', { w: r.x + r.w - e - 3 }); G.put(x, y + 2, fill(X.with, { who: to }), 'dim'); G.hit(r.x, y, r.w, 3, { row: ['between', i] }); y += 4; });
  }

  function journal() {
    const J = W.journal, r = drawer(J.name, J.keys, [B.messages, B.worktrees]), slim = r.w < 78, L = E.journal, at = E.at.journal; G.put(r.x, r.y, fill(J.count, { n: L.length }), 'dim'); const show = r.h - 6;
    L.slice(0, show).forEach((l, i) => { const y = r.y + 1 + i, on = i === at; if (on) { G.ground(r.x, y, r.w, 1, 'high'); G.put(r.x + 2, y, '▸', 'lavender', { b: 1 }); } let x = r.x + 4; const cell = (s, w, c) => { G.put(x, y, s, c, { w: w - 1 }); x += w; }; cell('✓', 2, 'green'); cell(age((E.now - l.at) / 60000), 8, 'dim'); cell(l.kind, 10, on ? 'lavender' : 'text'); if (!slim) { cell(l.who ?? J.you, 13, 'dim'); cell(l.repo, 9, 'dim'); cell(l.branch, 20, 'dim'); } cell(l.text, r.x + r.w - x, 'text'); G.hit(r.x, y, r.w, 1, { row: ['journal', i] }); });
    const l = L[at], y = r.y + r.h - 4; rule({ ...r, y }); G.put(r.x, y + 1, [l.who ?? J.you, l.kind, l.repo, l.branch].join(' · '), 'dim', { w: r.w }); wrap(l.text, r.w).slice(0, 2).forEach((s, j) => G.put(r.x, y + 2 + j, s, 'text'));
  }
  function worktrees() {
    const T = W.worktrees, r = drawer(T.name, T.keys, [B.messages, B.journal]), slim = r.w < 78, L = E.trees, at = E.at.worktrees; G.put(r.x, r.y, fill(T.count, { n: L.length, c: L.filter(t => t[4]).length }), 'dim'); let y = r.y + 1, repo;
    const why = t => t[1] === 'main' ? [T.main, 'dim'] : t[4] ? [T.go, 'green'] : t[3] ? [T.inIt, 'dim'] : [T.ahead, 'dim'];
    L.forEach((t, i) => { if (t[0] !== repo) { repo = t[0]; if (y < r.y + r.h - 4) G.put(r.x + 2, y++, `▾ ${repo}`, 'mauve', { b: 1 }); } if (y >= r.y + r.h - 4) return; const on = i === at, s = why(t); if (on) { G.ground(r.x, y, r.w, 1, 'high'); G.put(r.x + 2, y, '▸', 'lavender', { b: 1 }); } G.put(r.x + 4, y, t[1], on ? 'lavender' : 'text', { w: slim ? 20 : 34 }); if (!slim && t[2]) G.put(r.x + 40, y, `↑${t[2]}`, 'text'); G.put(r.x + (slim ? 25 : 50), y, s[0], s[1], { w: r.w - (slim ? 25 : 50) }); G.hit(r.x, y, r.w, 1, { row: ['worktrees', i] }); y++; });
    const t = L[at]; rule({ ...r, y: r.y + r.h - 4 }); G.put(r.x, r.y + r.h - 3, `~/code/${t[0]}${t[1] === 'main' ? '' : `/.claude/worktrees/${t[1]}`}`, 'text', { w: r.w }); G.put(r.x, r.y + r.h - 2, `against main${t[3] ? ' · ' + fill(T.used, { who: t[3] }) : ''}`, 'dim', { w: r.w }); G.put(r.x, r.y + r.h - 1, ...why(t));
  }

  function scrolled(r, L, show) {
    const max = Math.max(0, L.length - show); E.scroll = Math.min(E.scroll, max); L.slice(E.scroll, E.scroll + show).forEach(([s, c, b], i) => G.put(r.x + 2, r.y + i, s, c, { b })); if (E.scroll < max) G.put(r.x + 2, r.y + show, `↓ ${max - E.scroll} more lines (j)`, 'dim');
  }
  /* The whole work, with its risk. */
  function work(x, y, w, h) {
    const a = E.me, k = E.work[a.id], X = W.work, K = X.keys, merged = a.status === 'merged', diff = !!TEAM.diff[a.id] && !merged, state = merged ? W.status.merged : W.status.finished;
    const r = G.box(x, y, w, h, 'heavy', 'lavender', fill(X.title, { state, name: name(a), branch: a.branch })), L = [], w1 = r.w - 4;
    const head = (s, c = 'mauve') => { if (L.length) L.push(['', 'text']); wrap(s, w1).forEach(l => L.push([l, c, 1])); }, put = (s, c = 'text') => wrap(s, w1).forEach(l => L.push([l, c]));
    head(X.summary); put(k.summary);
    head(fill(X.risk, { level: k.risk.toUpperCase() }), 'green'); k.reasons.forEach(s => put(`· ${s}`)); head(X.review); if (!k.review) put(X.reviewNone, 'dim'); else if (k.review === 'running') put(X.reviewRuns, 'blue'); else { put(X.reviewDone, 'dim'); put(k.finding, 'yellow'); } head(X.open); k.left.forEach(s => put(`· ${s}`, 'peach'));
    head(fill(X.files, { n: k.files.length, a: a.add, d: a.del, tests: k.tests })); k.files.forEach(f => put(`  ${f[0]} ${f[1]}  +${f[2]} −${f[3]}`)); head(X.commits); k.commits.forEach(s => put(s, 'dim')); head(X.plan); k.plan.forEach(s => put(s, 'dim'));
    scrolled(r, L, r.h - 3); under(r, [diff ? K.diff : '', K.review, merged ? '' : `${K.fix}   ${K.merge}`, K.edit, K.view, K.close], 2);
  }
  /* The keys of a page of work, on its last line: all in one colour, as volee writes them. */
  const under = (r, keys, gap = 3) => G.keys(r.x + 2, r.y + r.h - 1, keys.filter(Boolean).join('   '), r.w - 4, 1, { gap: r.w < 60 ? 2 : gap, tone: 'lavender', plain: 1 });
  /* What came of an action, over what can come next. */
  function result(x, y, w, h) {
    const a = E.me, k = E.work[a.id], X = W.result, r = G.box(x, y, w, h, 'heavy', 'lavender', fill(X.title, { name: name(a), n: k.n })), w1 = r.w - 4, L = [], next = [['NEXT', 'mauve', 1]], col = Math.max(20, ...(k.next ?? []).map(len)) + 3, beside = 3 + col + len(a.add ? X.kept : X.free) <= w1;
    wrap(`✓ ${a.did}`, w1).forEach(l => L.push([l, 'green', 1])); k.says.forEach(s => { L.push(['', 'text']); wrap(s, w1).forEach(l => L.push([l, 'text'])); }); L.push(['', 'text'], a.add ? [`${a.branch}  ${changes(a)}`, 'lavender'] : [X.none, 'dim']);
    const row = (key, what, then) => next.push([beside ? `${key}  ${what.padEnd(col)}${then}` : `${key}  ${what}`, 'text']);
    (k.next ?? []).forEach((s, i) => { row(i + 1, s, X.same); if (!beside) next.push([`   ${X.same}`, 'dim']); }); row('a', X.other, ''); row('c', X.close, a.add ? X.kept : X.free);
    const top = r.h - 2 - next.length; scrolled(r, L, top); next.forEach(([s, c, b], i) => G.put(r.x + 2, r.y + top + 1 + i, s, c, { b, w: w1 }));
    const done = a.status === 'finished'; under(r, [k.next ? fill(X.choose, { n: k.next.length }) : '', X.talk, TEAM.diff[a.id] ? X.diff : '', done ? `${X.merge}   ${X.review}` : '', X.write, X.later]);
  }
  /* A window in the middle, as tall as what it says. */
  function small(title, lines, keys, most = 96) {
    const w = Math.min(most, G.w - (G.w < 60 ? 2 : 6)), p = 2, L = lines.flatMap(([s, c, o]) => s === '' ? [['', c]] : wrap(s, w - 2 - 2 * p).map(l => [l, c, o])), h = Math.min(G.h - 2, L.length + 6), x = Math.floor((G.w - w) / 2), y = Math.floor((G.h - h) / 2);
    G.fade({ x, y, w, h }); G.box(x, y, w, h, 'window', 'mauve', title, ['base', 'mauve']); L.slice(0, h - 5).forEach(([s, c, o], i) => { if (o?.g) G.ground(x + 1 + p, y + 2 + i, w - 2 - 2 * p, 1, o.g); G.put(x + 1 + p, y + 2 + i, s, c, o); }); G.keys(x + 1 + p, y + h - (L.length + 6 <= h ? 3 : 2), keys, w - 2 - 2 * p, 1); G.set(x, y, '╔', 'mauve'); return { x, y, w, h };
  }
  function diff() {
    const a = E.me, L = E.diffOf(a), slim = G.w < 80, x = slim ? 0 : 2, w = G.w - 2 * x, y = 1, h = G.h - 2; G.fade({ x, y, w, h }); const r = G.box(x, y, w, h, 'window', 'mauve', fill(W.diff.title, { name: name(a) }), ['base', 'mauve']);
    /* As `delta` draws it, which volee uses when it is there: the file, the number of the first
       line in a small box, then the code in its colours. No + and no -: the ground says it. */
    const rows = []; for (const l of L) {
      if (l[0] === '@') { const [, p, n] = /^@ (.*):(\d+)$/.exec(l), bar = '─'.repeat(n.length + 2); rows.push([], [[p, 'mauve', 1]], [['─'.repeat(r.w), 'faint']], [], [[bar + '┐', 'faint']], [[n, 'lavender'], [': ', 'text'], ['│', 'faint']], [[bar + '┘', 'faint']]); continue; }
      if (l[0] === '~') { rows.push([]); wrap(l.slice(1), r.w).forEach(s => rows.push([[s, 'dim']])); continue; }
      const g = { '+': 'more', '-': 'less' }[l[0]], code = [...l.slice(1)], looks = (SHADES[l] ?? [[code.length, 'text']]).flatMap(([n, c, strong]) => Array(n).fill([c, g && (strong ? g + '-word' : g + '-line')]));
      for (let at = 0; at === 0 || at < code.length; at += r.w) { const row = Object.assign([], { g }); for (let i = at; i < Math.min(code.length, at + r.w); i++) row.push([code[i], looks[i][0], 0, looks[i][1]]); rows.push(row); }
    }
    const show = r.h - 1, most = Math.max(0, rows.length - show); E.scroll = Math.min(E.scroll, most);
    rows.slice(E.scroll, E.scroll + show).forEach((row, i) => { if (row.g) G.ground(r.x, r.y + i, r.w, 1, row.g + '-line'); let at = r.x; for (const [s, c, b, g] of row) at = G.put(at, r.y + i, s, c, { b, g }); });
    G.put(r.x, r.y + r.h - 1, E.scroll < most ? W.diff.more : W.diff.last, 'text'); edge(x + 2, y + h - 1, W.diff.close, w - 4); if (G.w >= 80 && G.w < 100) G.put(x + 3 + len(W.diff.close), y + h - 1, W.diff.small, 'dim');
  }
  const wrapCode = (s, w) => { const a = [...s], out = []; while (a.length) out.push(a.splice(0, w).join('')); return out.length ? out : ['']; };
  function view() {
    const a = E.me, X = W.view1, x = G.w < 84 ? 0 : 3, w = G.w - 2 * x - (x ? 1 : 0), y = 1, h = G.h - 3; G.fade({ x, y, w, h }); const c = tone(a.status), r = G.box(x, y, w, h, 'window', E.field ? 'green' : 'mauve');
    let i = G.put(x + 2, y, ` ${fill(X.state, { glyph: mark(a), state: W.status[a.status] })}  `, c, { b: 1 }); i = G.put(i, y, name(a), 'text', { b: 1 }); const where = `  ${fill(X.where, { role: W.role[a.role], repo: a.repo, branch: a.branch })} `; i = G.put(i, y, i + len(where) < x + w - 1 ? where : ' ', 'dim');
    /* Always at the bottom, as in the session itself: the prompt between two thin lines, the
       name of the session on the first one, and a quiet line under them. */
    const asks = E.field ? wrap(E.field.text, r.w - 3) : [''], low = r.y + r.h - 3 - asks.length, tag = ` ${name(a)} `; for (const yy of [low, r.y + r.h - 2]) G.put(r.x, yy, '─'.repeat(r.w), 'faint'); G.put(r.x + r.w - len(tag) - 1, low, tag, 'dim');
    G.put(r.x, low + 1, '❯', E.field ? 'text' : 'dim', { b: E.field ? 1 : 0 }); asks.forEach((s, i, all) => { const end = G.put(r.x + 2, low + 1 + i, s, 'text'); if (E.field && i === all.length - 1) G.put(end, low + 1 + i, ' ', 'base', { g: 'text' }); });
    G.put(r.x + 2, r.y + r.h - 1, fill(X.under, a), 'dim', { w: r.w - 3 });
    const now = doing(a); if (now) { G.put(r.x, low - 2, SPARK[V.moves ? V.beat % SPARK.length : 0], 'peach'); rich(now, r.w - 3, 'peach')[0].forEach(([at, s, c, b]) => G.put(r.x + 2 + at, low - 2, s, c, { b })); }
    const L = talk(a, r.w), room = low - r.y - (now ? 3 : 1); E.scroll = Math.min(E.scroll, Math.max(0, L.length - room)); const from = Math.max(0, L.length - room - E.scroll);
    L.slice(from, from + room).forEach((row, i) => { if (row.band) G.ground(r.x, r.y + i, r.w, 1, row.band); row.forEach(([at, s, c, b, g]) => G.put(r.x + at, r.y + i, s, c, { b, g, w: r.w - at })); }); if (!E.field && !E.scroll) G.hit(r.x, r.y, r.w, r.h, { key: 'i' });
    const foot = E.field ? V.tour ? X.real : X.writing : G.w < 60 ? X.small : X.keys; if (G.w >= 80) edge(x + 2, y + h - 1, foot, w - 4); else { const s = E.field ? X.whoseWriting : X.whose; G.put(x + w - len(s) - 4, y + h - 1, ` ${s} `, 'dim'); }
  }
  /* What the agent is at now, for the line that moves above the prompt. */
  const SPARK = '✶✻✶✢';
  const doing = a => E.acting.find(q => q.id === a.id)?.busy ?? (a.status !== 'working' ? null : a.now ?? W.view1.busy);
  /* `**bold**` and `code`, cut in lines of `w` cells: each line is a list of [at, words, colour, bold]. */
  function rich(s, w, tone = 'text') {
    const looks = []; let plain = '', bold = 0, code = 0; for (const c of s.replaceAll('**', '\u0001')) { if (c === '\u0001') bold ^= 1; else if (c === '`') code ^= 1; else { plain += c; looks.push(code * 2 + bold); } }
    let i = 0; return wrap(plain, w).map(l => { const out = []; [...l].forEach((c, x) => { const k = looks[i++]; if (out.length && out.at(-1).k === k) out.at(-1)[1] += c; else out.push(Object.assign([x, c, k & 2 ? 'lavender' : tone, k & 1], { k })); }); if (plain[i] === ' ') i++; return out; });
  }
  /* What was said, in the shape of a session of an agent, without the name of one: the words
     of the person on a band, a dot before the answer, its tools in a quiet line. */
  function talk(a, w) {
    const X = W.view1, L = [], gap = () => { if (L.length) L.push([]); }, shift = (row, by) => row.map(([at, ...x]) => [at + by, ...x]), of = E.talks[a.id] ?? [], slim = w < 60;
    const you = s => wrap(s, w - 3).forEach((l, i) => L.push(Object.assign([...(i ? [] : [[0, '❯', 'dim', 0, 'high']]), [2, l, 'text', 0, 'high']], { band: 'high' })));
    const says = (s, tone) => s.split('\n').forEach((p, i) => { if (!p) return L.push([]); const list = p.startsWith('- '); rich(list ? p.slice(2) : p, w - (list ? 5 : 3), tone).forEach((row, k) => L.push([...(i || k ? [] : [[0, '●', 'text']]), ...(list && !k ? [[2, '-', 'text']] : []), ...shift(row, list ? 4 : 2)])); });
    if (a.id !== TALK.with) { you(a.task); if (a.about && E.work[a.id]) { gap(); says(E.work[a.id].summary); } if (a.doing) { gap(); says(a.doing, a.ask ? 'red' : 'text'); } if (a.ask?.command) wrap(a.ask.why, w - 3).forEach(l => L.push([[2, l, 'dim']])); if (!a.doing && !a.about) { gap(); says('Ready.'); } }
    for (const [kind, s, more, code] of of) {
      if (kind !== 'runs' && kind !== 'edit') gap();
      if (kind === 'you') you(s); else if (kind === 'says') says(s); else if (kind === 'end') L.push([[0, '✻', 'dim'], [2, s, 'dim']]);
      else if (kind === 'tools') rich(s.replace(/\d+/g, '**$&**'), w - 3, 'dim').forEach(row => L.push(shift(row, 2)));
      else if (kind === 'edit') { const [add, del] = more.split(' '); L.push([[2, s, 'text'], [4 + len(s), add, 'green'], [5 + len(s) + len(add), del, 'red']]); const at = slim ? 0 : 2; code.forEach(([n, sign, line]) => wrapCode(line, w - at - 6).forEach((q, k) => { const g = sign === '+' ? 'added' : 0, row = [[at, k ? '    ' : String(n).padStart(4), 'dim', 0, g], [at + 4, ` ${k ? ' ' : sign} `.slice(0, 2), sign === '+' ? 'green' : 'dim', 1, g], [at + 6, q.padEnd(w - at - 6), sign === '+' ? 'text' : 'dim', 0, g]]; L.push(row); })); }
      else if (kind === 'runs') { L.push([[2, s, 'text']]); more.forEach(l => L.push([[2, slim ? l.replace(/ {2,}/, '  ') : l, /passed/.test(l) ? 'green' : 'dim']])); }
      else if (kind === 'note') wrap(fill(TALK.note[V.lang ?? 'en'], { name: name(a) }), w - 3).forEach(l => L.push([[0, '▌', 'lavender'], [2, l, 'lavender']]));
    }
    if (a.id !== TALK.with && !of.length) { gap(); wrap(X.note, w - 4).forEach(l => L.push([[0, '▌', 'lavender'], [2, l, 'lavender']])); } return L;
  }
  function overlay(w) {
    if (w === 'diff') return diff(); if (w === 'view') return view(); const a = E.me;
    if (w === 'merge') { const k = E.work[a.id], M1 = W.merge; return small(fill(M1.title, { branch: a.branch, name: name(a) }), [[fill(M1.how, { tip: k.tip, level: k.risk }), 'text'], ...(k.review === 'done' ? [[fill(M1.found, { n: 1 }), 'yellow']] : []), ['', 'text'], [M1.keep, 'dim']], `${M1.yes}   ${M1.no}`); }
    if (w === 'merged') return small(W.merge.doneTitle, [[fill(W.merge.done, { name: name(a) }), 'text']], W.merge.ok, 90);
    if (w === 'write') { const F = E.field, fix = F?.kind === 'fix'; return small(fill(fix ? W.write.fix : W.write.title, { name: name(a) }), [...(fix ? [[W.write.fixWhat, 'dim'], ['', 'text']] : []), [(F?.text ?? '') + '▏', 'text', { g: 'low' }]], fix ? W.write.fixKeys : W.write.keys); }
    if (w === 'keys') { const tiny = G.w < 60, rows = W.keys.rows.flatMap(([k, s, off]) => typeof s !== 'string' ? [[k, s ? 'dim' : 'mauve', { b: 1 }]] : [[tiny ? `${k}  ${s}` : `  ${k.padEnd(13)}${s}`, off ? 'dim' : 'text']]); return small(W.keys.title, rows, W.keys.close, 74); }
    if (w === 'menu') { const box = small(W.menu.title, W.menu.rows.map(([k, l, s, off]) => [G.w < 60 ? `${k} ${l}` : `${k} ${l.padEnd(14)}  ${s}`, off ? 'dim' : 'text']), W.keys.close, 64); W.menu.rows.forEach(([k, , , off], i) => { G.put(box.x + 3, box.y + 2 + i, k, 'lavender', { b: 1 }); if (!off) G.hit(box.x, box.y + 2 + i, box.w, 1, { key: k }); }); }
  }

  function footer() {
    const y = G.h - 1, F = W.foot, w = E.win, X = E.items().length; const isResult = w === 'result'; const mode = w === 'view' && E.field ? 'insert' : w ?? (E.shape === 'list' ? 'list' : 'tree'); G.clear(0, y, G.w, 1);
    let x = G.put(w === 'view' && G.w >= 60 ? 1 : 0, y, F.modes[mode], 'base', { b: 1, g: { tree: 'yellow', list: 'yellow', insert: 'green', merge: 'yellow', merged: 'yellow', keys: 'yellow', diff: 'yellow', result: 'green' }[mode] ?? 'mauve' }) + 2; const room = G.w - x - 1;
    if (E.said) { wrap(E.said.text, room).slice(0, 1).forEach(s => G.put(x, y, len(E.said.text) > room ? fit(E.said.text, room) : s, 'peach', { b: 1 })); return; }
    const sep = () => { G.put(x + 1, y, '│', 'faint'); x += 3; }, group = (s, tone = 'text') => { const n = len(s); if (x + n > G.w - 1) return; x = G.keys(x, y, s, G.w - x - 1, 1, { gap: 2, tone }) + 1; };
    if (!w || E.drawer === w) { const short = G.w < 80; if (w) group(F.back.slice(0, short ? 8 : 99)); else if (G.w >= 100) group(`${F.open}  ${E.shape === 'list' ? F.toTree : F.toList}${G.w >= 124 ? `  ${F.filter}` : ''}`); if (!(w && short)) { if (x > 14) sep(); for (const [k, s] of [['messages', F.messages], ['journal', F.journal], ['worktrees', F.worktrees]]) if (k !== w) { group(s); if (k === 'messages' && X && x + 3 < G.w) x = G.put(x, y, String(X), 'red', { b: 1 }) + 1; x++; } } if (G.w >= 70) { x--; sep(); group(w ? F.keys : `${G.w >= 112 ? `${F.settings}  ` : ''}${F.menu}  ${F.keys}  ${F.leave}`); } return; }
    if (w === 'view') { if (G.w >= 80) G.put(x, y, fit(fill(E.field ? F.insert : F.view, { name: name(E.me) }), room), 'text'); else G.keys(x, y, E.field ? V.tour ? W.view1.real : W.view1.writing : G.w < 60 ? W.view1.small : W.view1.keys, room, 1, { gap: G.w < 60 ? 2 : 3 }); return; }
    if (w === 'diff' || w === 'birds') { G.put(x, y, fit(F[w], room), 'text'); return; }
    group({ result: F.result, work: F.review, write: E.field?.kind === 'fix' ? F.fix : F.write, merge: F.confirm }[w] ?? F.close, 'dim');
  }

  function draw(engine, w, h, look) {
    E = engine; V = look; G = new Grid(w, h); const narrow = w < 80, over = E.stack.filter(s => !['messages', 'journal', 'worktrees', 'work', 'result'].includes(s)), page = E.stack.find(s => s === 'work' || s === 'result'); header(narrow);
    const top = 2, H = h - 3; let vx = 0;
    if (w >= 100) { const rw = w >= 160 ? 34 : 28, ph = Math.min(H >= 48 ? 17 : 14, Math.floor(H / 2)); rail(0, top, rw, H - ph); panel(0, top + H - ph, rw, ph); vx = rw; }
    if (page) (page === 'work' ? work : result)(vx, top, w - vx, H); else main(vx, top, w - vx, H, narrow);
    if (E.drawer) ({ messages, journal, worktrees })[E.drawer](); const last = over.at(-1); over.forEach(s => { if (s === last || s === 'view') overlay(s); });
    footer(); return G;
  }
  return { draw };
})();
