/* The guide beside the screen: four things to try, one sentence for each step and its
   reason. It only looks at the engine; leaving it aside changes nothing. */
import { $, site } from '../scripts/base.js';
import { Demo } from './demo.js';
import { GUIDE } from './words.js';
const Guide = (() => {
  const box = $('#guide'), E = Demo.E, done = [false, false, false, false]; let at = 0, step = 0, off = false, wrong = false, drawn = '';
  const seen = new Set(), WEB = 'web-1.4.1';
  const spike = kind => E.item?.a.id === 'search-spike' && E.item.kind === kind;
  /* The step each mission has reached, from what the screen shows. */
  const reach = [
    () => seen.has('sent:question') ? 4 : spike('question') ? (E.picks[E.line] !== undefined || E.words[E.line] || E.field ? 3 : 2) : E.win === 'messages' ? 1 : 0,
    () => seen.has('refused') ? 3 : E.given.some(g => g.id === 'search-spike' && !g.sent && g.go === 'deny') ? 3 : spike('permission') ? (E.picks[E.line] === 1 || E.words[E.line] ? 2 : 1) : 0,
    () => seen.has('merged:docs-fix') ? 5 : E.me.id !== 'docs-fix' ? (E.win === 'review' ? 1 : 0) : E.win === 'merge' ? 4 : E.win === 'end' ? 3 : E.win === 'window' ? 2 : E.win === 'review' ? 1 : 0,
    () => { const x = E.win === 'explain' && E.ex.id === WEB ? E.ex : null; return seen.has('diagram:' + WEB) && !x ? 4 : x ? (x.state === 'ask' ? 2 : 3) : seen.has('explained:' + WEB) ? 3 : E.win === 'window' && E.me.id === WEB ? 1 : 0; },
  ];
  function start(i) {
    at = i; step = 0; wrong = false; off = false; const spikeAgent = E.agent('search-spike');
    if (i === 0 && spikeAgent.ask?.kind !== 'question' || i === 1 && (seen.has('risked') || seen.has('refused')) || i === 2 && (E.agent('docs-fix').status !== 'finished' || E.agent('docs-fix').seen) || i === 3 && E.agent(WEB).seen) { const keep = [...done]; E.reset(); seen.clear(); keep.forEach((v, k) => { done[k] = v; }); }
    if (i === 3) { delete E.explained[WEB]; seen.delete('diagram:' + WEB); seen.delete('explained:' + WEB); }
    if (i === 1) { const a = E.agent('search-spike'); if (a.then) { E.given = E.given.filter(g => g.id !== a.id); E.later = []; E.asksMore(a); } }
    done[i] = false; E.stack = []; E.field = null; Demo.box.focus({ preventScroll: true }); Demo.render(); draw();
  }
  function look() {
    for (const { what, id } of E.log) { if (what === 'reset') seen.clear(); if (what === 'sent') { if (id === 'search-spike:question') seen.add('sent:question'); } else if (what === 'undo') seen.delete('sent:question'); else if (['refused', 'risked'].includes(what)) { seen.add(what); if (what === 'refused') wrong = false; } else if (id) seen.add(`${what}:${id}`); }
    if (seen.has('risked') && at === 1) wrong = true;
    const n = reach[at](), all = GUIDE.en.missions[at].steps.length; if (n >= all && !done[at]) { done[at] = true; joy(); } step = done[at] ? all : n; draw();
  }
  let joy = () => {};
  function draw() {
    const T = GUIDE[site.lang], back = at >= 2 && step === 0 && !!E.win && E.win !== 'review' && !done[at], touch = !$('#pad').hidden, key = JSON.stringify([touch, back, site.lang, at, step, off, wrong, done]); if (key === drawn) return; drawn = key; const had = box.contains(document.activeElement) ? document.activeElement.dataset.go : null;
    const item = (m, i) => {
      const on = i === at; if (!on) return `<li class="${done[i] ? 'is-done' : ''}"><button type="button" data-testid="guide-start" data-go="${i}"><span class="n" aria-hidden="true">${done[i] ? '✓' : i + 1}</span><span>${m.name}${done[i] ? `<span class="sr">, ${T.done}</span>` : ''}</span></button></li>`;
      const steps = m.steps.map(([s, why], k) => `<li class="${k < step ? 'past' : k === step ? 'now' : ''}"${k === step ? ' aria-current="step"' : ''}><p>${back && k === 0 ? T.first + ' ' : ''}${s}</p>${k === step ? `<p class="why">${why}</p>` : ''}</li>`).join('');
      return `<li class="on${done[i] ? ' is-done' : ''}"><h3><span class="n" aria-hidden="true">${done[i] ? '✓' : i + 1}</span>${m.name}</h3>${wrong && i === 1 ? `<p class="end">${m.wrong}</p>` : `<ol class="steps">${steps}</ol>`}${done[i] ? `<p class="end">${m.end}</p>` : ''}${done[i] && i < 3 ? `<button type="button" class="go" data-testid="guide-next" data-go="${i + 1}">${T.next}</button>` : done[i] || wrong && i === 1 ? `<button type="button" class="go" data-testid="guide-again" data-go="${i}">${T.again}</button>` : ''}</li>`;
    };
    /* A finger touches a button where a hand presses a key. */
    const said = h => !touch ? h : h.replace(/\bPress (?=<kbd>)/g, 'Tap ').replace(/\bpress (?=<kbd>)/g, 'tap ').replace(/Appuyez sur (?=<kbd>)/g, 'Touchez ').replace(/appuyez sur (?=<kbd>)/g, 'touchez ');
    const near = h => h.replace(/<kbd>[^<]*<\/kbd>[.,:]/g, '<span class="nb">$&</span>');
    box.innerHTML = near(said(`<div class="ghead"><h2>${T.title}</h2><p>${done.every(Boolean) ? T.all : T.sub}</p></div><ol class="missions">${T.missions.map(item).join('')}</ol><p class="hint">${touch ? T.byHand : T.hint} <span>${T.english}</span></p><button type="button" class="reset" data-testid="guide-reset" data-go="reset">${T.reset}</button>`));
    if (had !== null) (box.querySelector(`[data-go="${had}"]`) ?? box.querySelector('button'))?.focus({ preventScroll: true });
    if (box._said !== `${at}.${step}` && step) { box._said = `${at}.${step}`; }
  }
  box.addEventListener('click', e => { const b = e.target.closest('[data-go]'); if (!b) return; if (b.dataset.go === 'reset') { done.fill(false); seen.clear(); at = 0; wrong = false; E.reset(); Demo.box.focus({ preventScroll: true }); Demo.render(); } else start(+b.dataset.go); });
  /* The person takes the keyboard in the middle of the playback: the mission that can still
     be done comes first. */
  function meet() {
    seen.clear(); wrong = false; done.fill(false); const s = E.agent('search-spike');
    at = s.ask?.kind === 'question' ? 0 : s.ask?.kind === 'permission' ? 1 : E.agent('docs-fix').status === 'finished' ? 2 : 3; if (E.given.some(g => g.line === 'search-spike:question' && !g.sent)) { at = 0; seen.add('sent:question'); }
    drawn = ''; look();
  }
  Demo.taken.push(on => { if (on) meet(); }); Demo.after.push(() => { if (Demo.hand) look(); }); Demo.box.setAttribute('aria-label', GUIDE[site.lang].screen); draw();
  return { onjoy: f => { joy = f; }, state: () => ({ at, step, done: [...done], wrong }) };
})();
