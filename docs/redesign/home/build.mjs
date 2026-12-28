// Puts the texts of ../home-texts into the pages. The English goes in the HTML, the
// French in *.fr.js. Run `node build.mjs` after a change of a text or of a template.
import fs from 'node:fs';
const here = new URL('.', import.meta.url).pathname, read = p => fs.readFileSync(here + p, 'utf8'), at = p => fs.existsSync(here + p);
const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const LINK = { 'first-steps.md': 'first-steps.html' };
const inline = s => esc(s).replace(/`([^`]+)`/g, (m, c) => /^(space|tab|esc|↵|␣|[A-Za-z,?]|[1-9])$/.test(c) ? `<kbd>${c}</kbd>` : `<code>${c}</code>`).replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>').replace(/(^|[^*])\*([^*]+)\*/g, '$1<em>$2</em>').replace(/\[([^\]]+)\]\(([^)]+)\)/g, (m, w, u) => { const [f, h] = u.split('#'); const to = u.startsWith('http') ? u : u.startsWith('#') ? u : LINK[f] ? LINK[f] + (h ? '#' + h : '') : null; return to ? `<a href="${to}">${w}</a>` : `<a href="first-steps.html#soon" data-soon>${w}</a>`; }).replace(/ ([!?:;»])/g, '&nbsp;$1').replace(/« /g, '«&nbsp;');
const SHARED = { en: JSON.parse(read('words.en.json')), fr: JSON.parse(read('words.fr.json')) };
let ids = 0, LANG = 'en';
function blocks(md, page) {
  const L = md.replace(/<!--[\s\S]*?-->/g, '').split('\n'), out = []; let i = 0; const para = () => { const b = []; while (i < L.length && L[i].trim() && !/^(```|\||> |- |\d+\. |#)/.test(L[i])) b.push(L[i++].trim()); return b.join(' '); };
  while (i < L.length) {
    const l = L[i]; if (!l.trim()) { i++; continue; }
    if (l.startsWith('```')) { const lang = l.slice(3).trim(), b = []; i++; while (!L[i].startsWith('```')) b.push(L[i++]); i++; const id = `c${page}${++ids}`; const body = esc(b.join('\n')).replace(/(^|\s)((?:--|#) .*)$/gm, '$1<span class="com">$2</span>'); out.push(`<div class="code"><pre tabindex="0" id="${id}"><code data-lang="${lang}">${body}</code></pre><button type="button" class="copy" data-copy="${id}"><span data-t="copy">${SHARED[LANG].copy}</span></button></div>`); continue; }
    if (l.startsWith('|')) { const r = []; while (i < L.length && L[i].startsWith('|')) r.push(L[i++].trim().replace(/^\||\|$/g, '').split('|').map(c => c.trim())); const [h, , ...b] = r; out.push(`<div class="table" tabindex="0"><table><thead><tr>${h.map(c => `<th scope="col">${inline(c)}</th>`).join('')}</tr></thead><tbody>${b.map(x => `<tr>${x.map((c, k) => k ? `<td>${inline(c)}</td>` : `<th scope="row">${inline(c)}</th>`).join('')}</tr>`).join('')}</tbody></table></div>`); continue; }
    if (l.startsWith('>')) { const b = []; while (i < L.length && L[i].startsWith('>')) b.push(L[i++].replace(/^> ?/, '')); out.push(`<blockquote>${block(b.join('\n'), page)}</blockquote>`); continue; }
    if (/^(- |\d+\. )/.test(l)) { const ol = /^\d/.test(l), items = []; while (i < L.length && (/^(- |\d+\. )/.test(L[i]) || /^ {2,}\S/.test(L[i]) || (!L[i].trim() && /^(- |\d+\. | {2,}\S)/.test(L[i + 1] ?? '')))) { if (/^(- |\d+\. )/.test(L[i])) items.push([L[i].replace(/^(- |\d+\. )/, '')]); else items.at(-1).push(L[i].replace(/^ {2,3}/, '')); i++; } out.push(`<${ol ? 'ol' : 'ul'}>${items.map(x => { const [first, ...rest] = x.join('\n').split(/\n\n|\n(?=```)/); return `<li>${inline(first.replace(/\n/g, ' '))}${rest.length ? block(x.join('\n').slice(first.length), page) : ''}</li>`; }).join('')}</${ol ? 'ol' : 'ul'}>`); continue; }
    if (l.startsWith('#')) { const n = l.match(/^#+/)[0].length; out.push(`<h${n}>${inline(l.replace(/^#+ /, ''))}</h${n}>`); i++; continue; }
    const p = para(); if (p) out.push(`<p>${inline(p)}</p>`); else i++;
  }
  return out;
}
const block = (md, page) => blocks(md, page).join('\n');
/* key.h is a title, key its text before the first ###, key.1.h and key.1 the first ### under it. */
/* key.b2 is the second block of a section, key.b2.1 the first line of its list. */
function named(T, k, all) {
  all.forEach((b, i) => { const n = `${k}.b${i + 1}`; T[n] = b.replace(/^<p>([\s\S]*)<\/p>$/, '$1'); if (/^<[uo]l>/.test(b)) [...b.matchAll(/<li>([\s\S]*?)<\/li>/g)].forEach((m, j) => { T[`${n}.${j + 1}`] = m[1]; }); });
}
function texts(file, keys, page) {
  LANG = file.includes('.fr.') ? 'fr' : 'en';
  ids = 0; const md = read('../home-texts/' + file).replace(/^<!--[\s\S]*?-->\s*/, ''), parts = md.split(/^## /m), T = {}; T.h1 = inline(parts[0].match(/^# (.*)$/m)[1]); T.intro = block(parts[0].replace(/^# .*$/m, ''), page); T.introLines = parts[0].replace(/^# .*$/m, '').trim().split(/\n\n+/).map(p => inline(p.replace(/\n/g, ' ')));
  parts.slice(1).forEach((s, n) => { const k = keys[n] ?? `s${n + 1}`, [head, ...rest] = s.split('\n'), sub = rest.join('\n').split(/^### /m); T[k + '.h'] = inline(head); const all = blocks(sub[0], page); T[k] = all.join('\n'); named(T, k, all); sub.slice(1).forEach((q, j) => { const [h, ...b] = q.split('\n'); T[`${k}.${j + 1}.h`] = inline(h.replace(/^\d+\. /, '')); T[`${k}.${j + 1}`] = block(b.join('\n'), page); }); });
  return T;
}
function page(src, out, file, keys, more = () => ({})) {
  const en = { ...SHARED.en, ...texts(file + '.en.md', keys, 'x') }, fr = { ...SHARED.fr, ...texts(file + '.fr.md', keys, 'x') }; Object.assign(en, more(en, 'en')); Object.assign(fr, more(fr, 'fr'));
  const used = new Set(), html = read(src).replace(/\{\{>([\w.-]+)\}\}/g, (m, f) => read('parts/' + f).trim()).replace(/data-t="([\w.]+)"([^>]*)>\{\{\}\}/g, (m, k, rest) => { if (en[k] === undefined || fr[k] === undefined) throw new Error(`no text ${k}`); used.add(k); return `data-t="${k}"${rest}>${en[k]}`; }).replace(/data-label="([\w.]+)"/g, (m, k) => { used.add(k); return `${m} aria-label="${en[k]}"`; });
  /* A text of site-docs that no template shows is said here, so that none is lost. */
  const under = k => Object.keys(en).filter(x => x.startsWith(k + '.') && !x.slice(k.length + 1).includes('.') && !x.endsWith('.h'));
  const shown = k => used.has(k) || !en[k] || under(k).filter(x => /\.(b?\d+)$/.test(x)).some(x => used.has(x)) && under(k).filter(x => /\.b\d+$/.test(x) || /b\d+$/.test(k)).every(shown);
  for (const k in en) if (!(k in SHARED.en) && !['intro', 'introLines'].includes(k) && !/\.b\d+/.test(k) && !shown(k)) console.log(out, 'does not show', k);
  fs.writeFileSync(here + out, html); fs.writeFileSync(here + out.replace('.html', '.fr.js'), `/* Written by build.mjs from ../home-texts. */\nObject.assign(FR, ${JSON.stringify(Object.fromEntries([...used].map(k => [k, fr[k]])), null, 1)});\n`);
}
page('home.src.html', 'index.html', 'home', ['problem', 'how', 'missions', 'ask', 'guard', 'settings', 'works', 'away', 'install', 'faq', 'doc'], T => ({ sub: T.introLines[0], free: T.introLines[1].replace(/<\/?em>/g, '') }));
if (at('first.src.html')) page('first.src.html', 'first-steps.html', 'first-steps', []);
