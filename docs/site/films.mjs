// Short films in the pages. A page writes a picture and its caption, in one paragraph, so that
// GitHub shows both:
//
//   ![What happens, for who cannot see it.](../../../../public/films/answer.webp)
//   *What to look at.*
//
// Here the picture stays first, and `src/components/film.js` puts the film over it when it comes
// into the window. A film is three files of `public/films`: a `.webp`, the still picture, and a
// `.webm` (AV1) and a `.mp4` (H.264) of the same size, made by `docs/films`. They are recorded twice
// as large as they are shown. The build stops when one of them, or a text, is missing.
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { basename, dirname, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { imageMetadata } from 'astro/assets/utils';
import { BASE } from './pages.mjs';

/** A film of a whole screen is wider than the page: it takes the full width, and a link opens it large. */
const WIDE = 1400;
export const FILMS = fileURLToPath(new URL('../public/films/', import.meta.url));
const KB = 1024, MOST = { webp: 150, webm: 1024, mp4: 1024 }, FILM = /^[a-z\d]+(-[a-z\d]+)*$/;
const WORDS = {
  en: { play: ['Play', 'Play the film'], pause: ['Pause', 'Pause the film'], large: 'See it large' },
  fr: { play: ['Lire', 'Lire le film'], pause: ['Pause', 'Mettre le film en pause'], large: 'Voir en grand' },
};
/** A browser that cannot read AV1 goes to the other file at once: it is told the whole kind. */
export const AV1 = 'video/webm; codecs="av01.0.05M.08"';
const escaped = (s) => s.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');
const files = existsSync(FILMS) ? readdirSync(FILMS).filter((f) => /^[^.].*\.(webp|webm|mp4)$/.test(f)) : [];
const sizes = new Map(await Promise.all(files.filter((f) => f.endsWith('.webp')).map(async (f) => [f.slice(0, -5), await imageMetadata(readFileSync(FILMS + f), f)])));
const shown = new Set();

/** The films that no page shows. */
export const unseen = () => [...new Set(files.map((f) => f.replace(/\.\w+$/, '')))].filter((name) => !shown.has(name));

/** Turns a paragraph that holds a film into that film; leaves any other one as it is. */
export function film(node, ctx, file, lang, root) {
  const at = node.children.findIndex((n) => n.type === 'image' && resolve(dirname(file), decodeURIComponent(n.url)).startsWith(FILMS));
  if (at < 0) return;
  const { url, alt } = node.children[at], name = basename(url, '.webp'), wrong = (why) => { throw new Error(`${relative(root, file)}: the film "${name}" ${why}`); };
  if (!url.endsWith('.webp') || !FILM.test(name)) wrong('is written with its still picture, a .webp in small letters, as "open-an-agent.webp"');
  for (const kind of Object.keys(MOST)) {
    const path = `${FILMS}${name}.${kind}`;
    if (!existsSync(path)) wrong(`has no ${name}.${kind} in public/films`);
    if (statSync(path).size > MOST[kind] * KB) wrong(`is too heavy: ${name}.${kind} may have ${MOST[kind]} kB`);
  }
  if (!alt?.trim()) wrong('has no text that says what happens, between "![" and "]"');
  const rest = node.children.filter((n, i) => i !== at && !(n.type === 'text' && !n.value.trim()) && n.type !== 'break');
  if (rest.length !== 1 || rest[0].type !== 'emphasis' || !ctx.textContent(rest[0]).trim()) wrong('needs its caption, alone on the next line: *What to look at.*');
  shown.add(name);
  const { width, height } = sizes.get(name), { play, pause, large } = WORDS[lang], wide = width > WIDE, from = `${BASE}films/${name}`, size = `width="${width}" height="${height}"`, said = `alt="${escaped(alt)}"`;
  const sources = `<source src="${from}.webm" type='${AV1}'><source src="${from}.mp4" type="video/mp4">`;
  const html = (value) => ({ type: 'html', value });
  ctx.replaceNode(node, { type: 'paragraph', data: { hName: 'figure', hProperties: { className: wide ? ['film', 'wide'] : ['film'], style: `--film: ${Math.round(width / 2)}px` } }, children: [
    html(`<span class="film-frame not-content" data-film="${from}"><img src="${from}.webp" ${size} ${said} loading="lazy" decoding="async"><noscript><video controls loop muted playsinline preload="none" poster="${from}.webp" ${size} aria-label="${escaped(alt)}">${sources}</video></noscript></span>`),
    { type: 'emphasis', data: { hName: 'figcaption' }, children: [{ type: 'emphasis', data: { hName: 'span' }, children: rest[0].children }, html(`<button class="film-button" type="button" hidden data-play="${play.join('|')}" data-pause="${pause.join('|')}" aria-label="${play[1]}">${play[0]}</button>${wide ? `<a class="film-large" href="${from}.mp4">${large}</a>` : ''}`)] },
  ] });
}
