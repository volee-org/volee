// The films of a page (site/films.mjs). The still picture is there first. A film is asked for when
// more than half of it is in the window, plays without sound, and stops when it leaves. One plays
// at a time. A pause holds for the whole page, until the reader plays one.
const HALF = 0.55;
const calm = matchMedia('(prefers-reduced-motion: reduce)');
const films = [...document.querySelectorAll('.film')].map((figure) => ({ figure, frame: figure.querySelector('.film-frame'), button: figure.querySelector('.film-button'), seen: 0 }));
/** Nothing starts by itself: less movement, less data, or a pause of the reader. */
let quiet = calm.matches || Boolean(navigator.connection?.saveData), now = null;

function say(film) {
  const plays = Boolean(film.video && !film.video.paused), { button } = film;
  const [word, name] = (plays ? button.dataset.pause : button.dataset.play).split('|');
  button.textContent = word; button.setAttribute('aria-label', name);
  film.figure.toggleAttribute('data-plays', plays);
}

function load(film) {
  if (film.video) return;
  const video = document.createElement('video'), from = film.frame.dataset.film;
  Object.assign(video, { muted: true, loop: true, playsInline: true, preload: 'auto' });
  video.setAttribute('aria-hidden', 'true'); // the picture under it says the same
  for (const [kind, end] of [['video/webm; codecs="av01.0.05M.08"', 'webm'], ['video/mp4', 'mp4']]) video.append(Object.assign(document.createElement('source'), { type: kind, src: `${from}.${end}` }));
  for (const change of ['play', 'pause']) video.addEventListener(change, () => say(film));
  film.video = video; film.frame.append(video);
}

function stop(film) { film?.video?.pause(); if (now === film) now = null; }
function play(film) {
  if (now !== film) stop(now);
  now = film; load(film);
  /* A browser that saves its battery may say no: the picture and the button stay. */
  film.video.play().catch(() => say(film));
}

/** The one to play: the one that plays while it is in the window, or else the one seen the most. */
function choose() {
  if (now && now.seen < HALF) stop(now);
  if (now || quiet) return;
  const [next] = films.filter((film) => film.seen >= HALF).sort((a, b) => b.seen - a.seen);
  if (next) play(next);
}

const watch = new IntersectionObserver((entries) => {
  for (const { target, intersectionRatio } of entries) films.find(({ frame }) => frame === target).seen = intersectionRatio;
  choose();
}, { threshold: [0, HALF, 0.8, 1] });

for (const film of films) {
  film.button.hidden = false;
  film.button.addEventListener('click', () => {
    if (film.video && !film.video.paused) { quiet = true; stop(film); } else { quiet = calm.matches; play(film); }
  });
  watch.observe(film.frame);
}
calm.addEventListener('change', () => { quiet = calm.matches; if (quiet) stop(now); else choose(); });
