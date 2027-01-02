// The language the reader took is kept: a link to the home page leads to that one. An address
// opened on purpose never changes: nothing here sends the reader elsewhere on its own.
const KEY = 'volee-lang', BASE = import.meta.env.BASE_URL.replace(/\/?$/, '/'), home = { en: BASE, fr: `${BASE}fr/` };
const kept = () => { try { return localStorage.getItem(KEY); } catch { return null; } };
const keep = (lang) => { try { localStorage.setItem(KEY, lang); } catch { /* a private window keeps nothing */ } };

/** The language of the page that was asked for, or else the one that was taken. */
export const reads = () => (location.pathname.startsWith(home.fr) ? 'fr' : kept() ?? 'en');

/* Who reads a French page and chose nothing yet reads French. */
if (!kept() && location.pathname.startsWith(home.fr)) keep('fr');
function lead() {
  const lang = kept(); if (!home[lang]) return;
  for (const a of document.querySelectorAll('a[href]')) if (!a.closest('.lang') && Object.values(home).includes(a.getAttribute('href'))) a.setAttribute('href', home[lang]);
  for (const one of document.querySelectorAll('[data-reader]')) one.hidden = one.dataset.reader !== lang;
}
lead();
addEventListener('click', (e) => { const a = e.target.closest('.lang a[hreflang]'); if (a) keep(a.hreflang); }, true);
