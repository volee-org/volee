// The pages of the site come from three folders: `content/docs`, and the architecture and the
// decisions, which stay where the rest of the repository links to them.
import { glob } from 'astro/loaders';
import { DOCS, KEPT, SRC, titleOf } from './pages.mjs';

const from = (dir, prefix) => ({
  dir, prefix,
  load: glob({ base: dir, pattern: prefix ? ['**/*.md', '!template.md'] : '**/[^_]*.{md,mdx}', generateId: ({ entry }) => {
    const slug = entry.replace(/\.mdx?$/, '').replace(/(^|\/)(index|README)$/, '').replace(/\/$/, '').toLowerCase();
    return [prefix, slug].filter(Boolean).join('/') || 'index';
  } }).load,
});

export function siteLoader() {
  const folders = [from(DOCS, ''), ...KEPT.map((d) => from(`${SRC}${d}/`, d))];
  return {
    name: 'volee-site',
    async load(context) {
      for (const { prefix, load } of folders) {
        /* Each folder sees its own pages only: it would remove the others as gone. */
        const mine = (id) => (KEPT.find((d) => id === d || id.startsWith(`${d}/`)) ?? '') === prefix;
        const store = new Proxy(context.store, { get: (s, k) => k === 'keys' ? () => s.keys().filter(mine) : typeof s[k] === 'function' ? s[k].bind(s) : s[k] });
        const parseData = (page) => context.parseData(prefix ? { ...page, data: { title: titleOf(page.filePath), ...(prefix === 'adr' && page.id !== 'adr' && { pagefind: false }), ...page.data } } : page);
        await load({ ...context, store, parseData });
      }
    },
  };
}
