// The pages of the site: the menu, and where the addresses of the first site lead.
// One list for both, so that they cannot disagree.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

export const BASE = '/volee/';
export const REPO = 'https://github.com/volee-org/volee';
/* This file is also put into the bundle that draws the pages: there, its own place says nothing. */
export const SRC = [fileURLToPath(new URL('../src/', import.meta.url)), `${process.cwd()}/src/`].find((d) => existsSync(`${d}content/docs`));
if (!SRC) throw new Error('site/pages.mjs: build the site from the folder "docs"');
export const DOCS = SRC + 'content/docs/';

/** Folders that stay where they are, outside `content/docs`: the repository links to them. */
export const KEPT = ['architecture', 'adr'];

/** [address, title in English, title in French], in the order of the menu. */
export const GROUPS = [
  ['Start here', 'Pour commencer', [
    ['start/what-volee-is', 'What volee is', 'Ce qu’est volee'],
    ['start/installation', 'Installation', 'Installation'],
    ['start/first-start', 'The first start', 'Le premier démarrage'],
    ['start/first-steps', 'First steps', 'Premiers pas'],
    ['start/how-it-works', 'How it works', 'Comment ça marche'],
    ['start/security', 'Is it safe?', 'Est-ce sans danger ?'],
    ['start/questions', 'Questions', 'Questions'],
  ]],
  ['Every day', 'Tous les jours', [
    ['guides/your-way', 'Your way of working', 'Votre façon de travailler'],
    ['guides/roles', 'Who is who', 'Qui est qui'],
    ['guides/work-with-a-lead', 'Work with a lead', 'Travailler avec un lead'],
    ['guides/answer-an-agent', 'Answer an agent', 'Répondre à un agent'],
    ['guides/read-and-merge', 'Read and merge its work', 'Lire et fusionner'],
    ['guides/ai-review', 'The AI review and the explanation', 'La relecture par IA et l’explication'],
    ['guides/run-a-mission', 'Run a mission', 'Mener une mission'],
    ['guides/give-work', 'Give work to an agent', 'Confier un travail'],
    ['guides/who-does-what', 'Who does what', 'Qui fait quoi'],
    ['guides/good-practice', 'Good practice', 'Les bonnes pratiques'],
    ['guides/when-changes-conflict', 'When two changes conflict', 'Quand deux changements se croisent'],
    ['guides/tidy-up', 'Tidy up', 'Ranger'],
    ['guides/make-it-yours', 'Make it yours', 'Régler volee à votre goût'],
    ['guides/birds', 'The birds, state by state', 'Les oiseaux, état par état'],
    ['guides/troubleshooting', 'When something is wrong', 'Quand ça ne va pas'],
  ]],
  ['Look it up', 'Chercher un détail', [
    ['reference/commands', 'Commands', 'Les commandes'],
    ['reference/keys', 'Keys', 'Les touches'],
    ['reference/signs', 'Signs and words', 'Les signes et les mots'],
    ['reference/settings', 'Settings', 'Les réglages'],
    ['reference/environment', 'Environment variables', 'Les variables d’environnement'],
    ['reference/rules', 'Rules', 'Les règles'],
    ['reference/mcp', 'MCP tools', 'Les outils MCP'],
    ['reference/multiplexers', 'Adapters', 'Adaptateurs'],
    ['reference/agents', 'Agents', 'Les agents'],
    ['reference/code-hosts', 'Code hosts', 'Les hébergeurs de code'],
    ['reference/themes', 'Themes', 'Les thèmes'],
    ['reference/promises', 'The promises in detail', 'Le détail des promesses'],
    ['reference/update', 'Update and go back', 'Mettre à jour, revenir en arrière'],
  ]],
  ['Project', 'Le projet', [
    ['project/whats-new', 'What’s new', 'Les nouveautés'],
    ['project/how-volee-is-tested', 'How volee is tested', 'Comment volee est testé'],
    ['project/how-we-measured', 'How we measured', 'Comment nous avons mesuré'],
    ['project/roadmap', 'Roadmap', 'La feuille de route'],
    ['project/contributing', 'Contributing', 'Contribuer'],
  ]],
];
export const PAGES = GROUPS.flatMap(([, , pages]) => pages.map(([slug]) => slug));

/** Turns to `true` once every page of the menu is written: a missing one then stops the build. */
export const COMPLETE = true;
/** Turns to `true` once every page a user of volee reads is also in French: a page without its
    twin then stops the build. Until then, the French side shows the English one, with a notice. */
export const TRANSLATED = true;
/** How volee is built and how to take part: one page each, in English, for both sides. */
export const englishOnly = (slug) => KEPT.includes(slug.split('/')[0]) || ['project/roadmap', 'project/contributing'].includes(slug.replace(/\/$/, ''));
/** The address of a page, for a reader of that language. */
export const pageIn = (lang, slug) => `${BASE}${lang === 'fr' && !englishOnly(slug) ? 'fr/' : ''}${slug}${slug && '/'}`;
export const written = (slug) => existsSync(`${DOCS}${slug}.md`) || existsSync(`${DOCS}${slug}.mdx`);

/** French puts a space before these signs: it never ends a line. */
export const tied = (text) => text.replace(/ (?=[!?:;»])/g, '\u00a0').replace(/« /g, '«\u00a0');
/** The same in a page, outside its code, its keys and its drawings. */
export function tiedPage(html) {
  let deep = 0;
  return html.split(/(<[^>]*>)/).map((part) => {
    const tag = /^<(\/?)(pre|code|kbd|svg|script|style)\b/.exec(part);
    if (tag) deep += tag[1] ? -1 : 1;
    return deep || part.startsWith('<') ? part : tied(part);
  }).join('');
}

/** In the code of a sentence, a short command stays whole, and so does each short word of a long
    one: `--repo` is never cut after its dashes, in a block of code too. A long word, as a path, may still be cut when its
    line is too narrow. On a phone, the name of a setting goes on after its dot (`docs.css`). */
const whole = (s, most) => s.replace(/&#?\w+;/g, '.').length > most ? s : `<span class="w">${s.replace(/^([a-z]+\.)(?=[a-z_]+$)(?!json$|lua$|toml$|yml$|sh$)/, '$1</span><wbr><span class="w">')}</span>`;
export const words = (html) => html.replace(/<pre[\s\S]*?<\/pre>|<code([^>]*)>([^<]+)<\/code>/g, (all, own, code) => !code ? all.replace(/(?<=<span [^>]*>)--?[\w.-]{1,24}(?=<\/span>)/g, '<span class="w">$&</span>') : /^\w+$/.test(code) ? all
  : `<code${own}>${/&#?\w+;/.test(code) || code.length > 16 ? code.replace(/\S+/g, (w) => whole(w, 24)) : whole(code, 16)}</code>`);

/** The first line `# Title` of a page that has no header of its own. */
export const titleOf = (file) => /^# +(.+)$/m.exec(readFileSync(file, 'utf8'))?.[1].replace(/`/g, '') ?? '';

const link = ([slug, label, fr]) => ({ slug, label, translations: { fr: tied(fr) } });
const decisions = () => readdirSync(SRC + 'adr').filter((f) => /^\d{4}-/.test(f)).sort();

export function sidebar() {
  const missing = PAGES.filter((slug) => !written(slug));
  if (missing.length && COMPLETE) throw new Error(`Pages of the menu that do not exist: ${missing.join(', ')}`);
  const alone = PAGES.filter((slug) => !englishOnly(slug) && written(slug) && !written(`fr/${slug}`));
  if (alone.length) { const said = `Pages without their French twin: ${alone.join(', ')}`; if (TRANSLATED) throw new Error(said); console.warn(said); }
  return [
    ...GROUPS.map(([label, fr, pages]) => ({ label, translations: { fr }, items: pages.filter(([slug]) => written(slug)).map(link) })).filter((g) => g.items.length),
    {
      label: 'How it is built', translations: { fr: 'Comment c’est fait' }, collapsed: true, items: [
        link(['architecture/overview', 'Overview', 'Vue d’ensemble']),
        link(['architecture/daemon', 'The daemon', 'Le daemon']),
        link(['architecture/claude-code', 'Claude Code', 'Claude Code']),
        link(['architecture/git', 'git and the forge', 'git et la forge']),
        link(['adr', 'Decisions', 'Les décisions']),
      ],
    },
  ];
}

/** The pages of the first site, and the page that took over. An anchor listed here goes to
    another page than the rest; any other anchor is kept as it is. */
export const MOVED = {
  'introduction': '',
  'index': null, // the home page answers there already
  'print': '',
  'guide/tour': 'start/first-steps',
  'guide/getting-started': 'start/first-steps',
  'guide/installation': ['start/installation', { 'going-back-to-an-older-version': 'reference/update' }],
  'guide/concepts': 'start/how-it-works',
  'guide/interface': 'reference/keys',
  'guide/shortcuts': 'reference/keys', // published with 0.33.0 and 0.34.0
  'guide/birds': 'guides/birds',
  'guide/decisions': 'guides/read-and-merge',
  'guide/multiplexers': 'reference/multiplexers',
  'guide/configuration': 'reference/settings',
  'guide/cli': 'reference/commands',
  'guide/troubleshooting': 'guides/troubleshooting',
  'reference/rules': 'reference/rules',
  'reference/themes': 'reference/themes',
  'reference/mcp': 'reference/mcp',
  'reference/environment': 'reference/environment',
  'project/roadmap': 'project/roadmap',
  'project/contributing': 'project/contributing',
  'architecture/overview': 'architecture/overview',
  'architecture/daemon': 'architecture/daemon',
  'architecture/claude-code': 'architecture/claude-code',
  'architecture/git': 'architecture/git',
  'adr/README': 'adr',
  'adr/template': 'adr',
};
export function moved() {
  const all = Object.entries(MOVED).filter(([, to]) => to !== null).map(([from, to]) => (Array.isArray(to) ? { from, to: to[0], anchors: to[1] } : { from, to, anchors: {} }));
  for (const f of decisions()) all.push({ from: `adr/${f.slice(0, -3)}`, to: `adr/${f.slice(0, -3).toLowerCase()}`, anchors: {} });
  /* Until every page is written, an old address leads home rather than nowhere. */
  const there = (slug) => (COMPLETE || !PAGES.includes(slug) || written(slug) ? slug : '');
  return all.map(({ from, to, anchors }) => ({ from, to: there(to), anchors: Object.fromEntries(Object.entries(anchors).map(([a, p]) => [a, there(p)])) }));
}
