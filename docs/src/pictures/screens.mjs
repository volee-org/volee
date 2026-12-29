// Pictures of the screen for the documentation, with the invented team of the demo. A page asks
// for one with a comment that starts with one of these keys: `<!-- PICTURE: Messages on an opinion`.
import { BASE } from '../../site/pages.mjs';
import { album } from '../front/drawn.mjs';

/* The two lines at the top and the one at the bottom speak of the demo: they are left out.
   The keys that lead to the state; a number lets that many milliseconds go by. */
const play = (keys) => (e, shoot) => { let now = 1; e.tick(now); shoot(); for (const k of keys) { if (typeof k === 'number') { now += k; e.tick(now); } else if (typeof k === 'string') e.press(k); else e.act(k); shoot(); } };

const SCREENS = {
  'Messages on an opinion': { keys: ['M', { line: 'refunds-web:opinion' }, 900], tall: [28, 28],
    en: 'Messages, on an opinion: refunds-web asks which words you prefer, and goes on working.',
    fr: 'Messages, sur un avis : refunds-web demande quels mots vous préférez et continue de travailler.' },
  'the tree with a lead': { keys: [], tall: [23, 22],
    en: 'The tree: a lead at the top, its missions under it, then their agents. One of them, in red, waits for you.',
    fr: 'L’arbre : un lead en haut, ses missions sous lui, puis leurs agents. L’un d’eux, en rouge, vous attend.' },
};
const OAK = { en: 'The oak at night. The lead sits at the top. On the branches under it, each mission has its birds: one sits by a nest with an egg, some sleep, and two, bright pink, raise their wings because they wait for you.', fr: 'Le chêne la nuit. Le lead est en haut. Sur les branches, sous lui, chaque mission a ses oiseaux : l’un est près d’un nid avec un œuf, certains dorment, et deux autres, rose vif, lèvent les ailes parce qu’ils vous attendent.' };
const made = {};
/** The picture that `comment` asks for, or nothing. */
export function screen(comment, lang) {
  if (comment.startsWith('<!-- PICTURE: the animation')) return `<figure class="oak-picture not-content"><img src="${BASE}oak.png" width="664" height="394" alt="${OAK[lang]}" loading="lazy" decoding="async" /></figure>`;
  const key = Object.keys(SCREENS).find((k) => comment.startsWith(`<!-- PICTURE: ${k}`)); if (!key) return;
  const { keys, tall, ...alt } = SCREENS[key];
  if (!made[key]) { const { picture, css } = album(`s${Object.keys(SCREENS).indexOf(key)}-`), at = play(keys), part = (w, h, line, kind) => picture(at, { w, h, line, kind, cut: [0, 2, w, h - 3] }), html = part(92, tall[0], 1.2, 'broad') + part(42, tall[1], 1.4, 'narrow'); made[key] = `<style>${css()}</style>${html}`; }
  return `<figure class="screen-picture not-content" role="img" aria-label="${alt[lang]}">${made[key]}</figure>`;
}
