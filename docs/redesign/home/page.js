'use strict';
start();
/* The theme of the system, as long as the reader chose none. */
matchMedia('(prefers-color-scheme: light)').addEventListener('change', e => { if (!store.get('theme')) setTheme(e.matches ? 'light' : 'dark'); });
if ($('#screen')) { Demo.begin(); Play.begin(); Pieces.begin(); Oak.begin(); Branches.begin(); Guards.begin(); Roles.begin(); Scenes.begin(); Walk.begin(); Wheel.begin(); }

/* A link to a page that is not written says so, where the reader is. */
const soon = $('#soon'), tell = on => { soon.classList.toggle('is-on', on); if (on) say($('[data-t="soon"]').textContent); };
addEventListener('click', e => { if (e.target.closest('a[data-soon]')) { e.preventDefault(); tell(true); } });
$('#soonok').addEventListener('click', () => { tell(false); if (location.hash === '#soon') history.replaceState(null, '', location.pathname); });
if (location.hash === '#soon') tell(true);
/* The page of documentation: its title, its menu on a small screen, where the reader is. */
if ($('#fold')) {
  const fold = $('#fold'), links = $$('.toc a'), parts = links.map(a => $(a.getAttribute('href')));
  const words = () => { document.title = `${$('h1').textContent} · volee`; $('#find').placeholder = $('#find').getAttribute('aria-label'); };
  words(); site.on.lang.push(words);
  fold.addEventListener('click', () => fold.setAttribute('aria-expanded', fold.getAttribute('aria-expanded') !== 'true'));
  const here = () => { const end = scrollY + innerHeight > document.documentElement.scrollHeight - 4, n = end ? parts.length - 1 : parts.findLastIndex(p => p.getBoundingClientRect().top < innerHeight * .3); links.forEach((a, i) => i === n ? a.setAttribute('aria-current', 'true') : a.removeAttribute('aria-current')); };
  here(); addEventListener('scroll', here, { passive: true }); addEventListener('resize', here); Pieces.begin();
}
