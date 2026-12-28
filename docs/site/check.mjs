// Reads the site that was built, and gives back each link, picture, script or anchor inside it
// that leads nowhere.
import { readdir, readFile } from 'node:fs/promises';
import { BASE } from './pages.mjs';

/** Put beside the site when it is published: the reference of the Rust crates. */
const LATER = [`${BASE}api/`];
const plain = (s) => s.replace(/&#x26;|&#38;|&amp;/g, '&').replace(/&#39;|&#x27;/g, "'").replace(/&quot;/g, '"');

export async function check(out) {
  const files = new Set((await readdir(out, { recursive: true })).map((f) => f.replaceAll('\\', '/'))), pages = new Map(), wrong = new Map(), say = (what, f) => wrong.set(what, [...(wrong.get(what) ?? []), f]);
  for (const f of files) if (f.endsWith('.html')) pages.set(f, (await readFile(out + f, 'utf8')).replace(/<!--[\s\S]*?-->/g, ''));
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
