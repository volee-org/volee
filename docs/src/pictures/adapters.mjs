// What volee works with: the second picture of start/how-it-works.md. volee is in the middle; each
// small square on its edge is an adapter, tied to one tool. Only what works is drawn: an empty box
// would read as a promise. Twice the same drawing: a wide one, and a narrow one for a phone.
const TOOLS = { ai: ['Claude Code'], terminals: ['Rex', 'tmux', 'tuios', 'herdr'], hosts: ['GitHub'] };
const WORDS = {
  en: {
    ai: 'AI tools', terminals: 'Terminals', hosts: 'Code hosts', adapter: 'adapter',
    alt: 'volee is in the middle. Around it, an adapter for each tool. AI tools: Claude Code. Terminals: Rex, tmux, tuios and herdr. Code hosts: GitHub.',
    says: 'One adapter for each tool. In a terminal that is not here, volee works all the same.',
  },
  fr: {
    ai: 'Outils d’IA', terminals: 'Terminaux', hosts: 'Hébergeurs de code', adapter: 'adaptateur',
    alt: 'volee est au milieu. Autour, un adaptateur pour chaque outil. Outils d’IA : Claude Code. Terminaux : Rex, tmux, tuios et herdr. Hébergeurs de code : GitHub.',
    says: 'Un adaptateur pour chaque outil. Dans un terminal qui n’est pas ici, volee marche quand même.',
  },
};
const text = (x, y, s, kind = '') => `<text x="${x}" y="${y}"${kind && ` class="${kind}"`}>${s}</text>`;
const box = (x, y, w, h, name, kind = '') => `<rect class="${kind}" x="${x - w / 2}" y="${y}" width="${w}" height="${h}"/>${text(x, y + h / 2 + 5, name, 'strong')}`;
const plug = (x, y) => `<rect class="plug" x="${x - 6}" y="${y - 6}" width="12" height="12"/>`;
const line = (d) => `<path class="line" d="${d}"/>`;
const svg = (kind, w, h, inside) => `<svg class="picture ${kind}" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" aria-hidden="true">${inside}</svg>`;

const four = [51, 95, 139, 183];
const beside = (w) => svg('beside', 700, 300, `${line('M150 117H270')}${line('M350 204V256')}${four.map((y) => line(`M430 ${y}H550`)).join('')}
${text(76, 86, w.ai, 'dim')}${box(76, 98, 148, 38, TOOLS.ai[0])}${text(208, 107, w.adapter, 'dim')}
${text(620, 20, w.terminals, 'dim')}${TOOLS.terminals.map((name, i) => box(620, four[i] - 17, 140, 34, name)).join('')}
${text(432, 280, w.hosts, 'left dim')}${box(350, 256, 148, 38, TOOLS.hosts[0])}
${box(350, 30, 160, 174, 'volee', 'chief')}${plug(270, 117)}${four.map((y) => plug(430, y)).join('')}${plug(350, 204)}`);
const row = [31, 101, 171, 241];
const under = (w) => svg('under', 272, 270, `${line('M66 64V116')}${line('M206 64V116')}${row.map((x) => line(`M${x} 168V212`)).join('')}
${text(66, 14, w.ai, 'dim')}${box(66, 26, 124, 38, TOOLS.ai[0])}${text(206, 14, w.hosts, 'dim')}${box(206, 26, 124, 38, TOOLS.hosts[0])}
${box(136, 116, 268, 52, 'volee', 'chief')}${text(76, 96, w.adapter, 'left dim')}
${TOOLS.terminals.map((name, i) => box(row[i], 212, 60, 34, name)).join('')}${text(136, 266, w.terminals, 'dim')}
${[66, 206].map((x) => plug(x, 116)).join('')}${row.map((x) => plug(x, 168)).join('')}`);

export const adapters = (lang) => `<figure class="pictures who not-content"><div role="img" aria-label="${WORDS[lang].alt}">${beside(WORDS[lang])}${under(WORDS[lang])}</div><figcaption>${WORDS[lang].says}</figcaption></figure>`;
