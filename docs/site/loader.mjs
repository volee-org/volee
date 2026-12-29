// The pages of the site come from three folders: `content/docs`, and the architecture and the
// decisions, which stay where the rest of the repository links to them.
import { glob } from 'astro/loaders';
import { birdCards } from './birds.mjs';
import { DOCS, KEPT, SRC, tied, tiedPage, titleOf, words } from './pages.mjs';

const from = (dir, prefix) => ({
  dir, prefix,
  load: glob({ base: dir, pattern: prefix ? ['**/*.md', '!template.md'] : '**/[^_]*.{md,mdx}', generateId: ({ entry }) => {
    const slug = entry.replace(/\.mdx?$/, '').replace(/(^|\/)(index|README)$/, '').replace(/\/$/, '').toLowerCase();
    return [prefix, slug].filter(Boolean).join('/') || 'index';
  } }).load,
});

/** Who searches for what volee is, "orchestrator" or "control tower", is sent first to the page that says it. */
const found = (html, id) => (/^(fr\/)?start\/what-volee-is$/.test(id) ? html.replace('<p>', '<p data-pagefind-weight="10">') : html);

/** The tables of sentences in four columns become one block for each row on a phone, each cell under the
    title of its column (`.rows`, docs.css). A table that is one no more on the screen stays one for a
    screen reader: its roles are written. The others compare short cells, and keep their columns. */
const IN_ROWS = /^(fr\/)?(guides\/your-way|reference\/signs)$/;
function inRows(html, id) {
  if (!IN_ROWS.test(id)) return html;
  return html.replace(/<table>[\s\S]*?<\/table>/g, (table) => {
    const titles = [...table.matchAll(/<th\b[^>]*>([\s\S]*?)<\/th>/g)].map(([, title]) => title.replace(/<[^>]+>/g, '').replace(/"/g, '&quot;'));
    if (titles.length !== 4) return table;
    let at = 0;
    return table.replace('<table>', '<table class="rows" role="table">').replace(/<(thead|tbody)>/g, '<$1 role="rowgroup">').replace(/<tr>/g, '<tr role="row">')
      .replace(/<th\b/g, '<th role="columnheader"').replace(/<td\b/g, () => `<td role="cell" data-title="${titles[at++ % 4]}"`);
  });
}

/** The words of its code, and the spaces of French, once the page is made: the anchors of its titles stay as they were. */
function dressed(page) {
  if (page.rendered) page = { ...page, rendered: { ...page.rendered, html: inRows(found(birdCards(words(page.rendered.html), page.id), page.id), page.id) } };
  if (!page.id.startsWith('fr/')) return page;
  const { data, rendered } = page, said = Object.fromEntries(['title', 'description'].filter((k) => data[k]).map((k) => [k, tied(data[k])]));
  if (!rendered) return { ...page, data: { ...data, ...said } };
  const headings = rendered.metadata?.headings?.map((h) => ({ ...h, text: tied(h.text) }));
  return { ...page, data: { ...data, ...said }, rendered: { ...rendered, html: tiedPage(rendered.html), metadata: { ...rendered.metadata, headings } } };
}

export function siteLoader() {
  const folders = [from(DOCS, ''), ...KEPT.map((d) => from(`${SRC}${d}/`, d))];
  return {
    name: 'volee-site',
    async load(context) {
      for (const { prefix, load } of folders) {
        /* Each folder sees its own pages only: it would remove the others as gone. */
        const mine = (id) => (KEPT.find((d) => id === d || id.startsWith(`${d}/`)) ?? '') === prefix;
        const store = new Proxy(context.store, { get: (s, k) => k === 'keys' ? () => s.keys().filter(mine) : k === 'set' ? (page) => s.set(dressed(page)) : typeof s[k] === 'function' ? s[k].bind(s) : s[k] });
        const parseData = (page) => context.parseData(prefix ? { ...page, data: { title: titleOf(page.filePath), ...(prefix === 'adr' && page.id !== 'adr' && { pagefind: false }), ...page.data } } : page);
        await load({ ...context, store, parseData });
      }
    },
  };
}
