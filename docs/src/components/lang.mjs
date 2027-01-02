import { BASE, englishOnly } from '../../site/pages.mjs';

/** The language of a page, from its address: the French pages are under `fr/`. */
export const langOf = (url) => (url.pathname.startsWith(`${BASE}fr/`) ? 'fr' : 'en');
const rest = (url) => url.pathname.slice(BASE.length).replace(/^fr\//, '');
/** The address of the same page in the other language, or nothing for a page that is only in English. */
export const inLang = (url, lang) => (lang === 'fr' && englishOnly(rest(url)) ? undefined : BASE + (lang === 'fr' ? 'fr/' : '') + rest(url));
