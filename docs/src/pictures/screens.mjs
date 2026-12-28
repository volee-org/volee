// Pictures of the screen for the documentation, with the invented team of the demo. A page asks
// for one with a comment that starts with one of these keys: `<!-- PICTURE: the merge window`.
import { BASE } from '../../site/pages.mjs';
import { album } from '../front/drawn.mjs';

const pick = (id) => ({ pick: id });
/* The two lines at the top and the one at the bottom speak of the demo: they are left out.
   The keys that lead to the state; a number lets that many milliseconds go by. */
const play = (keys) => (e, shoot) => { let now = 1; e.tick(now); shoot(); for (const k of keys) { if (typeof k === 'number') { now += k; e.tick(now); } else if (typeof k === 'string') e.press(k); else e.act(k); shoot(); } };

const SCREENS = {
  'Messages on a permission': { keys: ['M', { line: 'refunds-api:permission' }, 900], tall: [30, 32],
    en: 'Messages, on a permission: on the left, everything that waits; on the right, the command refunds-api wants to run, and its four answers.',
    fr: 'Messages, sur une autorisation : à gauche, tout ce qui attend ; à droite, la commande que refunds-api veut lancer, et ses quatre réponses.' },
  'Messages on an opinion': { keys: ['M', { line: 'refunds-web:opinion' }, 900], tall: [28, 28],
    en: 'Messages, on an opinion: refunds-web asks which words you prefer, and goes on working.',
    fr: 'Messages, sur un avis : refunds-web demande quels mots vous préférez et continue de travailler.' },
  'a finished work, whole': { keys: [pick('docs-fix'), 'm'], tall: [30, 34],
    en: 'The finished work of docs-fix, whole: its summary, its risk, what is left open and its files.',
    fr: 'Le travail fini de docs-fix, en entier : son résumé, son risque, ce qui reste ouvert et ses fichiers.' },
  'the merge window': { keys: [pick('docs-fix'), 'm', 'm', 600], tall: [30, 26],
    en: 'The window that merges the work of docs-fix: the exact commit, where it goes, then y to merge or esc to cancel.',
    fr: 'La fenêtre qui fusionne le travail de docs-fix : le commit exact, où il va, puis y pour fusionner ou esc pour annuler.' },
  'Worktrees, with copies': { keys: ['W'], tall: [24, 26],
    en: 'Worktrees: one line for each copy of a project, its agent, how far it is from the base, and whether it can go.',
    fr: 'Worktrees : une ligne par copie d’un projet, son agent, son écart avec la base, et si elle peut partir.' },
  'the tree with a lead': { keys: [], tall: [23, 22],
    en: 'The tree: a lead at the top, its missions under it, then their agents. One of them, in red, waits for you.',
    fr: 'L’arbre : un lead en haut, ses missions sous lui, puis leurs agents. L’un d’eux, en rouge, vous attend.' },
};
const OAK = { en: 'The oak at night. The lead sits at the top. On the branches under it, each mission has its birds: one sits by a nest with an egg, some sleep, and two, in red, raise their wings because they wait for you.', fr: 'Le chêne la nuit. Le lead est en haut. Sur les branches, sous lui, chaque mission a ses oiseaux : l’un est près d’un nid avec un œuf, certains dorment, et deux autres, en rouge, lèvent les ailes parce qu’ils vous attendent.' };
const made = {};
/** The picture that `comment` asks for, or nothing. */
export function screen(comment, lang) {
  if (comment.startsWith('<!-- PICTURE: the animation')) return `<figure class="oak-picture not-content"><img src="${BASE}oak.png" width="664" height="394" alt="${OAK[lang]}" loading="lazy" decoding="async" /></figure>`;
  const key = Object.keys(SCREENS).find((k) => comment.startsWith(`<!-- PICTURE: ${k}`)); if (!key) return;
  const { keys, tall, ...alt } = SCREENS[key];
  if (!made[key]) { const { picture, css } = album(`s${Object.keys(SCREENS).indexOf(key)}-`), at = play(keys), part = (w, h, line, kind) => picture(at, { w, h, line, kind, cut: [0, 2, w, h - 3] }), html = part(92, tall[0], 1.2, 'broad') + part(42, tall[1], 1.4, 'narrow'); made[key] = `<style>${css()}</style>${html}`; }
  return `<figure class="screen-picture not-content" role="img" aria-label="${alt[lang]}">${made[key]}</figure>`;
}
