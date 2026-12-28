// The birds of the page "The birds, state by state" (site/birds.mjs). Those in the window move
// together; one button stops them all. A picture is there first, and the frames of a bird are
// asked for when it comes into the window.
const calm = matchMedia('(prefers-reduced-motion: reduce)');
const gallery = document.querySelector('.birds-gallery'), button = gallery.querySelector('.birds-bar button');
const birds = [...gallery.querySelectorAll('.bird[data-frames]')], seen = new Set();
let quiet = calm.matches || Boolean(navigator.connection?.saveData);

function load(bird) {
  if (bird.film) return;
  const { frames, count } = bird.dataset, image = new Image();
  bird.film = document.createElement('span'); bird.film.className = 'bird-film'; bird.film.setAttribute('aria-hidden', 'true');
  bird.film.style.cssText = `background-image: url("${frames}"); background-size: ${count * 100}% 100%; animation-duration: ${count / 10}s; animation-timing-function: steps(${count}, jump-none)`;
  /* Over the picture once it is there, so that nothing blinks. */
  image.onload = () => bird.append(bird.film); image.src = frames;
}
function show() {
  for (const bird of birds) { const moves = !quiet && seen.has(bird); if (moves) load(bird); bird.toggleAttribute('data-moves', moves); }
  const [word, name] = (quiet ? button.dataset.play : button.dataset.pause).split('|');
  button.textContent = word; button.setAttribute('aria-label', name);
}
if (birds.length) {
  button.hidden = false;
  button.addEventListener('click', () => { quiet = !quiet; show(); });
  calm.addEventListener('change', () => { quiet = calm.matches; show(); });
  const watch = new IntersectionObserver((entries) => { for (const { target, isIntersecting } of entries) seen[isIntersecting ? 'add' : 'delete'](target); show(); });
  for (const bird of birds) watch.observe(bird);
  show();
}
