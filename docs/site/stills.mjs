// Real screens of volee with numbered marks, made by `docs/films/stills`: one folder of `public` for each
// story (`who` for guides/roles, `lead` for guides/work-with-a-lead, `review` for guides/read-and-merge). A page writes
// one as any picture, so that GitHub shows it:
//
//   ![What the screen shows, for who cannot see it.](../../../../public/who/one.webp)
//
// A picture is cut to what it speaks of and shown at three quarters of its points, so that its letters are
// about those of the page. A click opens the whole screen it was cut from, `<name>-whole.webp`, alone.
// Two pictures in one paragraph stand side by side where there is room.
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { basename, dirname, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { imageMetadata } from 'astro/assets/utils';
import { BASE } from './pages.mjs';

const PUBLIC = fileURLToPath(new URL('../public/', import.meta.url)), FOLDERS = ['who', 'lead', 'review'], MOST = 150 * 1024;
const files = FOLDERS.flatMap((folder) => (existsSync(PUBLIC + folder) ? readdirSync(PUBLIC + folder).filter((f) => f.endsWith('.webp')).map((f) => `${folder}/${f}`) : []));
const sizes = new Map(await Promise.all(files.map(async (f) => [f.slice(0, -5), await imageMetadata(readFileSync(PUBLIC + f), f)])));
const escaped = (s) => s.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');
const shown = new Set();

/** The screens that no page shows. */
export const unseenStills = () => [...sizes.keys()].filter((name) => !shown.has(name) && !name.endsWith('-whole'));

/** The screen that the picture `node` asks for, in HTML; nothing when it is another picture. */
export function still(node, ctx, file, root) {
  if (node.type !== 'image' || !node.url) return;
  const path = resolve(dirname(file), decodeURIComponent(node.url)), folder = FOLDERS.find((one) => path.startsWith(`${PUBLIC}${one}/`)); if (!folder) return;
  const name = `${folder}/${basename(path, '.webp')}`, wrong = (why) => { throw new Error(`${relative(root, file)}: the screen "${name}" ${why}`); };
  const size = sizes.get(name);
  if (!size || path !== `${PUBLIC}${name}.webp`) wrong(`has no ${name}.webp in public`);
  if (!node.alt?.trim()) wrong('has no text that says what it shows, between "![" and "]"');
  if (statSync(path).size > MOST) wrong(`is too heavy: ${name}.webp may have ${MOST / 1024} kB`);
  shown.add(name);
  const from = `${BASE}${name}.webp`, large = sizes.has(`${name}-whole`) ? `${BASE}${name}-whole.webp` : from;
  ctx.replaceNode(node, { type: 'html', value: `<a class="still not-content" href="${large}" style="--still: ${Math.round(size.width * 0.75)}px"><img src="${from}" width="${size.width}" height="${size.height}" alt="${escaped(node.alt)}" loading="lazy" decoding="async"></a>` });
}
