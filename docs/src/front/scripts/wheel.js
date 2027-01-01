/* A mouse wheel with notches moves the page by jumps of about 100 pixels, which is too much
   at once for a page that the scroll plays. Each notch is spread over a quarter of a second
   here, over exactly the distance the browser would have gone, and nothing goes on after
   the last one.
   Everything else is left to the browser: the trackpad, the keyboard, the bar, the links, a
   wheel with a key held, a block that scrolls by itself, and whatever this cannot name for
   sure. No movement asked, or the movement paused: the browser does it all. */
import { still } from './base.js';
export const Wheel = (() => {
  const LAST = 250, root = document.documentElement;
  let from = 0, to = 0, speed = 0, start = 0, put = 0, running = 0, speedNow = 0, was = { at: -1e9, notch: false };

  /* A notch says 120 for its wheel whatever the pixels are; a trackpad says three times its
     pixels. On a Mac both say three times: there a notch is a multiple of a tenth of 40
     pixels as a number of 16 bits writes it, and a trackpad counts whole pixels. */
  function notch(e, now) {
    const d = Math.abs(e.deltaY), w = Math.abs(e.wheelDeltaY ?? 0), near = now - was.at < 400; if (e.deltaMode !== 0 || e.deltaX || !d || !w) return false;
    if (near && !was.notch) return false;
    if (Math.abs(w - 3 * d) > .5) return w % 120 === 0 || d >= 100 && (d % 100 === 0 || d % 120 === 0);
    const q = d * 65536 / 40; return Math.abs(q - Math.round(q)) < 1e-6 && (d % 1 !== 0 || near && was.notch);
  }
  /* Something between the pointer and the page that can still scroll that way. */
  function inside(e) {
    for (let n = e.target; n instanceof Element && n !== document.body && n !== root; n = n.parentElement) {
      const room = n.scrollHeight - n.clientHeight; if (room < 2 || !/auto|scroll/.test(getComputedStyle(n).overflowY)) continue;
      if (e.deltaY > 0 ? n.scrollTop < room - 1 : n.scrollTop > 0) return true;
    }
    return false;
  }
  const stop = () => { cancelAnimationFrame(running); running = 0; speedNow = 0; };
  /* From where the page is and as fast as it goes, to the place asked, without passing it. */
  function step(now) {
    if (Math.abs(scrollY - put) > 2) return stop(); // something else moved the page
    const t = Math.min(1, (now - start) / LAST), way = to - from, v = speed * LAST, u = 1 - t, y = from + way * t * t * (3 - 2 * t) + v * t * u * u;
    speedNow = (way * 6 * t * u + v * u * (1 - 3 * t)) / LAST; put = t < 1 ? y : to; scrollTo({ top: put, behavior: 'instant' }); running = t < 1 ? requestAnimationFrame(step) : 0; if (!running) speedNow = 0;
  }
  function turn(e) {
    if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey || still()) return stop();
    const now = performance.now(), is = notch(e, now); was = { at: now, notch: is }; if (!is || inside(e)) return stop();
    const most = root.scrollHeight - innerHeight, here = running ? put : scrollY, on = running && Math.sign(to - here) === Math.sign(e.deltaY) ? to : here, goal = Math.max(0, Math.min(most, on + e.deltaY));
    if (Math.abs(goal - here) < .5) return; e.preventDefault();
    /* It leaves at once and slows down, so that the wheel never feels late. */
    const way = goal - here, now1 = running && Math.sign(speedNow) === Math.sign(way) ? Math.abs(speedNow) : 0, fair = Math.abs(way) / LAST; cancelAnimationFrame(running);
    from = here; to = goal; put = scrollY; speed = Math.sign(way) * Math.min(Math.max(now1, 1.8 * fair), 3 * fair); start = now - 8; running = requestAnimationFrame(step);
  }
  return { begin() { addEventListener('wheel', turn, { passive: false }); for (const what of ['pointerdown', 'keydown', 'touchstart', 'hashchange', 'popstate']) addEventListener(what, () => { if (running) stop(); }, { capture: true, passive: true }); }, get running() { return !!running; }, /* where the last notch left the page */ get put() { return put; } };
})();
