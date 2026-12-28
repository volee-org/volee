// Reads the site that was built, and gives back each link, picture, script or anchor inside it
// that leads nowhere.
import { readdir, readFile } from 'node:fs/promises';
import { existsSync, readFileSync } from 'node:fs';
import { BASE, DOCS, SRC } from './pages.mjs';

/** A question asked on the home page and on the page "Questions" has one answer: the two are
    compared word for word, without their marks and their links. Gives back those that differ. */
export function answers() {
  const said = (s) => s.replace(/<!--[\s\S]*?-->/g, '').replace(/\]\([^)]*\)/g, ']').replace(/[`*[\]]/g, '').replace(/[’\u00a0]/g, (c) => (c === '’' ? "'" : ' ')).replace(/\s+/g, ' ').trim();
  const parts = (md) => new Map(md.split(/^#{2,3} /m).slice(1).map((p) => { const end = p.indexOf('\n'); return [said(p.slice(0, end)), said(p.slice(end))]; }));
  const found = [];
  for (const [lang, page] of [['en', 'start/questions.md'], ['fr', 'fr/start/questions.md']]) {
    if (!existsSync(DOCS + page)) continue;
    const all = parts(readFileSync(DOCS + page, 'utf8')), home = parts(readFileSync(`${SRC}front/texts/home.${lang}.md`, 'utf8').split(/^## /m).at(-1).replace(/^/, '## '));
    for (const [question, answer] of home) if (all.has(question) && !all.get(question).startsWith(answer)) found.push(`home.${lang}.md and ${page} do not give the same answer to "${question}"`);
  }
  return found;
}

/** Put beside the site when it is published: the reference of the Rust crates. */
const LATER = [`${BASE}api/`];
const plain = (s) => s.replace(/&#x26;|&#38;|&amp;/g, '&').replace(/&#39;|&#x27;/g, "'").replace(/&quot;/g, '"');

export async function check(out) {
  const files = new Set((await readdir(out, { recursive: true })).map((f) => f.replaceAll('\\', '/'))), pages = new Map(), wrong = new Map(), say = (what, f) => wrong.set(what, [...(wrong.get(what) ?? []), f]);
  /* A comment of the pages is for who writes them: none is published. */
  const noted = (html, f) => { for (const [note] of html.matchAll(/<!--[\s\S]*?(?:-->|$)/g)) say(`the comment "${note.replace(/\s+/g, ' ').slice(0, 60)}" is published`, f); return html; };
  for (const f of files) if (f.endsWith('.html')) pages.set(f, noted(await readFile(out + f, 'utf8'), f));
  const ids = new Map([...pages].map(([f, html]) => [f, new Set([...html.matchAll(/\s(?:id|name)=(?:"([^"]*)"|'([^']*)'|([^\s>]+))/g)].map((m) => plain(m[1] ?? m[2] ?? m[3])))]));
  for (const [f, html] of pages) {
    const here = new URL(BASE + f.replace(/(^|\/)index\.html$/, '$1'), 'http://site');
    const urls = [...html.replace(/<(script|style)\b([^>]*)>[\s\S]*?<\/\1>/g, '<$1$2>').matchAll(/<[a-z][^>]*?\s(?:href|src|poster)=(?:"([^"]*)"|'([^']*)'|([^\s>]+))/g)].map((m) => plain(m[1] ?? m[2] ?? m[3]));
    for (const url of new Set(urls)) {
      if (/^(data|mailto|javascript):/.test(url)) continue;
      let to; try { to = new URL(url, here); } catch { say(`"${url}" is no address`, f); continue; }
      if (to.origin !== here.origin) continue;
      const path = decodeURIComponent(to.pathname); if (LATER.some((p) => path.startsWith(p))) continue;
      if (!path.startsWith(BASE)) { say(`"${url}" leaves ${BASE}`, f); continue; }
      const inside = path.slice(BASE.length), file = [inside, `${inside}index.html`, `${inside}/index.html`].find((x) => x && !x.startsWith('/') && files.has(x) && /\.[a-z\d]+$/i.test(x));
      if (!file) { say(`"${url}" leads to no page`, f); continue; }
      const id = decodeURIComponent(to.hash.slice(1)); if (id && ids.has(file) && !ids.get(file).has(id)) say(`"${url}" leads to no such title`, f);
    }
  }
  return [...wrong].map(([what, on]) => `${what} (on ${on[0]}${on.length > 1 ? ` and ${on.length - 1} more` : ''})`);
}
