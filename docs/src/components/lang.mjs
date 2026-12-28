import { BASE } from '../../site/pages.mjs';

/** The language of a page, from its address: the French pages are under `fr/`. */
export const langOf = (url) => (url.pathname.startsWith(`${BASE}fr/`) ? 'fr' : 'en');
/** The address of the same page in the other language. */
export const inLang = (url, lang) => { const rest = url.pathname.slice(BASE.length).replace(/^fr\//, '').replace(/^404.*/, ''); return BASE + (lang === 'fr' ? 'fr/' : '') + rest; };
