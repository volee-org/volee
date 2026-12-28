'use strict';
// A drawing of volee's single screen, one character per cell. Colours are classes:
// each direction gives them its own values.
// The card of one agent alone: what the plate of direction B shows beside the bird.
function drawCard(el, name, nk, state, k, lines, w = 32) {
  const s = new Screen(w, lines.length + 2); s.frame(0, 0, w, lines.length + 2, k, name, nk, state, k); lines.forEach(([l, lk], i) => s.put(2, 1 + i, l, lk || '')); el.innerHTML = s.html();
}
class Screen {
  constructor(w, h) { this.w = w; this.h = h; this.c = Array.from({ length: h }, () => Array.from({ length: w }, () => [' ', ''])); }
  put(x, y, s, k = '') { [...s].forEach((ch, i) => { if (y >= 0 && y < this.h && x + i >= 0 && x + i < this.w) this.c[y][x + i] = [ch, k]; }); return x + [...s].length; }
  frame(x, y, w, h, k, title = '', tk = k, right = '', rk = k) {
    this.put(x, y, '╭' + '─'.repeat(w - 2) + '╮', k); this.put(x, y + h - 1, '╰' + '─'.repeat(w - 2) + '╯', k);
    for (let j = 1; j < h - 1; j++) { this.put(x, y + j, '│', k); this.put(x + w - 1, y + j, '│', k); }
    if (title) this.put(x + 2, y, ` ${title} `, tk + ' b'); if (right) this.put(x + w - 3 - [...right].length, y, ` ${right} `, rk);
  }
  wrap(x, y, w, s, k) { let l = ''; for (const m of s.split(' ')) { if (l && [...l + ' ' + m].length > w) { this.put(x, y++, l, k); l = m; } else l = l ? l + ' ' + m : m; } this.put(x, y++, l, k); return y; }
  html() {
    const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
    return this.c.map(r => { let o = '', k = null, b = ''; const out = () => { if (b) o += k ? `<span class="${k.split(' ').map(v => 't-' + v).join(' ')}">${esc(b)}</span>` : esc(b); b = ''; }; for (const [ch, q] of r) { if (q !== k) { out(); k = q; } b += ch; } out(); return o; }).join('\n');
  }
}
// answer: 0 while the question waits, 1 or 2 once it is answered
const fit = (s, n) => s.length > n ? s.slice(0, n - 1).trimEnd() + '…' : s;
// The words of volee stay in English, as in volee; what an agent writes follows the page.
function drawTerminal(el, answer, narrow = el.closest('.screen').clientWidth < 800 * zoom()) {
  const W = narrow ? 42 : 104, H = narrow ? 25 : 25, s = new Screen(W, H), red = answer ? 'blue' : 'red';
  const wait = answer ? '● ' + 'works' : '◉ ' + '4 min';
  s.put(0, 0, ' '.repeat(W), 'bar'); s.put(0, 0, ' VOLEE ', 'key');
  if (answer) s.put(9, 0, 'nobody waits for you', 'bar'); else s.put(9, 0, '◉ ' + '1 waits for you', 'bar red b');
  if (!narrow) { const r = '✓ 1 to read   2 at work   '; s.put(W - r.length - 6, 0, r, 'bar'); s.put(W - 6, 0, '10:41', 'bar'); }
  const last = H - 1; s.put(0, last, ' '.repeat(W), 'bar'); s.put(0, last, ' TREE ', 'key');
  s.put(8, last, narrow ? '↵ open  M answer  ? keys' : '↵ open   v list   / filter   │  M Messages   J Journal   W Worktrees   │  space menu   ? keys   q quit', 'bar');
  const q = t('How should I store the ferry times?', 'Je range les horaires des ferries comment ?'), done = answer === 1 ? t('In UTC, as you said.', 'En heure universelle, comme vous l’avez dit.') : t('In local time, as you said.', 'En heure locale, comme vous l’avez dit.');
  const card = (x, y, w, name, nk, state, k, lines) => { s.frame(x, y, w, lines.length + 2, k, name, nk, state, k); lines.forEach(([l, lk], i) => s.put(x + 2, y + 1 + i, l, lk || '')); };
  if (narrow) {
    card(2, 2, 38, '◆ captain', 'mauve', '● ' + 'works', 'dim', [[t('hands out the crossings', 'répartit les traversées')]]);
    s.put(4, 5, '┊', 'dim'); s.put(4, 6, '┊', 'dim');
    card(2, 7, 38, 'timetable', answer ? 'blue' : 'red', wait, red, answer ? [[fit(done, 34)], ['+184 -12', 'green']] : [[t('How should I store', 'Je range les horaires')], [t('the ferry times?', 'des ferries comment ?')]]);
    card(2, 12, 38, 'tickets', 'green', '✓ ' + 'to read', 'green', [[t('Tickets kept without network', 'Les billets sans réseau')], ['+96 -4', 'green']]);
    card(2, 17, 38, 'search', 'yellow', '● ' + 'works', 'dim', [['change src/search/ports.ts']]);
    card(2, 21, 38, 'map', 'sky', '○ ' + 'rests', 'dim', [[t('The map of the ports is ready.', 'La carte des ports est prête.')]]);
  } else {
    // rail
    s.frame(0, 1, 27, 11, 'dim', 'RAIL', 'dim');
    const row = (y, x, n, k, m, mk) => { s.put(x, y, n, k); s.put(24, y, m, mk); };
    s.put(2, 2, '▾ LEAD', 'mauve b'); row(3, 3, '◆ captain', 'mauve', '●', 'blue'); s.put(2, 4, '▾ MISSIONS', 'mauve b'); row(5, 3, '◆ crossings', 'pink', '●', 'blue');
    s.put(1, 6, ' '.repeat(25), 'sel'); s.put(1, 6, '▌', 'lav sel'); s.put(6, 6, 'timetable', 'sel b'); s.put(24, 6, answer ? '●' : '◉', (answer ? 'blue' : 'red') + ' sel');
    row(7, 6, 'tickets', 'green', '✓', 'green'); row(8, 6, 'search', 'yellow', '●', 'blue'); row(9, 6, 'map', 'sky', '○', 'dim');
    // the request
    s.frame(0, 12, 27, 12, red, 'timetable', answer ? 'blue' : 'red');
    if (answer) { s.put(2, 14, 'has your answer', 'blue'); s.wrap(2, 16, 23, done, ''); }
    else { s.put(2, 14, 'asks you a question', 'red'); s.wrap(2, 16, 23, q, 'b'); s.put(2, 22, ' M  answer ', 'hot'); }
    // the tree
    s.frame(28, 1, 76, 23, 'lav'); s.put(30, 1, ' Tree ', 'key'); s.put(37, 1, ' List  v ', 'dim');
    s.put(30, 23, ' + everything on timetable ', 'dim');
    card(48, 2, 36, '◆ captain', 'mauve', '● 24 min', 'dim', [[t('hands out the crossings', 'répartit les traversées')], ['1 mission  4 agents', 'dim']]);
    for (let y = 6; y < 21; y++) s.put(65, y, '│', 'dim'); s.put(65, 6, '┊', 'dim');
    card(30, 7, 32, '◆ crossings', 'pink', '● 41 min', 'dim', [[t('Ferry times on every phone', 'Les horaires sur mobile')], [t('waits for timetable', 'attend timetable'), 'dim'], ['+280 -16', 'green']]); s.put(62, 9, '┄┄•', 'dim');
    card(69, 7, 33, 'timetable', answer ? 'blue' : 'red', wait, red, [...(answer ? [[fit(done, 29), 'b'], ['']] : [[t('How should I store', 'Je range les horaires'), 'b'], [t('the ferry times?', 'des ferries comment ?'), 'b']]), ['+184 -12', 'green'], ['▂▁▃▅▂▁▄▇▃▂▁▅▂▃▆▃▂▁▂', answer ? 'blue' : 'dim']]); s.put(66, 9, '┄┄┄', 'dim');
    card(30, 14, 32, 'search', 'yellow', '● 6 min', 'dim', [['change src/search/ports.ts'], ['+57 -3', 'green'], ['▁▂▅▃▂▁▃▂▅▇▅▂▁▃▅', 'blue']]); s.put(62, 16, '┄┄•', 'dim');
    card(69, 14, 33, 'tickets', 'green', '✓ ' + 'to read', 'green', [[t('Tickets kept without network', 'Les billets sans réseau')], ['+96 -4', 'green'], ['Low risk', 'dim']]); s.put(66, 16, '┄┄┄', 'dim');
    card(69, 20, 33, 'map', 'sky', '○ ' + 'rests', 'dim', [[t('The map is ready.', 'La carte est prête.'), 'dim']]); s.put(66, 21, '┄┄┄', 'dim'); s.put(65, 21, '╰', 'dim');
  }
  el.innerHTML = s.html();
}
