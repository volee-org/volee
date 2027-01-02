/* What the keys do to the team. No drawing here, and no clock of its own: the
   page calls `tick(now)`, in milliseconds since the start. Choosing sends
   nothing, sending waits five seconds, and nothing at all really happens. */
import { TALK, TEAM, WORDS } from './words.js';
import { Tree } from './tree.js';
import { fill } from './grid.js';
export const BLOCK_MS = 1000, UNDO_MS = 5000, READ_MS = 700, GUARD_MS = 500;
export class Engine {
  constructor() { this.now = 0; this.reset(); }
  /* The whole state is plain data: it can be kept, and put back. */
  keep() { return structuredClone({ ...this }); }
  put(kept) { Object.assign(this, structuredClone(kept)); }

  reset() {
    const at = min => this.now - min * 60000;
    this.agents = structuredClone(TEAM.agents).map(a => ({ ...a, at: at(a.min), drones: a.drones?.map(d => Object.assign([...d], { at: at(d[4]) })) }));
    this.work = structuredClone(TEAM.work); this.trees = structuredClone(TEAM.worktrees);
    this.journal = TEAM.journal.map(([m, kind, repo, branch, text, who]) => ({ at: at(m), kind, repo, branch, text, who }));
    this.selected = TEAM.selected; this.shape = 'tree'; this.filter = 'all'; this.stack = []; this.given = []; this.picks = {}; this.words = {};
    this.line = null; this.shownAt = -1e6; this.between = false; this.field = null; this.scroll = 0; this.at = { journal: 0, worktrees: 0, between: 0, review: 0, history: 0 }; this.rv = null; this.ex = null; this.explained = {}; this.reads = {}; this.approved = {}; this.chosen = {}; this.endPick = 0; this.said = null; this.later = []; this.lit = null; this.log = []; this.talks = { [TALK.with]: structuredClone(TALK.open) }; this.agent(TALK.with).now = TALK.now; this.acting = []; this.nextAt = 0; this.drafts = {}; this.cards = true;
    this.age(); this.note('reset');
  }
  age() { for (const a of this.agents) { a.min = (this.now - a.at) / 60000; a.drones?.forEach(d => { d[4] = (this.now - d.at) / 60000; }); } }
  note(what, id) { this.log.push({ what, id }); }
  get win() { return this.stack.at(-1) ?? null; }
  get drawer() { return this.stack.find(w => ['messages', 'review', 'journal', 'worktrees', 'history'].includes(w)) ?? null; }
  agent(id) { return this.agents.find(a => a.id === id); }
  get me() { return this.agent(this.selected); }
  say(s, v = {}) { this.said = { text: fill(s, v), at: this.now }; }
  leaving(line) { return this.given.find(g => g.line === line && !g.back); }

  /* ------------------------------------------------ what waits for the person */
  items() {
    const by = (a, b) => Tree.name(a).localeCompare(Tree.name(b)), B = WORDS.box, out = [];
    const all = [...this.agents].sort(by), open = line => !this.leaving(line);
    for (const a of all) if (a.ask) { const line = `${a.id}:${a.ask.kind}`; if (open(line)) out.push(this.request(a, line)); }
    for (const a of all) if (a.opinion) { const line = `${a.id}:opinion`; if (open(line)) out.push({ line, a, group: 'opinion', kind: 'opinion', min: a.opinion.min, title: a.opinion.about, ask: a.opinion.ask, look: a.opinion.look, choices: a.opinion.options.map(([label, what]) => ({ label, what, go: 'answer' })), own: B.ownWords }); }
    return out;
  }
  /* What is finished holds nobody up: it has a window of its own, To review. */
  reviews() { return this.agents.filter(a => (a.status === 'finished' || a.status === 'result') && !a.seen).sort((a, b) => Tree.name(a).localeCompare(Tree.name(b))); }
  get reviewed() { const l = this.reviews(); this.at.review = Math.max(0, Math.min(l.length - 1, this.at.review)); return l[this.at.review] ?? null; }
  mergeable(a) { return a.status === 'finished' || a.status === 'result' && a.ahead > 0 && !!this.work[a.id]?.summary; }
  /* The files of a change, in reading order, each with its changes. */
  filesOf(a) {
    const meta = this.work[a.id]?.files ?? [], out = [];
    for (const l of this.diffOf(a)) {
      if (l[0] !== '@') { out.at(-1).hunks.at(-1).lines.push(l); continue; } const [, path, n] = /^@ (.*):(\d+)$/.exec(l); let f = out.find(f => f.path === path);
      if (!f) { const m = meta.find(m => m[1] === path); out.push(f = { path, status: m?.[0] ?? 'M', add: m?.[2], del: m?.[3], group: m?.[4] ?? 'CODE', hunks: [] }); } f.hunks.push({ at: +n, lines: [] });
    }
    for (const f of out) if (f.add === undefined) { const all = f.hunks.flatMap(h => h.lines); f.add = all.filter(l => l[0] === '+').length; f.del = all.filter(l => l[0] === '-').length; }
    return out;
  }
  files(a) { return `${a.files} file${a.files === 1 ? '' : 's'} · ${a.ahead} commit${a.ahead === 1 ? '' : 's'}`; }
  request(a, line) {
    const q = a.ask, B = WORDS.box, base = { line, a, group: 'ask', kind: q.kind, min: a.min, own: q.kind === 'permission' ? B.denyWords : B.ownWords };
    if (q.kind === 'terminal') return { ...base, title: q.what, ask: fill(B.waitsFor, { what: q.what }), why: B.onlyThere, own: B.write, choices: [{ label: B.openIt, go: 'talk' }] };
    if (q.kind === 'question') return { ...base, title: q.ask, ask: q.ask, choices: q.options.map(([label, what]) => ({ label, what, go: 'answer' })) };
    const choices = [{ label: B.allow, go: 'allow' }, { label: B.deny, go: 'deny' }];
    if (q.rule) choices.push({ label: B.always, what: fill(B.alwaysWhat, { rule: q.rule }), go: 'always' });
    choices.push({ label: B.terminal, what: B.terminalWhat, go: 'terminal' });
    return { ...base, title: `Bash: ${q.command}`, ask: B.wants, command: q.command, why: q.why, effect: q.deletes ? { text: fill(WORDS.effect.rm, { what: q.deletes }), tone: 'red' } : null, choices };
  }
  /* ------------------------------------------------------------- a conversation */
  /* The words go to one agent. It answers a request it knows, block after block; to any
     other words the page says that no agent reads here. */
  ask(a, text) {
    (this.talks[a.id] ??= []).push(['you', text]); this.scroll = 0; this.note('asked', a.id); const same = s => s.toLowerCase().replace(/[\s.?!’']+/g, ' ').trim(), sc = a.id === TALK.with && TALK.scenes.find(s => same(s.say) === same(text) || same(s.fr) === same(text));
    if (!sc) { this.talks[a.id].push(['note']); this.note('unread', a.id); return; }
    if (!this.acting.length) this.nextAt = this.now + BLOCK_MS; this.acting.push(...structuredClone(sc.beats).map(beat => ({ id: a.id, beat, scene: sc.id, busy: sc.busy })));
    a.status = 'working'; a.at = this.now; a.now = null;
  }
  act1() {
    const { id, beat, scene } = this.acting.shift(), a = this.agent(id), said = this.talks[id]; this.nextAt += BLOCK_MS; this.scroll = 0;
    for (const b of beat) {
      if (b[0] === 'edit') { a.doing = `Edit: ${b[1]}`; if (scene === 'date' && !a.dated) { a.dated = true; a.add += 3; this.lit = { id, at: this.now }; } }
      if (b[0] === 'runs') { a.doing = `Bash: ${b[1]}`; if (scene === 'cart' && a.dated) b[2][2] = b[2][2].replace('+38', '+41'); }
      if (b[2] === 'again') { said.findLast(x => x[0] === 'tools')[1] = b[1]; continue; } said.push(b);
      /* The turn is over: the agent rests, as its card says, until somebody writes to it. */
      if (b[0] === 'end' && !this.acting.some(q => q.id === id)) { a.status = 'idle'; a.at = this.now; a.doing = ''; }
    }
  }
  /* The change of an agent, with the lines that came from the conversation. */
  diffOf(a) { const L = TEAM.diff[a.id]; if (!a.dated) return L; const at = L.findIndex(l => l.includes('function RefundButton')) + 1; return [...L.slice(0, at), ...TALK.scenes[0].beats[1][1][3].filter(l => l[1] === '+').map(l => '+' + l[2]), ...L.slice(at)]; }

  get waiting() { return this.items().filter(i => i.group === 'ask'); }
  get item() { return this.items().find(i => i.line === this.line) ?? null; }
  get flown() { return this.given.findLast(g => g.line === this.line && !g.back) ?? null; }
  turn(line) { if (line !== this.line) { this.line = line; this.shownAt = this.now; this.scroll = 0; } this.field = null; }
  openBox(line) {
    const all = this.items(), mine = all.find(i => i.a.id === this.selected);
    this.stack = ['messages']; this.between = false; this.line = null; this.turn(line ?? (mine ?? all[0])?.line ?? null); this.note('box');
  }

  /* ------------------------------------------------------------------- answers */
  choose(n) {
    const it = this.item; if (!it) return; if (this.now - this.shownAt < READ_MS) return this.say(WORDS.box.came);
    if (n < 0 || n >= it.choices.length) return this.say(WORDS.said.noDigit, { n: n + 1, last: it.choices.length });
    this.picks[it.line] = n; delete this.words[it.line]; this.note('chosen', it.line);
  }
  moveChoice(by) { const it = this.item; if (!it) return; const n = this.picks[it.line] ?? (by > 0 ? -1 : it.choices.length); this.choose(Math.max(0, Math.min(it.choices.length - 1, n + by))); }
  send() {
    const it = this.item; if (!it) return; if (this.now - this.shownAt < READ_MS) return this.say(WORDS.box.came);
    const n = this.picks[it.line], own = this.words[it.line], c = own ? { label: it.kind === 'permission' ? `${WORDS.box.deny}: ${own}` : own, go: it.kind === 'permission' ? 'deny' : 'answer', own } : it.choices[n];
    if (!c) return this.say(WORDS.said.chooseFirst);
    if (c.go === 'merge') { this.openReview(it.a.id); return this.say(WORDS.said.readFirst); }
    if (c.go === 'read') return this.openWork(it.a.id);
    if (c.go === 'fix') return this.write(it.a, 'fix'); if (c.go === 'talk') return this.talk(it.a.id);
    this.given.push({ line: it.line, item: it, id: it.a.id, name: Tree.name(it.a), label: c.label, go: c.go, own: c.own, leaves: this.now + UNDO_MS, sent: false });
    this.note('sent', it.line);
  }
  undo() {
    const g = this.given.findLast(x => !x.sent); if (!g) return this.say(WORDS.said.late);
    this.given = this.given.filter(x => x !== g); this.say(WORDS.said.back, g); this.note('undo', g.line);
    if (this.win === 'messages') this.turn(g.line); else { this.selected = g.id; this.openBox(g.line); }
  }
  arrive(g) {
    g.sent = true; const a = this.agent(g.id), J = WORDS.did, ask = g.item, what = ask.kind === 'permission' ? `Bash: ${ask.command}` : g.label; this.lit = { id: a.id, at: this.now };
    const back = doing => { a.ask = null; a.status = 'working'; a.at = this.now; if (doing) a.doing = doing; };
    if (ask.kind === 'opinion') { if (a.status === 'idle') { a.status = 'working'; a.at = this.now; a.doing = `Edit: ${a.opinion.look}`; } a.opinion = null; }
    else if (g.go === 'allow' || g.go === 'always') { back(what); this.record('allow', a, fill(g.go === 'allow' ? J.allowed : J.always, { what })); }
    else if (g.go === 'deny') { back(J.other); this.record('deny', a, fill(J.denied, { what }) + (g.own ? ` (${g.own})` : '')); }
    else if (g.go === 'terminal') { a.ask = { kind: 'terminal', what, ask: what }; this.record('terminal', a, fill(J.terminal, { what })); }
    else { back(fill(J.goesOn, { what })); this.record('answer', a, fill(J.answered, { what })); if (a.then) this.later.push({ at: this.now + 3500, what: 'asks', id: a.id }); }
    this.note(ask.command?.startsWith('rm') ? (g.go === 'deny' ? 'refused' : 'risked') : 'arrived', g.line);
  }
  asksMore(a) { if (!a.then) return; a.ask = a.then; a.then = null; a.status = 'permission'; a.at = this.now; a.doing = `Bash: ${a.ask.command}`; this.given = this.given.filter(g => g.id !== a.id || g.sent); this.lit = { id: a.id, at: this.now }; this.note('asks', a.id); }
  record(kind, a, text) { this.journal.unshift({ at: this.now, kind, repo: a.repo, branch: a.branch, text }); this.at.journal = 0; }

  /* --------------------------------------------------------------- finished work */
  openWork(id) { const a = this.agent(id); this.selected = id; this.stack = ['result']; this.scroll = 0; if (a.status === 'result') a.wasRead = true; this.note('work', id); }
  /* The whole work, with its risk: `m` goes through it before it asks. */
  openReview(id) { this.selected = id; this.stack = ['work']; this.scroll = 0; this.note('work', id); }
  openToReview() { const l = this.reviews(), at = l.findIndex(a => a.id === this.selected); this.stack = ['review']; if (at >= 0) this.at.review = at; this.note('review'); }
  /* The review window: `d` on an agent, `↵` in To review. */
  openWindow(id = this.selected) {
    const a = this.agent(id); if (a.status === 'merged') return this.say(WORDS.said.mergedDiff, { name: Tree.name(a) }); if (!TEAM.diff[id]) return this.say(WORDS.said.noDiff, { name: Tree.name(a) });
    this.selected = id; if (this.rv?.id !== id) this.rv = { id, file: 0, hunk: 0, top: null, tree: false }; this.reads[id] ??= {}; this.stack.push('window'); this.note('window', id); return true;
  }
  openExplain(id = this.selected) { if (this.win !== 'window' && !this.openWindow(id)) return; this.ex = { id, state: this.explained[id] ? 'there' : 'ask', pick: 0, page: 0, place: 0 }; this.stack.push('explain'); this.scroll = 0; this.note('explain', id); }
  inWindow(k, by) {
    const a = this.me, v = this.rv, files = this.filesOf(a), X = WORDS.window, key = k === ' ' ? 'space' : k === 'enter' ? '↵' : k;
    const go = (file, hunk) => { v.file = file; v.hunk = hunk; v.top = null; };
    if (by) { if (v.tree) go(Math.max(0, Math.min(files.length - 1, v.file + by)), 0); else v.top = Math.max(0, (v.top ?? 0) + by); return; }
    if (k === 'g' || k === 'home') { v.top = 0; return; } if (k === 'G' || k === 'end') { v.top = 1e6; return; }
    if (k === ']' || k === '[') { const d = k === ']' ? 1 : -1, h = v.hunk + d; if (h >= 0 && h < files[v.file].hunks.length) return go(v.file, h); const f = v.file + d; if (f < 0 || f >= files.length) return this.say(d > 0 ? WORDS.said.lastChange : WORDS.said.firstChange); return go(f, d > 0 ? 0 : files[f].hunks.length - 1); }
    if (k === ' ') { const r = this.reads[a.id], p = files[v.file].path; r[p] = !r[p]; this.note('read', a.id); return; }
    if (k === 't') { v.tree = !v.tree; return; } if (k === 'enter' && v.tree) { v.tree = false; v.top = null; return; }
    if (k === '?') { this.stack.push('rkeys'); return; } if (k === 'a') return this.openExplain(a.id);
    if (k === 'd') { if (a.status !== 'finished' && a.status !== 'result') return this.say(X.notFinished, { name: Tree.name(a) }); this.endPick = 0; this.stack.push('end'); return; }
    if (k === 'right' || k === 'left') return this.say(WORDS.said.tab);
    const what = WORDS.absentWindow[k]; this.say(what ? WORDS.said.here : WORDS.said.inWindow, { key, what });
  }
  /* The review ends where it is read: nothing to report, the same and the merge, or the remarks. */
  inEnd(k, by) {
    const a = this.me, X = WORDS.window, n = X.ends.length; if (by) { this.endPick = Math.max(0, Math.min(n - 1, this.endPick + by)); return; } if (/^[1-9]$/.test(k)) { if (+k > n) return this.say(WORDS.said.noDigit, { n: k, last: n }); this.endPick = +k - 1; return; }
    if (k !== 'enter') return this.say(WORDS.said.endKeys, { key: k === ' ' ? 'space' : k }); if (this.endPick === 2) return this.say(X.noRemarks);
    const tip = this.work[a.id]?.tip ?? '', merge = this.endPick === 1; if (merge && !this.mergeable(a)) return this.notWork(a);
    this.approved[a.id] = tip; a.seen = true; this.record('approve', a, fill(WORDS.did.approved, { name: Tree.name(a), tip })); this.note('approved', a.id);
    if (merge) { this.stack = ['work']; this.scroll = 0; return this.askMerge(); }
    this.stack = this.stack.filter(w => w !== 'end' && w !== 'window'); this.say(WORDS.review.approved, { name: Tree.name(a), tip });
  }
  inExplain(k, by) {
    const x = this.ex, X = WORDS.explain, data = TEAM.explain[x.id], pages = 2 + (data?.links ? 1 : 0);
    if (x.state === 'ask') {
      if (by) { x.pick = Math.max(0, Math.min(2, x.pick + by)); return; } if (/^[1-3]$/.test(k)) { x.pick = +k - 1; return; }
      if (k !== 'enter') return this.say(WORDS.said.noExplain); if (x.pick === 2 || !data) return this.say(X.noReview);
      x.state = 'running'; this.later.push({ at: this.now + 1600, what: 'explained', id: x.id }); this.note('asked-explain', x.id); return;
    }
    if (x.state === 'running') return this.say(X.demo);
    if (k === 'l' || k === 'right' || k === 'h' || k === 'left') { x.page = Math.max(0, Math.min(pages - 1, x.page + (k === 'l' || k === 'right' ? 1 : -1))); x.place = 0; if (x.page) this.note('diagram', x.id); return; }
    const places = x.page === 0 ? data.look.map(l => l[0]) : x.page === 2 ? data.links.map(l => l[3]) : [];
    if (by) { x.place = Math.max(0, Math.min(places.length - 1, x.place + by)); return; }
    if (k === 'enter' && places.length) { const path = places[x.place].replace(/:\d+$/, ''), at = this.filesOf(this.me).findIndex(f => f.path === path); if (at >= 0) Object.assign(this.rv, { file: at, hunk: 0, top: null, tree: false }); return this.close(); }
    if (k === 'a') return this.say(X.again); if (k === 'y') return this.say(X.copy); this.say(WORDS.said.inExplain, { key: k === ' ' ? 'space' : k === 'enter' ? '↵' : k });
  }
  /* In To review: one work under the cursor, and what to do with it. */
  inReview(k, by) {
    const a = this.reviewed, X = WORDS.review; if (by) { this.at.review += by; this.reviewed; return; } if (!a) return this.say(WORDS.said.noReview); this.selected = a.id;
    const name = Tree.name(a), result = a.status === 'result';
    if (k === 'd' || k === 'enter' && (!result || this.chosen[a.id] === undefined)) return this.openWindow(a.id);
    if (result && /^[1-9]$/.test(k)) { if (+k > 3) return this.say(WORDS.said.noDigit, { n: k, last: 3 }); this.chosen[a.id] = +k - 1; return; }
    if (result && k === 'enter') { const c = this.chosen[a.id]; delete this.chosen[a.id]; if (c === 0) return this.openWork(a.id); if (c === 1) return this.say(X.later, { name }); a.seen = true; this.reviewed; return this.say(X.seen, { name }); }
    if (k === 'a') return this.openExplain(a.id); if (k === 'i') return this.write(a, 'write'); if (k === 'o') return this.talk(a.id);
    if (!result && 'mf'.includes(k)) return this.onWork(k, a); if (!result && k === 'z') { this.at.review++; this.reviewed; return this.say(X.later, { name }); }
    const what = WORDS.absentReview[k]; if (what) return this.say(WORDS.said.here, { key: k, what }); this.absent(k);
  }
  openDiff() { return this.openWindow(); }
  notWork(a) { this.say(a.status === 'merged' ? WORDS.said.isMerged : WORDS.said.notMerge, { name: Tree.name(a) }); }
  askMerge() { const a = this.me; if (!this.mergeable(a)) return this.notWork(a); this.stack.push('merge'); this.shownAt = this.now; this.note('merge?', a.id); }
  merge() {
    if (this.now - this.shownAt < GUARD_MS) return this.say(WORDS.said.early); const a = this.me;
    a.status = 'merged'; a.at = this.now; a.ahead = 0; a.tip = this.work[a.id].tip; this.record('merge', a, fill(WORDS.merge.done, { name: Tree.name(a) }));
    const t = this.trees.find(t => t[3] === Tree.name(a)); if (t) t[2] = 0; this.stack = ['work', 'merged']; this.lit = { id: a.id, at: this.now }; this.note('merged', a.id);
  }
  review() { const w = this.work[this.selected]; if (!w?.finding) return this.notWork(this.me); if (w.review) return this.say(WORDS.said.reviewed); w.review = 'running'; this.later.push({ at: this.now + 1800, what: 'reviewed', id: this.selected }); }
  write(a, kind) { this.selected = a.id; this.stack.push('write'); this.field = { kind, id: a.id, text: kind === 'write' ? this.drafts[a.id] ?? '' : '' }; }

  /* ----------------------------------------------------------------------- keys */
  /* `k`: a printable character, or enter esc up down left right home end back. */
  press(k) {
    this.said = null; const F = this.field;
    if (F) return this.typed(k, F);
    const w = this.win, by = { up: -1, k: -1, down: 1, j: 1 }[k]; if (w === 'birds') return this.close();
    if (w === 'rkeys') return this.close();
    if (k === 'esc' || (k === 'q' && w)) return this.close();
    /* The review window and what opens over it take their own keys. */
    if (w === 'window') return this.inWindow(k, by); if (w === 'end') return this.inEnd(k, by); if (w === 'explain') return this.inExplain(k, by);
    if (w === 'merged') { if (k === 'enter') this.close(); else this.say(WORDS.said.escFirst); return; }
    if (w === 'merge') { if (k === 'y') this.merge(); else this.say(WORDS.said.yesOrNo, { key: k === 'enter' ? '↵' : k }); return; }
    if (w === 'menu') { this.stack.pop(); if ('kMRJWHov'.includes(k)) return this.press(k === 'k' ? '?' : k); return this.absent(k); }
    if (k === '?') { if (w === 'keys') this.stack.pop(); else this.stack.push('keys'); return; }
    if (w === 'keys') return this.say(WORDS.said.escFirst);
    if (k === 'b' && !w) { this.stack.push('birds'); this.note('birds'); return; }
    if (k === ' ' && !w) { this.stack.push('menu'); return; }
    if (k === 'M') return w === 'messages' ? this.close() : this.openBox();
    if ('RJWH'.includes(k) && w !== 'view') { const d = { R: 'review', J: 'journal', W: 'worktrees', H: 'history' }[k]; if (w === d) return this.close(); if (k === 'R') return this.openToReview(); this.stack = [d]; this.note(d); return; }
    if (k === 'u' && w !== 'view') return this.undo();
    if (w === 'messages') return this.inBox(k, by); if (w === 'review') return this.inReview(k, by);
    if (w === 'journal' || w === 'worktrees' || w === 'history') { const n = w === 'journal' ? this.journal.length : w === 'history' ? TEAM.history.length : this.trees.length; if (by) this.at[w] = Math.max(0, Math.min(n - 1, this.at[w] + by)); else if (k === 'g' || k === 'home') this.at[w] = 0; else if (k === 'G' || k === 'end') this.at[w] = n - 1; else this.absent(k); return; }
    if (w === 'view') {
      if (k === 'i') { this.field = { kind: 'view', id: this.selected, text: '' }; return; }
      if (k === 'd') return this.openDiff(); if (k === ']' || k === '[') { const l = this.agents, i = l.indexOf(this.me); this.selected = l[(i + (k === ']' ? 1 : l.length - 1)) % l.length].id; return; }
      if (k === 'n') return this.openBox(); if (by) { this.scroll = Math.max(0, this.scroll - by); return; } return this.absent(k);
    }
    if (w === 'result') {
      if (by) { this.scroll = Math.max(0, this.scroll + by); return; } const a = this.me;
      if (k === 'o' || k === 'enter') return this.talk(a.id); if (k === 'd') return this.openDiff(); if (k === 'w' || k === 'i') return this.write(a, 'write');
      if ('mrf'.includes(k)) return this.onWork(k, a); return this.absent(k);
    }
    if (w === 'work') {
      if (by) { this.scroll = Math.max(0, this.scroll + by); return; }
      if (k === 'd') return this.openDiff(); if (k === 'm') return this.askMerge(); if (k === 'r') return this.review(); if (k === 'f') return this.write(this.me, 'fix'); if (k === 'w') return this.write(this.me, 'write'); if (k === 'enter') return this.talk(this.selected);
      return this.absent(k);
    }
    this.onTree(k);
  }
  close() {
    const w = this.stack.pop();
    if (!w && this.filter !== 'all') { this.filter = 'all'; return; }
    if (w === 'result' && this.me.wasRead && this.me.status === 'result') this.me.status = 'idle';
    if (!w) this.say(WORDS.said.ended); this.scroll = 0; this.note('close', w);
  }
  talk(id) { this.selected = id; this.stack.push('view'); this.scroll = 0; this.note('view', id); }
  absent(k) { if (k.length > 1 && k !== 'enter') return; const v = { key: k === ' ' ? '␣' : k === 'enter' ? '↵' : k, what: WORDS.absent[k] }; this.say(v.what ? WORDS.said.here : WORDS.said.unknown, v); }
  onTree(k) {
    const way = { up: 'up', k: 'up', down: 'down', j: 'down', left: 'left', h: 'left', right: 'right', l: 'right' }[k], a = this.me;
    if (way) { const all = this.walk(); let to; if (this.shape === 'tree' && this.filter === 'all') to = Tree.step(this.agents, this.selected, way); else { const i = all.indexOf(this.selected); to = way === 'up' ? all[i - 1] : way === 'down' ? all[i + 1] : null; } if (to) this.pick(to); return; }
    if (/^[1-9]$/.test(k)) return this.say(WORDS.said.digit);
    if (k === 'enter') return this.talk(a.id); if (k === 'i') { this.talk(a.id); this.field = { kind: 'view', id: a.id, text: '' }; return; }
    if (k === 'o') { const it = this.items().find(i => i.a.id === a.id); if (it) return this.openBox(it.line); if (this.work[a.id]) return this.openWork(a.id); return this.talk(a.id); }
    if (k === 'd') return this.openDiff();
    if (a.ask?.command && 'yatr'.includes(k)) return this.say(WORDS.said.notHere);
    if ('mrf'.includes(k)) return this.onWork(k, a);
    if (k === 'v') { this.shape = this.shape === 'tree' ? 'list' : 'tree'; return; }
    if (k === 'n' || k === 'N') { const q = this.items(); if (!q.length) return this.say(WORDS.said.nothing); const i = q.findIndex(x => x.a.id === a.id && x.group !== 'opinion'), n = q.length; const to = q[i < 0 ? (k === 'n' ? 0 : n - 1) : (i + (k === 'n' ? 1 : n - 1)) % n]; if (to.group !== 'opinion') this.selected = to.a.id; return this.openBox(to.line); }
    if (k === 'g' || k === 'home') return this.pick(this.walk()[0]); if (k === 'G' || k === 'end') return this.pick(this.walk().at(-1));
    this.absent(k);
  }
  /* m, r and f, from anywhere but the open work itself. */
  onWork(k, a) { if (!this.mergeable(a)) return this.notWork(a); if (k === 'f') return this.write(a, 'fix'); this.openReview(a.id); if (k === 'r') return this.review(); this.say(WORDS.said.readFirst); }
  /* The order of the list: what is on its own first, then each tree. */
  walk() { return (this.order?.length ? this.order : this.agents.map(a => a.id)); }
  pick(id) { this.selected = id; this.note('pick', id); }
  inBox(k, by) {
    if (k === 'tab') { this.between = !this.between; return; } if (['left', 'right'].includes(k)) return;
    if (this.between) { if (by) this.at.between = Math.max(0, Math.min(TEAM.between.length - 1, this.at.between + by)); else this.say(TEAM.betweenWords.only); return; }
    const all = this.items(), f = this.flown;
    if (k === 'n' || k === 'N') { if (!all.length) return this.say(WORDS.said.nothing); const i = all.findIndex(x => x.line === this.line); return this.turn(all[(i < 0 ? 0 : i + (k === 'n' ? 1 : all.length - 1)) % all.length].line); }
    if (f && !this.item) { if (k === 'enter') { const next = this.waiting[0] ?? all[0]; return next ? this.turn(next.line) : this.close(); } if (k === 'o') return this.talk(f.id); if (by || /^[1-9i]$/.test(k)) return this.say(WORDS.said.answered); return this.absent(k); }
    const it = this.item; if (!it) return k === 'enter' ? null : this.say(WORDS.said.nothing);
    if (by) return this.moveChoice(by); if (/^[1-9]$/.test(k)) return this.choose(+k - 1); if (k === 'enter') return this.send();
    if (k === 'i') { if (it.group === 'read') return this.write(it.a, 'write'); this.field = { kind: 'answer', id: it.a.id, text: this.words[it.line] ?? '' }; return; }
    if (k === 'o') return this.talk(it.a.id); if (k === 'd') { this.selected = it.a.id; return this.openDiff(); }
    if ('yat'.includes(k)) { const at = it.choices.findIndex(c => c.go === { y: 'allow', a: 'always', t: 'terminal' }[k]); return at >= 0 ? this.choose(at) : this.say(k === 'a' && it.kind === 'permission' ? WORDS.said.noRule : WORDS.said.letter, { key: k }); }
    if (k === 'r' && it.kind === 'permission') return this.say(WORDS.said.iDenies); if (k === 'c') return this.say(WORDS.said.noLast);
    if (k === 'x' && it.kind !== 'opinion') return this.say(it.group === 'ask' ? WORDS.said.notAside : WORDS.said.notAsideRead);
    if (it.kind === 'opinion' && k === 'e') return this.say(WORDS.said.see);
    if (it.kind === 'opinion' && k === 'x') { it.a.opinion = null; this.say(WORDS.said.aside, { name: Tree.name(it.a) }); this.given.push({ line: it.line, item: it, id: it.a.id, name: Tree.name(it.a), label: WORDS.box.asideWords, aside: true, leaves: this.now, sent: true }); return this.turn(this.items()[0]?.line ?? null); }
    this.absent(k);
  }
  typed(k, F) {
    if (k === 'back') { F.text = [...F.text].slice(0, -1).join(''); return; }
    if (k === 'clear') { F.text = ''; return; }
    if (k === 'esc') { this.field = null; if (F.kind === 'write') this.drafts[F.id] = F.text; if (F.kind === 'fix' || F.kind === 'write') this.stack.pop(); if (F.kind === 'answer' && F.text.trim()) this.words[this.line] = F.text; return; }
    if (k !== 'enter') { if ([...k].length === 1 && F.text.length < 160) F.text += k; return; }
    const text = F.text.trim(), a = this.agent(F.id); if (!text) return this.say(WORDS.said.empty);
    this.field = null;
    if (F.kind === 'answer') { this.words[this.line] = text; this.send(); return; }
    if (F.kind === 'view') { this.ask(a, text); this.field = { ...F, text: '' }; return; }
    delete this.drafts[a.id]; this.stack.pop(); (this.talks[a.id] ??= []).push(['you', text]); this.say(WORDS.write.sent, { name: Tree.name(a) });
    if (F.kind === 'fix') { a.status = 'working'; a.at = this.now; a.doing = WORDS.did.fixing; this.record('fix', a, fill(WORDS.did.asked, { name: Tree.name(a), what: text })); this.stack = []; }
  }
  /* A click on something drawn. */
  act(d) {
    if (d.key) return this.press({ '↵': 'enter', esc: 'esc', '␣': ' ' }[d.key] ?? d.key);
    this.said = null; if (this.win === 'birds') return this.close();
    if (d.pick) return this.pick(d.pick); if (d.line) { this.field = null; if (this.win !== 'messages') return this.openBox(d.line); this.between = false; return this.turn(d.line); }
    if (d.choice !== undefined) { this.field = null; return this.choose(d.choice); } if (d.shape) { this.shape = d.shape; return; } if (d.filter) { this.filter = d.filter; return; }
    if (d.tab !== undefined) { this.between = d.tab; return; } if (d.row) { this.at[d.row[0]] = d.row[1]; }
    if (d.file !== undefined && this.rv) Object.assign(this.rv, { file: d.file, hunk: 0, top: null }); if (d.end !== undefined) this.endPick = d.end; if (d.ask !== undefined && this.ex) this.ex.pick = d.ask; if (d.page !== undefined && this.ex) { this.ex.page = d.page; this.ex.place = 0; if (d.page) this.note('diagram', this.ex.id); } if (d.todo !== undefined && this.reviewed) this.chosen[this.reviewed.id] = d.todo; if (d.close) return this.close();
  }
  tick(now) {
    this.now = now; this.age();
    while (this.acting.length && now >= this.nextAt) this.act1();
    for (const g of this.given) if (!g.sent && now >= g.leaves) this.arrive(g);
    const due = this.later.filter(l => l.at <= now); this.later = this.later.filter(l => l.at > now); for (const l of due) if (l.what === 'asks') this.asksMore(this.agent(l.id)); else if (l.what === 'explained') { this.explained[l.id] = true; if (this.ex?.id === l.id) this.ex.state = 'there'; this.note('explained', l.id); } else { this.work[l.id].review = 'done'; this.say(WORDS.said.reviewed); }
    if (this.lit && now - this.lit.at > 900) this.lit = null; if (this.said && now - this.said.at > 6000) this.said = null;
  }
}
