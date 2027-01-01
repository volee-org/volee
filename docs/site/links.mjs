// Links between pages are written as files (`../reference/keys.md#move`), so that they also
// work on GitHub. This turns them into addresses of the site, and stops the build at a link
// to a file that does not exist. `check.mjs` then checks the anchors in what was built.
import { createHash } from 'node:crypto';
import { existsSync } from 'node:fs';
import { dirname, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { OF, architecture } from '../src/pictures/architecture.mjs';
import { adapters } from '../src/pictures/adapters.mjs';
import { flow, isFlow } from '../src/pictures/flow.mjs';
import { alone, roles } from '../src/pictures/roles.mjs';
import { screen } from '../src/pictures/screens.mjs';
import { whoDoesWhat } from '../src/pictures/who-does-what.mjs';
import { birdPicture, birdsBar } from './birds.mjs';
import { still } from './stills.mjs';
import { film } from './films.mjs';
import { BASE, COMPLETE, DOCS, KEPT, PAGES, REPO, SRC, englishOnly, moved } from './pages.mjs';

const ROOT = fileURLToPath(new URL('../../', import.meta.url));
const old = new Map(moved().map((m) => [m.from, m]));
const address = (slug, hash = '') => BASE + (slug ? `${slug}/` : '') + hash;
const slugOf = (path) => path.replace(/\.mdx?$/, '').replace(/(^|\/)(index|README)$/, '').replace(/\/$/, '').toLowerCase();

/** Where `url`, written in `file`, leads. Throws when it leads nowhere. */
export function addressOf(url, file, warn = () => {}) {
  if (/^([a-z][a-z\d+.-]*:|\/\/|#)/i.test(url)) return url;
  const lost = (why) => new Error(`${relative(ROOT, file)}: the link "${url}" ${why}`);
  if (url.startsWith('/')) throw lost('starts with "/": write the path of the file, as "../reference/keys.md"');
  const [, path, hash = ''] = /^([^#]*)(#.*)?$/.exec(url), target = resolve(dirname(file), decodeURIComponent(path));
  if (target.startsWith(DOCS)) {
    const slug = slugOf(relative(DOCS, target)), french = file.startsWith(DOCS + 'fr/') && !slug.startsWith('fr') && !englishOnly(slug);
    if (existsSync(target)) return address(french ? `fr/${slug}` : slug, hash);
    if (!COMPLETE && PAGES.includes(slug)) { warn(`${relative(ROOT, file)}: "${url}" is not written yet`); return address(''); }
    throw lost('leads to no file');
  }
  if (target.startsWith(SRC)) {
    const inside = relative(SRC, target), kept = KEPT.includes(inside.split('/')[0]);
    if (inside === 'adr/index.html') return address('adr', hash); // how the first site named it
    if (kept && /\.md$/.test(inside) && inside !== 'adr/template.md') {
      if (existsSync(target)) return address(slugOf(inside), hash);
      /* A decision of a version that is not in this branch yet. */
      if (COMPLETE || !/^adr\/\d{4}-/.test(inside)) throw lost('leads to no file');
      warn(`${relative(ROOT, file)}: "${url}" is not in this branch yet`); return address('adr');
    }
    const m = old.get(inside.replace(/\.md$/, ''));
    if (m) { const to = m.anchors[hash.slice(1)] ?? m.to; if (to) return address(to, hash); warn(`${relative(ROOT, file)}: the page that takes over "${url}" is not written yet`); return address(''); }
  }
  if (!existsSync(target)) throw lost('leads to no file');
  return `${REPO}/blob/main/${relative(ROOT, target)}${hash}`;
}

/** The plug-in for Astro's Markdown engine. The architecture and the decisions carry their
    title in the text, as `# Title`: the page shows it already, so it goes. */
export function siteMarkdown(logger) {
  return ({ fileURL }) => {
    if (!fileURL) return;
    const file = fileURLToPath(fileURL); if (!file.startsWith(SRC)) return;
    const kept = KEPT.some((d) => file.startsWith(`${SRC}${d}/`)), said = (s) => logger.warn(s);
    const point = (node, ctx) => { const to = addressOf(node.url, file, said); if (to !== node.url) ctx.setProperty(node, 'url', to); };
    const lang = file.startsWith(DOCS + 'fr/') ? 'fr' : 'en';
    /* `<!-- PICTURE: roles ... -->` in a page is the place of that drawing; so for a screen. The other
       comments are for who writes the pages: they are not published. */
    const draw = (node, ctx) => { const raw = node.value.startsWith('<!-- PICTURE: birds,') ? birdsBar(lang) : node.value.startsWith('<!-- PICTURE: roles') ? roles(lang) : /^<!-- PICTURE: (one-mission|lead-missions)\b/.test(node.value) ? alone(node.value.match(/PICTURE: ([a-z-]+)/)[1], lang) : node.value.startsWith('<!-- PICTURE: adapters') ? adapters(lang) : node.value.startsWith('<!-- PICTURE: who-does-what') ? whoDoesWhat(lang) : screen(node.value, lang), kept = raw || node.value.replace(/<!--[\s\S]*?-->/g, ''); if (!kept.trim()) ctx.removeNode(node); else if (kept !== node.value) ctx.replaceNode(node, { raw: kept, mdxExpressions: false }); };
    /* The one Mermaid diagram has its drawing for the site. */
    const diagram = (node, ctx) => {
      if (isFlow(node.value)) return ctx.replaceNode(node, { raw: flow(lang), mdxExpressions: false });
      if (node.lang !== 'mermaid') return;
      const mark = createHash('sha256').update(node.value.trim()).digest('hex').slice(0, 12);
      if (mark !== OF) throw new Error(`${relative(ROOT, file)}: this diagram (${mark}) has no drawing. Make src/pictures/architecture.mjs follow it, then put that mark there`);
      ctx.replaceNode(node, { raw: architecture(), mdxExpressions: false });
    };
    return { name: 'volee-site', link: point, definition: point, html: draw, code: diagram, paragraph: (node, ctx) => film(node, ctx, file, lang, ROOT), image: (node, ctx) => { birdPicture(node, ctx, file, ROOT); still(node, ctx, file, ROOT); }, ...(kept && { heading(node, ctx) { if (node.depth === 1) ctx.removeNode(node); } }) };
  };
}

/** Puts each table in a frame of its own, so that a wide one never pushes the page aside. */
export const frameTables = { name: 'volee-tables', element: { filter: ['table'], visit(node, ctx) { ctx.wrapNode(node, { type: 'element', tagName: 'div', properties: { className: ['table-frame'] }, children: [] }); } } };
