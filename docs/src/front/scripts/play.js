/* The scroll plays the demo. The place in the page gives a number from 0 to 6, one for each
   step; Score gives the state for that number. The listener only notes that the page moved:
   one frame reads the place once.
   The screen does not jump to that state: it goes there through all the ones between, and
   gives each gesture the time to be seen. More than a step behind, it leaves out what is
   between: it goes to the start of the step the page is at. Out of sight, or after a link,
   it is there at once. */
import { $, $$, calm, say, site, still } from './base.js';
import { Demo } from '../demo/demo.js';
import { GUIDE } from '../demo/words.js';
import { Score } from '../demo/score.js';
import { Wheel } from './wheel.js';
export const Play = (() => {
  const root = document.documentElement, show = $('#demo'), stage = $('#stage'), cap = $('#cap'), goon = $('.go-on'), mark = $('#mark'), steps = $$('.score > li'), N = Score.STEPS.length, STEP = 1.1;
  const wide = matchMedia(show.dataset.wide), playing = () => root.dataset.demo === 'scroll';
  let top = 0, end = 0, y0 = 0, since = 0, going = 0, unit = 1, s = 0, n = -1, step = -1, asked = false, before = 0, late = 0, notches = false, flash = null, dim = null, width = innerWidth, height = innerHeight;

  const place = () => { const r = show.getBoundingClientRect(); top = r.top + scrollY; end = r.bottom + scrollY; unit = innerHeight * STEP; };
  const now = () => Score.near(Math.max(0, Math.min(Score.ALL, (scrollY - top) / unit)));
  function follow() {
    asked = false; if (!playing()) return; s = now(); notches = Wheel.running || Math.abs(scrollY - Wheel.put) < 2; if (Demo.hand && n >= 0) return;
    const leap = Math.abs(scrollY - y0) > innerHeight * 1.5; y0 = scrollY; if (n < 0 || leap || away() || still()) reach(Score.at(s)); else if (Score.at(s) !== n && !going) { since = Math.max(since, performance.now() - 400); going = requestAnimationFrame(chase); }
    light();
    show.classList.toggle('at-end', s > N - .15);
  }
  /* The text in evidence is the one of the step the screen shows, not of where the page is. */
  function light(to) { const done = Score.BEATS[n - 1]?.step ?? 0, next = Score.BEATS[n]?.step ?? N - 1, k = to ?? Math.min(N - 1, n === Score.at(s) ? Math.floor(s) : step === next ? next : done); if (k !== step) { step = k; steps.forEach((li, i) => li.classList.toggle('is-on', i === k)); } }
  const away = () => scrollY > end - 8 || scrollY + innerHeight < top;
  function reach(at) { const was = n; if (at === n) return; n = at; Demo.show(Score.states()[n]); if (was >= 0 && n > was) press(Score.BEATS.slice(was, n).findLast(b => b.show) ?? {}); else quiet(); point(); }
  /* How long the state before beat `b` stays, in milliseconds. What is written and what
     answers keep most of their time when the page is far ahead; the rest goes faster. */
  function hold(b, on, far) {
    if (!on) return b.type ? far ? 5 : 10 : far ? 40 : 90;
    if (b.type) return far ? 18 : 26; if (b.step === 1 && b.wait) return far ? 340 : 440; if (b.long) return b.long[far ? 0 : 1];
    return b.wait && !b.show ? far ? 40 : 120 : far ? 90 : 240;
  }
  /* Too far behind: two steps, or one whose text has left the window. Notches of a wheel come
     one after the other, so there the screen may finish the step it is at. */
  function behind() { const at = step < 0 ? 0 : step, here = Math.min(N - 1, Math.floor(s)); return Math.abs(here - at) > 1 || !notches && s > at + 1.1 && here > at; }
  /* Going down, the step starts from its beginning; going up, it is taken where the page is. */
  function leave(want, t) {
    const here = Math.min(N - 1, Math.floor(s)), first = Score.BEATS.findIndex(b => b.step === here); n = want > n ? Math.min(want, first + 1) : want; since = t; late = 0;
    quiet(); Demo.show(Score.states()[n]); point(); light(here); for (const e of Demo.box.children) e.animate([{ opacity: .1 }, { opacity: 1 }], { duration: 220, easing: 'ease-out' });
  }
  function chase(t) {
    going = 0; if (!playing() || Demo.hand || n < 0) return; const want = Score.at(s); Demo.moving(); if (away() || still()) { reach(want); return light(); }
    /* While the page still runs, wait a little: it is not at its step yet. */
    const slow = Math.abs(s - before) < .02; before = s; if (!behind()) late = 0; else { late ||= t; if (slow || t - late > 400) { leave(want, t); if (n !== want) going = requestAnimationFrame(chase); return; } }
    let at = n; while (at !== want) { const on = want > at, b = Score.BEATS[on ? at : at - 1], long = hold(b, on, Math.abs((Score.BEATS[want - 1]?.step ?? 0) - b.step) > 0); if (t - since < long) break; since = Math.max(since + long, t - 40); at += on ? 1 : -1; }
    if (at !== n) { reach(at); light(); } if (n !== want) going = requestAnimationFrame(chase);
  }
  const ask = () => { Demo.moving(); if (!asked) { asked = true; requestAnimationFrame(follow); } };
  /* The key of the gesture, for a moment, over the screen and never on its words: it takes the
     place of "Scroll to go on". */
  const quiet = () => { flash?.cancel(); dim?.cancel(); };
  function press(b) { if (!b.show) return; const [key, word] = b.show.map(w => GUIDE[site.lang].keys?.[w] ?? w); quiet(); cap.innerHTML = `<kbd>${key}</kbd>${word ? ` ${word}` : ''}`; flash = cap.animate([{ opacity: 1 }, { opacity: 1, offset: .8 }, { opacity: 0 }], 1100); dim = goon.animate([{ opacity: 0 }, { opacity: 0, offset: .99 }, { opacity: 1 }], 1100); }
  /* Before the first gesture, the name on the top line is the one of the bird. */
  function point() { const r = n === 0 && !Demo.hand ? Demo.find('search-spike 4 min') : null; mark.hidden = !r; if (r) mark.style.cssText = `left:${r.x - 5}px;top:${r.y - 1}px;width:${r.w + 10}px;height:${r.h + 3}px`; }

  /* The person has the keyboard: what is left to scroll is taken away under the screen, so
     that the page goes on at once. What is above does not move. */
  function hand(on) {
    const y = scrollY, left = on && playing() ? `calc(${(Score.far(now()) * STEP * 100).toFixed(3)}svh + 100svh)` : ''; root.style.overflowAnchor = 'none';
    if (on) show.style.height = left; show.classList.toggle('is-hand', on); show.style.height = left; mark.hidden = true; quiet(); $('#try').hidden = on; $('#back').hidden = !on;
    if (scrollY !== y) scrollTo({ top: y, behavior: 'instant' }); requestAnimationFrame(() => requestAnimationFrame(() => { root.style.overflowAnchor = ''; }));
  }
  Demo.taken.push(hand);
  function back() { hand(false); place(); if (playing()) { n = -1; Demo.show(Score.states()[Score.at(now())]); follow(); point(); } else show.classList.remove('is-open'); }
  /* The person asked for the screen: all of it comes into the window. */
  function seat() { const y = stage.getBoundingClientRect().top; if (Demo.hand && (y < -1 || Demo.box.getBoundingClientRect().bottom > innerHeight + 1)) scrollBy({ top: y, behavior: still() ? 'instant' : 'smooth' }); }
  function open() {
    if (playing()) Demo.take(); else { show.classList.add('is-open'); hand(true); Demo.E.reset(); Demo.take(); Demo.render(); }
    Demo.box.focus({ preventScroll: true }); say($('#byhand').textContent); requestAnimationFrame(seat);
  }

  function mode() {
    const was = root.dataset.demo, on = wide.matches && !calm.matches ? 'scroll' : 'still'; if (was === on && n >= 0) return;
    const li = n < 0 ? null : was === 'scroll' ? s > 0 && s < N && steps[Math.min(N - 1, Math.floor(s))] : steps.find(l => { const r = l.getBoundingClientRect(); return r.top < innerHeight * .6 && r.bottom > innerHeight * .4; });
    root.dataset.demo = on; show.classList.remove('is-open'); hand(false); n = -1; step = -1; place(); if (on === 'scroll') { Demo.show(Score.states()[0]); if (li) scrollTo({ top: top + Score.far(steps.indexOf(li)) * unit + 1, behavior: 'instant' }); follow(); } else if (li) li.scrollIntoView({ behavior: 'instant', block: 'start' });
  }
  /* A window that changes size keeps the place in the demo, not the number of pixels. */
  function resize() {
    if (innerWidth === width && innerHeight === height) return; width = innerWidth; height = innerHeight; const kept = s; mode(); place();
    if (playing() && kept > 0 && kept < N) scrollTo({ top: top + Score.far(kept) * unit, behavior: 'instant' }); ask(); requestAnimationFrame(point);
  }
  function begin() {
    place(); mode(); addEventListener('scroll', ask, { passive: true }); addEventListener('resize', resize); wide.addEventListener('change', mode); calm.addEventListener('change', mode);
    new ResizeObserver(() => { place(); ask(); }).observe(document.body); site.on.theme.push(point); document.fonts?.ready.then(() => { place(); point(); });
    $('#try').addEventListener('click', open); $('#back').addEventListener('click', () => { back(); $('#try').focus({ preventScroll: true }); });
    $('#play').addEventListener('click', e => { e.preventDefault(); place(); scrollTo({ top, behavior: 'instant' }); if (Demo.hand && playing()) back(); follow(); open(); });
  }
  return { begin, get at() { return s; }, get settled() { return !asked && !going && (Demo.hand || n === Score.at(s)); }, STEP, get beat() { return n; }, place };
})();
