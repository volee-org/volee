// The birds of volee, state by state (guides/birds). A page writes a picture of `public/birds` as
// any other one, so that GitHub shows it. A bird that moves has a second file, `<name>-frames.webp`:
// all its pictures side by side, ten a second. One pixel of a file is one dot that volee draws: here it is
// made four times larger, or twice in a table. The page of the states has one button that stops
// them all, where it says `<!-- PICTURE: birds, ...`; elsewhere the birds stay still.
// Under that mark, a title, its picture and its list of four lines make a card.
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { basename, dirname, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { imageMetadata } from 'astro/assets/utils';
import { BASE } from './pages.mjs';

const BIRDS = fileURLToPath(new URL('../public/birds/', import.meta.url)), MOST = 150 * 1024;
const files = existsSync(BIRDS) ? readdirSync(BIRDS).filter((f) => f.endsWith('.webp')) : [];
const sizes = new Map(await Promise.all(files.map(async (f) => [f.slice(0, -5), await imageMetadata(readFileSync(BIRDS + f), f)])));
const WORDS = { en: { play: ['Play', 'Play the movement of the birds'], pause: ['Pause', 'Pause the birds'] }, fr: { play: ['Lire', 'Lire : les oiseaux bougent'], pause: ['Pause', 'Pause : les oiseaux s’arrêtent'] } };
const escaped = (s) => s.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');

/** The bird that the picture `node` asks for, in HTML; nothing when it is another picture. */
export function birdPicture(node, ctx, file, root) {
  const path = resolve(dirname(file), decodeURIComponent(node.url)); if (!path.startsWith(BIRDS)) return;
  const name = basename(path, '.webp'), wrong = (why) => { throw new Error(`${relative(root, file)}: the bird "${name}" ${why}`); };
  const size = sizes.get(name), frames = sizes.get(`${name}-frames`), row = ctx.parent(node)?.type === 'tableCell';
  if (!size || path !== `${BIRDS}${name}.webp`) wrong(`has no ${name}.webp in public/birds`);
  if (!node.alt?.trim() && !row) wrong('has no text that says what it looks like, between "![" and "]"');
  if (frames && (frames.height !== size.height || frames.width % size.width)) wrong(`has frames of another size: ${frames.width}x${frames.height} for ${size.width}x${size.height}`);
  for (const f of [name, frames && `${name}-frames`].filter(Boolean)) if (statSync(`${BIRDS}${f}.webp`).size > MOST) wrong(`is too heavy: ${f}.webp may have ${MOST / 1024} kB`);
  const count = frames && frames.width / size.width;
  ctx.replaceNode(node, { type: 'html', value: `<span class="bird not-content" style="--bird: ${size.width * (row ? 2 : 4)}px${row && size.width > 60 ? `; --small: ${size.width}px` : ''}"${count > 1 ? ` data-frames="${BASE}birds/${name}-frames.webp" data-count="${count}"` : ''}><img src="${BASE}birds/${name}.webp" width="${size.width}" height="${size.height}" alt="${escaped(node.alt ?? '')}" loading="lazy" decoding="async"></span>` });
}

const MARK = '<div class="birds-bar">';
/** The button that stops them all. */
export const birdsBar = (lang) => { const { play, pause } = WORDS[lang]; return `${MARK}<button class="film-button" type="button" hidden data-play="${play.join('|')}" data-pause="${pause.join('|')}" aria-label="${play[1]}">${play[0]}</button></div>`; };

/** Makes the cards, once the page is in HTML. The state needs the person when the last of its four
    lines does not say "nothing": its card is then larger, and that line is a band of its own. */
export function birdCards(html, id) {
  const from = html.indexOf(MARK); if (from < 0) return html;
  const next = '<div class="sl-heading-wrapper level-h2"', end = html.indexOf(next, from), last = html.lastIndexOf('class="bird '), after = last > end ? html.indexOf(next, last) : end;
  const cards = []; let calm = 0;
  let part = html.slice(from, end).replace(/(<div class="sl-heading-wrapper level-h3">(?:(?!<\/div>)[^])*<\/div>)\s*(<p>\s*<span class="bird [^]*?<\/p>)?\s*(<ul>[^]*?<\/ul>)/g, (all, title, picture = '', list) => {
    const lines = list.match(/<li>[^]*?<\/li>/g), needs = !/<\/strong>\s*(nothing|rien)\b/i.test(lines.at(-1));
    cards.push(picture); if (lines.length !== 4) throw new Error(`${id}: a card of a bird has four lines, not ${lines.length}: ${lines[0]}`);
    if (!needs) calm++;
    return `<section class="bird-card${needs ? ' needs' : ''}">${picture}<div class="bird-says">${title}${list}</div></section>`;
  });
  /* Two on a line: one left alone takes the whole line. */
  if (calm % 2) part = part.replace(/<section class="bird-card">(?![^]*<section)/, '<section class="bird-card wide">');
  if (cards.some(Boolean) && !cards.every((c) => c.includes('data-frames='))) throw new Error(`${id}: each state needs its picture and its frames, in public/birds`);
  return `${html.slice(0, from)}<div class="birds-gallery">${part}${html.slice(end, after)}</div>${html.slice(after)}`;
}
