// The real screens of a page (site/stills.mjs). Without this, a picture is a link to its whole screen.
// With it, the whole screen opens over the page at a size that can be read, is moved inside its frame,
// and a button, Escape or a click beside it goes back to the page.
const french = document.documentElement.lang.startsWith('fr');
const WORDS = french ? ['Revenir à la page', "L'écran entier"] : ['Back to the page', 'The whole screen'];
let large = null;

function open(link) {
  if (!large) {
    large = Object.assign(document.createElement('dialog'), { className: 'still-large' });
    large.setAttribute('aria-label', WORDS[1]);
    large.innerHTML = '<form method="dialog"><button></button></form><div tabindex="0"><img alt=""></div>';
    large.querySelector('button').textContent = WORDS[0];
    large.addEventListener('click', (event) => { if (event.target === large) large.close(); });
    document.body.append(large);
  }
  const small = link.querySelector('img'), picture = large.querySelector('img');
  picture.alt = small.alt; picture.src = link.href;
  picture.onload = () => { picture.style.width = `${Math.round(picture.naturalWidth * 0.75)}px`; };
  large.showModal();
}

for (const link of document.querySelectorAll('a.still')) link.addEventListener('click', (event) => {
  if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || !HTMLDialogElement.prototype.showModal) return;
  event.preventDefault(); open(link);
});
