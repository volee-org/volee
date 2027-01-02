/* Puts the screen in the page: size, keyboard, mouse, the finger, the clock, and
   what a screen reader hears. The screen takes the keyboard only while it has the
   focus, and Tab always leaves it.
   Two ways: the scroll plays (`hand` is off: the screen shows the state that Score
   gives for this place of the page, and no clock runs), or the person plays. */
import { $, say, site, sized, still } from '../scripts/base.js';
import { Engine } from './engine.js';
import { LED, bird, grain } from '../scripts/birds.js';
import { PALETTES, fill } from './grid.js';
import { Screen } from './screen.js';
import { TALK, TEAM, WORDS } from './words.js';
import { Tree } from './tree.js';
export const Demo = (() => {
  const box = $('#screen'), rowsBox = box && $('.rows', box), birds = box && $('.birds', box), pad = $('#pad'), E = new Engine(), after = [];
  let size = { w: 0, h: 0, cw: 7.5, ch: 15 }, shown = [], grid = null, faces = [], beat = 0, last = 0, clock = 0, spoken = '', hand = true;

  const taken = [];
  /* The person takes the keyboard, from the state on the screen. What was left out of
     the playback comes back: search-spike asks its next question. */
  function take() {
    if (hand) return; hand = true; clock = E.now; last = performance.now(); const s = E.agent('search-spike'); if (s.then && s.status === 'working' && !E.later.length) E.later.push({ at: E.now + 3500, what: 'asks', id: s.id });
    taken.forEach(f => f(true)); render();
  }
  /* The scroll plays again: `state` is one of Score. */
  function show(state) { const first = hand; hand = false; E.put(state); E.log.length = 0; if (first) taken.forEach(f => f(false)); render(); }
  function measure() {
    const r = box.getBoundingClientRect(), phone = innerWidth < 700, inner = r.width - 16;
    let px = 12.5; if (!phone) for (const p of [17, 16, 15, 14, 13.5, 13]) if (inner / (p * .6) >= 144 && box.clientHeight / Math.round(p * 1.2) >= 40) { px = p; break; }
    if (phone) px = Math.min(14, Math.max(12.5, inner / 48 / .6));
    const cw = px * .6, ch = Math.round(px * (phone ? 1.4 : 1.2)); box.style.setProperty('--px', px + 'px'); box.style.setProperty('--ch', ch + 'px'); box.style.setProperty('--sy', phone ? 1.25 : 1);
    size = { w: Math.max(38, Math.floor(inner / cw)), h: Math.max(24, Math.floor((box.clientHeight - 8) / ch)), cw, ch, phone }; shown = []; rowsBox.replaceChildren(...Array.from({ length: size.h }, () => document.createElement('div')));
  }
  function render() {
    grid = Screen.draw(E, size.w, size.h, { beat, moves: !still(), tour: !hand, lang: site.lang }); grid.tall = size.phone;
    grid.rows(PALETTES[site.theme]).forEach((s, i) => { if (s !== shown[i]) { rowsBox.children[i].innerHTML = shown[i] = s; } });
    birds.hidden = E.win !== 'birds'; birds.style.height = `${4 + (size.h - 1) * size.ch}px`; portraits(box, grid, size, faces, beat); buttons(); speak(); after.forEach(f => f(E)); E.log.length = 0;
  }
  /* A page that only shows pieces of the screen needs the heads, and no more. */
  if (!box) return { portraits };
  /* The heads beside the names: the birds of volee, on a ground of their colour. */
  function portraits(box, grid, size, faces, beat) {
    while (faces.length < grid.faces.length) { const c = document.createElement('canvas'); c.setAttribute('aria-hidden', 'true'); box.append(c); faces.push(c); }
    faces.forEach((c, i) => {
      const f = grid.faces[i]; c.hidden = !f; if (!f) return;
      const P = PALETTES[site.theme], raw = PALETTES.dark, wait = Tree.waits(f.a), eye = f.a.status === 'idle' ? 'closed' : !f.still && !still() && beat % 47 < 2 ? 'closed' : wait ? 'wide' : 'open', key = [f.a.id, f.w, f.h, eye, wait, site.theme, size.cw].join();
      c.style.cssText = `left:${(size.x ?? 8) + f.x * size.cw}px;top:${(size.y ?? 4) + f.y * size.ch}px;width:${f.w * size.cw}px;height:${f.h * size.ch}px`; if (c._k === key) return; c._k = key;
      const h = f.h * 8, w = Math.round(h * f.w * size.cw / (f.h * size.ch)); c.width = w; c.height = h; const x = c.getContext('2d'), num = s => parseInt(s, 16); x.fillStyle = '#' + P['nest-' + (f.a.scarf ?? f.a.coat)]; x.fillRect(0, 0, w, h);
      grain(1); const b = bird({ u: 1, c: num(raw[wait ? 'red' : f.a.coat]), pose: 'sit', eye, f: 0, twig: 0, led: LED.watch, role: f.a.role === 'lead' ? 'lead' : f.a.role === 'mission' ? 'coord' : 'worker', scarf: num(raw[f.a.scarf ?? f.a.coat]), d: 1 });
      let top = b.h; b.px.forEach((p, k) => { if (p >= 0) top = Math.min(top, k / b.w | 0); }); const im = document.createElement('canvas'); im.width = b.w; im.height = b.h; const id = im.getContext('2d').createImageData(b.w, b.h); b.px.forEach((p, k) => { if (p >= 0) { id.data[k * 4] = p >> 16; id.data[k * 4 + 1] = p >> 8 & 255; id.data[k * 4 + 2] = p & 255; id.data[k * 4 + 3] = 255; } }); im.getContext('2d').putImageData(id, 0, 0);
      x.imageSmoothingEnabled = false; x.drawImage(im, Math.round(w / 2 - b.ax - 5), 1 - top);
    });
  }

  /* Buttons under the screen, for a finger: the keys that act now. */
  function keysNow() {
    const w = E.win, it = E.item, K = [['esc', 'esc'], ['up', '↑'], ['down', '↓']]; if (w === 'birds') return [['esc', 'esc', 'back']];
    if (E.field) return [['esc', 'esc'], ['enter', '↵']];
    if (!w) return [['up', '↑'], ['down', '↓'], ['left', '←'], ['right', '→'], ['enter', '↵', 'open'], ['M', 'M', 'Messages'], ['R', 'R', 'To review'], ['d', 'd', 'changes'], ['o', 'o', 'detail'], ['v', 'v', E.shape === 'list' ? 'tree' : 'list'], ['J', 'J', 'Journal'], ['b', 'b', 'birds'], ['?', '?', 'keys']];
    if (w === 'review') return E.reviewed?.status === 'result' ? [['1', '1'], ['2', '2'], ['3', '3'], ['enter', '↵', 'changes'], ['down', '↓'], ['up', '↑'], ['esc', 'esc']] : [['enter', '↵', 'read'], ['down', '↓'], ['up', '↑'], ['m', 'm', 'merge'], ['a', 'a', 'explain'], ['z', 'z', 'later'], ['esc', 'esc']];
    if (w === 'window') return [[']', ']', 'next change'], ['[', '['], ['down', '↓'], ['up', '↑'], [' ', 'space', 'read'], ['t', 't', 'tree'], ['a', 'a', 'explain'], ['d', 'd', 'end'], ['esc', 'esc']]; if (w === 'end') return [['1', '1'], ['2', '2'], ['3', '3'], ['enter', '↵', 'do it'], ['esc', 'esc', 'not yet']]; if (w === 'rkeys') return [['esc', 'esc', 'close']];
    if (w === 'explain') return E.ex.state === 'ask' ? [['1', '1'], ['2', '2'], ['3', '3'], ['enter', '↵', 'ask'], ['esc', 'esc']] : E.ex.state === 'there' ? [['h', 'h', 'text'], ['l', 'l', 'diagrams'], ['down', '↓'], ['up', '↑'], ['enter', '↵', 'go to it'], ['esc', 'esc', 'back']] : [['esc', 'esc']];
    if (w === 'messages') return it ? [...it.choices.map((c, i) => [String(i + 1), String(i + 1)]), ['enter', '↵', 'send'], ['u', 'u', 'undo'], ['n', 'n', 'next'], ['tab', 'tab', 'other part'], ['esc', 'esc']] : [['enter', '↵', 'next'], ['u', 'u', 'undo'], ['n', 'n', 'next'], ['tab', 'tab', 'other part'], ['esc', 'esc']];
    if (w === 'result') return [['d', 'd', 'changes'], ['m', 'm', 'merge'], ['r', 'r', 'review'], ['o', 'o', 'talk'], ['down', '↓'], ['up', '↑'], ['esc', 'esc']]; if (w === 'work') return [['d', 'd', 'changes'], ['m', 'm', 'merge'], ['r', 'r', 'review'], ['down', '↓'], ['up', '↑'], ['esc', 'esc']]; if (w === 'merge') return [['y', 'y', 'merge'], ['esc', 'esc']];
    if (w === 'view') return [['i', 'i', 'write'], ['d', 'd', 'changes'], ['esc', 'esc']]; return K;
  }
  let had = '';
  function buttons() {
    if (pad.hidden) return; const k = keysNow(), key = JSON.stringify(k); if (key === had) return; had = key; const focus = document.activeElement?.dataset?.press;
    pad.replaceChildren(...k.map(([p, s, word]) => { const b = document.createElement('button'); b.type = 'button'; b.dataset.press = p === ' ' ? 'space' : p; b.innerHTML = `<kbd>${s}</kbd>${word ? ` ${word}` : ''}`; b.lang = 'en'; return b; }));
    if (focus) (pad.querySelector(`[data-press="${focus}"]`) ?? pad.firstElementChild)?.focus({ preventScroll: true });
  }

  /* One sentence when what is in front of the person changes. */
  function speak() {
    const a = E.me, it = E.item, f = E.flown, n = E.waiting.length; let s;
    if (E.said) s = E.said.text; else if (E.field) s = `Writing. ${E.field.text ? '' : 'Enter sends, escape goes back.'}`; else if (E.win === 'messages') { if (E.between) s = 'Messages between agents. Tab goes back to what waits for you, shift tab leaves the screen.'; else if (it) { const p = E.picks[it.line]; s = p !== undefined && it.choices[p] ? `Chosen: ${p + 1}, ${it.choices[p].label}. Enter sends.` : `${Tree.name(it.a)}. ${it.ask} ${it.command ?? ''} ${it.effect?.text ?? ''} ${it.choices.map((c, i) => `${i + 1}: ${c.label}.`).join(' ')}`; } else if (f) s = f.sent ? 'Your answer arrived.' : `Your answer leaves in five seconds: ${f.label}. U takes it back.`; else s = WORDS.box.empty[0]; }
    else if (E.win === 'birds') s = `The oak and its birds: one for each agent. ${n ? n + (n === 1 ? ' is' : ' are') + ' bright pink and waits for you. ' : ''}Any key comes back.`; else if (E.win === 'result') s = `The result of ${Tree.name(a)}. ${E.work[a.id].says.join(' ')} D its changes, M the whole work, escape closes.`; else if (E.win === 'work') s = `The work of ${Tree.name(a)}. ${E.work[a.id].summary} D its changes, M merge, escape close.`; else if (E.win === 'merge') s = `Merge ${a.branch} into main? Y merges, escape cancels.`; else if (E.win === 'merged') s = fill(WORDS.merge.done, { name: Tree.name(a) }); else if (E.win === 'review') { const q = E.reviewed; s = q ? `To review: ${Tree.name(q)}, ${q.status === 'finished' ? `its work is finished. Asked: ${E.work[q.id].asked} Enter opens the review window, M merges.` : `it said what came of ${q.did}. Enter opens its changes.`}` : WORDS.review.none[0]; }
    else if (E.win === 'window') { const f = E.filesOf(a)[E.rv.file]; s = `The review of ${Tree.name(a)}. File ${E.rv.file + 1}: ${f.path}, ${f.add} lines added, ${f.del} removed${E.reads[a.id]?.[f.path] ? ', read' : ''}. Right bracket goes to the next change, A explains, D ends the review.`; }
    else if (E.win === 'end') s = `End the review of ${Tree.name(a)}. Chosen: ${E.endPick + 1}, ${WORDS.window.ends[E.endPick][0]}. Enter does it, escape is not yet.`;
    else if (E.win === 'rkeys') s = 'The keys of the review. Any key closes.';
    else if (E.win === 'explain') { const x = E.ex, D = TEAM.explain[x.id]; s = x.state === 'ask' ? `The explanation, asked first. Chosen: ${x.pick + 1}, ${WORDS.explain.choices[x.pick].join(': ')}. Enter asks, escape goes back.` : x.state === 'running' ? WORDS.explain.demo : x.page === 0 ? `The explanation, an opinion. ${D.what} ${D.why} L shows the diagrams.` : x.page === 1 ? `The parts touched: ${D.parts.map(([from, to]) => `${to.name}, ${to.files} files${from ? `, which ${from.name} depends on` : ''}`).join('; ')}.` : `${D.path}: ${D.links.map(([from, word, to, , ok]) => `${from} ${word} ${to}${ok ? '' : ', not found in the code'}`).join('; ')}.`; } else if (E.win === 'view') { const said = E.talks[a.id]?.findLast(b => b[0] !== 'end'); s = `The conversation of ${Tree.name(a)}. ${said ? said[0] === 'note' ? fill(TALK.note[site.lang], { name: Tree.name(a) }) : [said[0] === 'edit' ? 'Edit' : said[0] === 'runs' ? 'Run' : '', said[1].replace(/\*\*|`/g, ''), said[0] === 'runs' ? said[2].join(', ') : ''].filter(Boolean).join(' ') : a.doing ?? ''} I writes, escape closes.`; } else if (E.win) s = `Window: ${E.win}. Escape closes.`;
    else s = `${Tree.name(a)}, ${WORDS.status[a.status]}${a.doing ? ', ' + a.doing : ''}. ${n ? n + (n === 1 ? ' waits' : ' wait') + ' for you.' : 'Nothing waits for you.'}`;
    if (s !== spoken) { spoken = s; if (hand && (document.activeElement === box || pad.contains(document.activeElement))) say(s); }
  }

  const NAMES = { Enter: 'enter', Escape: 'esc', ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right', Home: 'home', End: 'end', Backspace: 'back', PageDown: 'down', PageUp: 'up' };
  function key(e) {
    if (e.key === 'Tab') { if (hand && E.win === 'messages' && !E.field && !e.shiftKey && !e.metaKey && !e.altKey && !e.ctrlKey) { e.preventDefault(); e.stopPropagation(); E.press('tab'); render(); } return; } if (e.metaKey || e.altKey) return; if (e.ctrlKey) { if (e.key === 'u' && E.field) { e.preventDefault(); E.press('clear'); render(); } if (e.key === 'q') { e.preventDefault(); take(); E.press('esc'); render(); } return; }
    const k = NAMES[e.key] ?? ([...e.key].length === 1 ? e.key : null); if (!k) return; e.preventDefault(); e.stopPropagation(); take(); E.press(k); render();
  }
  const cell = e => { const r = rowsBox.getBoundingClientRect(); return [Math.floor((e.clientX - r.left) / size.cw), Math.floor((e.clientY - r.top) / size.ch)]; };
  const under = e => { if (!grid) return null; const [x, y] = cell(e); return grid.hits.findLast(h => x >= h.x && x < h.x + h.w && y >= h.y && y < h.y + h.h); };
  let down = null, seen = false, moved = 0;
  box.addEventListener('keydown', key);
  box.addEventListener('pointerdown', e => { down = [e.clientX, e.clientY]; });
  box.addEventListener('click', e => { if (down && Math.hypot(e.clientX - down[0], e.clientY - down[1]) > 6) return; const h = under(e); take(); if (E.win === 'birds') E.press('esc'); else if (h) E.act(h.act); render(); });
  box.addEventListener('dblclick', e => { const h = under(e); if (h?.act.pick) { E.press('enter'); render(); } });
  box.addEventListener('pointermove', e => { const h = under(e); box.style.cursor = h && Object.keys(h.act).length ? 'pointer' : 'default'; });
  box.addEventListener('focus', () => { spoken = ''; speak(); if (!hand && spoken) say(spoken); });
  pad.addEventListener('click', e => { const b = e.target.closest('[data-press]'); if (b) { take(); E.press(b.dataset.press === 'space' ? ' ' : b.dataset.press); render(); } });

  function frame(now) {
    requestAnimationFrame(frame); if (document.hidden || !seen) { last = now; return; } if (now - last < 100) return; const by = Math.min(1000, now - last); last = now;
    if (hand) { clock += by; E.tick(clock); } else if (still() || now - moved < 160) return; // nothing to turn, or the page moves: Play draws
    if (!still()) beat++; render();
  }
  function begin() { const touch = matchMedia('(pointer: coarse), (max-width: 699px)'); const set = () => { pad.hidden = !touch.matches; had = ''; }; set(); touch.addEventListener('change', set); new IntersectionObserver(es => { seen = es.at(-1).isIntersecting; }).observe(box); measure(); render(); sized(() => { if (box.clientHeight) { measure(); render(); } }).observe(box); site.on.theme.push(render); document.fonts?.ready.then(() => { measure(); render(); }); requestAnimationFrame(frame); }
  return { E, begin, portraits, render, after, box, take, show, taken, moving: () => { moved = performance.now(); }, find: s => { if (!grid) return null; for (let y = 0; y < grid.h; y++) { const x = grid.cells.slice(y * grid.w, (y + 1) * grid.w).map(q => q.c).join('').indexOf(s); if (x >= 0) return { x: 8 + x * size.cw, y: 4 + y * size.ch, w: [...s].length * size.cw, h: size.ch }; } return null; }, get hand() { return hand; }, press: k => { E.press(k); render(); } };
})();
