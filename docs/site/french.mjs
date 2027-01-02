// The spaces French needs, put in the built French pages: a line never breaks before
// ; ? ! : » nor after «. The Markdown keeps its ordinary spaces: nobody types the others.
//   before ; ? !        a narrow no-break space (U+202F)
//   before : and »      a no-break space (U+00A0)
//   after «             a no-break space
// Only where a space already is, and never in code, in a key, in a script or in an attribute.
import { readFile, readdir, writeFile } from 'node:fs/promises';

const NARROW = '\u202F', WIDE = '\u00A0';
/* What is not running text: its words are a command, a key, or what volee's screen shows. */
const SHUT = new Set(['code', 'pre', 'kbd', 'samp', 'var', 'svg', 'math', 'template']);
const PIECE = /<!--[^]*?-->|<(script|style|textarea)\b[^]*?<\/\1\s*>|<\/?[a-zA-Z][^\s>/]*(?:\s+[^\s=>]+(?:=(?:"[^"]*"|'[^']*'|[^\s>]+))?)*\s*\/?>|[^<]+|</g;
const GAP = '(?:[ \\t\\n]|&nbsp;|\u00A0|&#160;|&#xa0;)+';
const BEFORE_NARROW = new RegExp(`${GAP}(?=[;?!])`, 'gi'), BEFORE_WIDE = new RegExp(`[ \\t\\n]+(?=[:»])`, 'g'), AFTER = /«[ \t\n]+/g;
const LOOSE = /[ \t\n][;?!:»]|«[ \t\n]|(?:&nbsp;|\u00A0)[;?!]/;

/** The running text of a page, piece by piece: `change` gets each one and gives it back. */
function walk(html, change) {
  let shut = 0;
  return html.replace(PIECE, (piece) => {
    if (piece[0] !== '<') return shut ? piece : change(piece);
    const tag = /^<(\/?)([a-zA-Z][^\s>/]*)/.exec(piece);
    if (tag && SHUT.has(tag[2].toLowerCase()) && !piece.endsWith('/>')) shut = Math.max(0, shut + (tag[1] ? -1 : 1));
    return piece;
  });
}

/** A French page with its spaces, and how many were changed. */
export function spaced(html) {
  let count = 0;
  const one = (to) => (found) => { count += 1; return found.startsWith('«') ? `«${to}` : to; };
  const out = walk(html, (text) => text.replace(BEFORE_NARROW, one(NARROW)).replace(BEFORE_WIDE, one(WIDE)).replace(AFTER, one(WIDE)));
  return { html: out, count };
}

/** The places of a French page where an ordinary space is still before or after one of these signs. */
export function loose(html) {
  const found = [];
  walk(html, (text) => { const at = text.search(LOOSE); if (at >= 0) found.push(text.slice(Math.max(0, at - 30), at + 12).replace(/\s+/g, ' ').trim()); return text; });
  return found;
}

/** The French pages of a built site, from its folder. */
export async function frenchPages(out) {
  const names = await readdir(`${out}fr`, { recursive: true });
  return names.map((name) => `fr/${name.replaceAll('\\', '/')}`).filter((name) => name.endsWith('.html')).sort();
}

/** Before the search reads the pages: it then finds the words as the reader sees them. */
export const frenchSpaces = () => ({
  name: 'volee-french-spaces',
  hooks: {
    'astro:build:done': async ({ dir, logger }) => {
      const out = decodeURIComponent(dir.pathname);
      let all = 0, pages = 0;
      for (const name of await frenchPages(out)) {
        const file = out + name, { html, count } = spaced(await readFile(file, 'utf8'));
        if (count) { await writeFile(file, html); all += count; pages += 1; }
      }
      logger.info(`${all} spaces of French put in ${pages} pages`);
    },
  },
});
