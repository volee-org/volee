// The words of the home page. The sections are in texts/home.<lang>.md, written as a page to
// read; the few words of the frame are in texts/words.<lang>.json. Each piece gets a name:
//   h1, sub, free, today, beta the opening
//   demo.h, demo               a section: its title, and its text before the first ###
//   demo.1.h, demo.1           the first ### of the section, and its text
//   guard.b2, guard.b2.1       the second block of a section, the first line of that list
import homeEn from './texts/home.en.md?raw';
import homeFr from './texts/home.fr.md?raw';
import wordsEn from './texts/words.en.json';
import wordsFr from './texts/words.fr.json';
import { BASE, PAGES, pageIn, written } from '../../site/pages.mjs';

const SECTIONS = ['demo', 'problem', 'practice', 'start', 'roles', 'story', 'missions', 'ask', 'guard', 'settings', 'works', 'away', 'install', 'faq'];
const HOME = { en: homeEn, fr: homeFr }, WORDS = { en: wordsEn, fr: wordsFr };

const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
/* A straight apostrophe between two letters becomes a curved one, except in code. */
const curl = (s) => s.split(/(`[^`]+`)/).map((x, i) => (i % 2 ? x : x.replace(/(\p{L})'(?=\p{L})/gu, '$1’'))).join('');
const SIGN = { '◉': 'sign-red', '◐': 'sign-yellow', '✓': 'sign-green' };
const KEY = /^(e?space|tab|esc|ctrl\+q|↵|␣|[A-Za-z,?]|[1-9])$/;
const code = (c) => (KEY.test(c) ? `<kbd>${c}</kbd>` : `<code${SIGN[c] ? ` class="${SIGN[c]}"` : ''}>${c}</code>`);

/** `security.md#remove-everything`: the page of that name, in the language of the text when
    it exists there. A name that no page has stops the build. */
function address(url, lang) {
  if (/^(https?:|#)/.test(url)) return url;
  const [, path, hash = ''] = /^([^#]*)(#.*)?$/.exec(url), name = path.replace(/\.md$/, '').split('/').pop(), slug = PAGES.find((p) => p.endsWith(`/${name}`));
  if (!slug) throw new Error(`home.${lang}.md: "${url}" is no page of the site`);
  if (!written(slug)) { console.warn(`home.${lang}.md: "${url}" is not written yet`); return BASE; }
  return pageIn(lang, slug) + hash;
}

function reader(lang) {
  const inline = (s) => esc(curl(s))
    .replace(/`([^`]+)`/g, (m, c) => code(c))
    .replace(/<kbd>[^<]*<\/kbd>[,.:;)]/g, '<span class="nb">$&</span>')
    .replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>')
    .replace(/(^|[^*])\*([^*]+)\*/g, '$1<em>$2</em>')
    .replace(/\[([^\]]+)\]\(([^)]+)\)/g, (m, words, url) => `<a href="${address(url, lang)}">${words}</a>`)
    .replace(/ ([!?:;»])/g, '&nbsp;$1').replace(/« /g, '«&nbsp;');
  const row = (line) => line.trim().replace(/^\||\|$/g, '').split('|').map((c) => c.trim());

  function fence(L, i, out) {
    const body = []; i++; while (!L[i].startsWith('```')) body.push(L[i++]);
    const id = `code-${out.length + 1}`, html = esc(body.join('\n')).replace(/(^|\s)((?:--|#) .*)$/gm, '$1<span class="com">$2</span>');
    out.push(`<div class="code${body.length > 1 ? ' tall' : ''}"><pre tabindex="0" id="${id}"><code>${html}</code></pre><button type="button" class="copy" data-copy="${id}"><span>${WORDS[lang].copy}</span></button></div>`); return i + 1;
  }
  function table(L, i, out) {
    const rows = []; while (i < L.length && L[i].startsWith('|')) rows.push(row(L[i++])); const [head, , ...body] = rows;
    out.push(`<div class="table" tabindex="0"><table><thead><tr>${head.map((c) => `<th scope="col">${inline(c)}</th>`).join('')}</tr></thead><tbody>${body.map((r) => `<tr>${r.map((c, k) => (k ? `<td>${inline(c)}</td>` : `<th scope="row">${inline(c)}</th>`)).join('')}</tr>`).join('')}</tbody></table></div>`); return i;
  }
  function list(L, i, out) {
    const tag = /^\d/.test(L[i]) ? 'ol' : 'ul', items = [];
    for (; i < L.length && L[i].trim(); i++) { const m = /^(?:- |\d+\. )(.*)/.exec(L[i]); if (m) items.push(m[1]); else items.push(`${items.pop()} ${L[i].trim()}`); }
    out.push(`<${tag}>${items.map((x) => `<li>${inline(x)}</li>`).join('')}</${tag}>`); return i;
  }
  function blocks(md) {
    const L = md.replace(/<!--[\s\S]*?-->/g, '').split('\n'), out = [];
    for (let i = 0; i < L.length;) {
      if (!L[i].trim()) i++;
      else if (L[i].startsWith('```')) i = fence(L, i, out);
      else if (L[i].startsWith('|')) i = table(L, i, out);
      else if (/^(- |\d+\. )/.test(L[i])) i = list(L, i, out);
      else { const p = []; while (i < L.length && L[i].trim() && !/^(```|\||- |\d+\. )/.test(L[i])) p.push(L[i++].trim()); out.push(`<p>${inline(p.join(' '))}</p>`); }
    }
    return out;
  }
  return { inline, blocks };
}

function read(lang) {
  const { inline, blocks } = reader(lang), T = { ...WORDS[lang] }, [opening, ...sections] = HOME[lang].replace(/^<!--[\s\S]*?-->\s*/, '').split(/^## /m);
  if (sections.length !== SECTIONS.length) throw new Error(`home.${lang}.md has ${sections.length} sections, the page shows ${SECTIONS.length}`);
  T.h1 = inline(/^# (.*)$/m.exec(opening)[1]);
  [T.sub, T.free, T.today, T.beta] = opening.replace(/^# .*$/m, '').trim().split(/\n\n+/).map((p) => inline(p.replace(/\n/g, ' ')));
  T.free = T.free.replace(/<\/?em>/g, '');
  sections.forEach((section, n) => {
    const key = SECTIONS[n], [title, ...rest] = section.split('\n'), [own, ...parts] = rest.join('\n').split(/^### /m), all = blocks(own);
    T[`${key}.h`] = inline(title); T[key] = all.join('\n');
    all.forEach((b, i) => {
      const name = `${key}.b${i + 1}`; T[name] = b.replace(/^<p>([\s\S]*)<\/p>$/, '$1');
      if (/^<[uo]l>/.test(b)) [...b.matchAll(/<li>([\s\S]*?)<\/li>/g)].forEach((m, j) => { T[`${name}.${j + 1}`] = m[1]; });
    });
    parts.forEach((part, j) => { const [head, ...text] = part.split('\n'); T[`${key}.${j + 1}.h`] = inline(head.replace(/^\d+\. /, '')); T[`${key}.${j + 1}`] = blocks(text.join('\n')).join('\n'); });
  });
  return T;
}

/* A text that no part of the page shows stops the build, so that none is lost. */
const PARTS = Object.values(import.meta.glob(['./parts/*.astro', './Home.astro'], { query: '?raw', import: 'default', eager: true })).join('\n');
const named = new Set([...PARTS.matchAll(/\bt\('([\w.]+)'\)/g)].map((m) => m[1]));
const pattern = [...PARTS.matchAll(/\bt\(`([^`]+)`\)/g)].map((m) => new RegExp(`^${m[1].replace(/\./g, '\\.').replace(/\$\{[^}]+\}/g, '\\d+')}$`));
const shown = (k) => named.has(k) || pattern.some((p) => p.test(k));
function lost(T) {
  const blocksOf = (k) => Object.keys(T).filter((x) => new RegExp(`^${k.replace(/\./g, '\\.')}\\.b?\\d+$`).test(x));
  const seen = (k) => shown(k) || (blocksOf(k).length > 0 && blocksOf(k).every(seen));
  return Object.keys(T).filter((k) => T[k] && !/\.b\d+/.test(k) && !seen(k)).flatMap((k) => { const b = blocksOf(k).filter((x) => /\.b\d+$/.test(x) && !seen(x)); return b.length ? b : k; });
}

const all = {};
/** `t('demo.h')`: the HTML of that text in `lang`. A name without a text stops the build. */
export function textIn(lang) {
  if (!all[lang]) { all[lang] = read(lang); const gone = lost(all[lang]); if (gone.length) throw new Error(`home.${lang}.md, words.${lang}.json: the page does not show ${gone.join(', ')}`); }
  return (key) => { const s = all[lang][key]; if (s === undefined) throw new Error(`home.${lang}.md: no text "${key}"`); return s; };
}
