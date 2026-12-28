// Who does what, from the code to the main branch: the picture of guides/who-does-what.md.
// An agent is an AI, volee is a program, and you are between the two. The dashed line is the
// exception, and it goes around both. Twice the same drawing: side by side, and one under the
// other for a phone.
const WORDS = {
  en: {
    agent: ['your agent', 'an AI'], you: 'you', volee: ['volee', 'a program, no AI'], main: ['your main branch'],
    does: [['writes the code,', 'commits in its own copy'], ['read the change,', 'and say yes'], ['checks the branch,', 'merges it;', 'on another yes, tidies up']],
    around: ['an agent can also run git itself,', 'without going through volee'],
    alt: 'Your agent, an AI, writes the code and commits in its own copy. You read the change and say yes. volee, a program with no AI, checks the branch and merges it into your main branch; on another yes, it tidies up. A lead you asked can give both of these too. Your automatic merging rules can give only the first, if you turned them on. The exception: an agent can also run git itself, without going through volee.',
  },
  fr: {
    agent: ['votre agent', 'une IA'], you: 'vous', volee: ['volee', 'un programme, sans IA'], main: ['votre branche principale'],
    does: [['écrit le code, fait', 'ses commits dans sa copie'], ['lisez le changement', 'et dites oui'], ['contrôle la branche,', 'la fusionne ;', 'après un autre oui, range']],
    around: ['un agent peut aussi lancer git lui-même,', 'sans passer par volee'],
    alt: 'Votre agent, une IA, écrit le code et fait ses commits dans sa copie. Vous lisez le changement et dites oui. volee, un programme sans IA, contrôle la branche et la fusionne dans votre branche principale ; après un autre oui, il range. Un lead à qui vous l’avez demandé peut aussi donner ces deux accords. Vos règles de fusion automatique ne peuvent donner que le premier, si vous les avez activées. L’exception : un agent peut aussi lancer git lui-même, sans passer par volee.',
  },
};
const text = (x, y, s, kind = '') => `<text x="${x}" y="${y}"${kind && ` class="${kind}"`}>${s}</text>`;
const lines = (x, y, list) => list.map((s, i) => text(x, y + i * 17, s)).join('');
const box = (x, y, w, [name, what], kind = '') => `<rect class="${kind}" x="${x - w / 2}" y="${y}" width="${w}" height="48"/>${text(x, y + (what ? 21 : 29), name, 'strong')}${what ? text(x, y + 38, what, 'dim') : ''}`;
const you = (x, y, w) => `<circle cx="${x}" cy="${y}" r="27"/>${text(x, y + 5, w.you, 'on')}`;
const right = (x1, x2, y) => `<path class="line" d="M${x1} ${y}H${x2 - 7}"/><path class="head" d="M${x2 - 8} ${y - 6}v12l7-6z"/>`;
const down = (x, y1, y2) => `<path class="line" d="M${x} ${y1}V${y2 - 7}"/><path class="head" d="M${x - 6} ${y2 - 8}h12l-6 7z"/>`;
const svg = (kind, w, h, inside) => `<svg class="picture ${kind}" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" aria-hidden="true">${inside}</svg>`;

const beside = (w) => svg('beside', 700, 190, `<path class="around" d="M84 70V34H605V63"/><path class="head" d="M599 62h12l-6 7z"/>${text(344, 24, w.around.join(' '))}
${right(154, 213, 94)}${right(267, 318, 94)}${right(479, 518, 94)}${box(84, 70, 140, w.agent)}${you(240, 94, w)}${box(399, 70, 160, w.volee, 'chief')}${box(605, 70, 174, w.main)}
${lines(84, 142, w.does[0])}${lines(240, 142, w.does[1])}${lines(399, 142, w.does[2])}`);
const under = (w) => svg('under', 272, 512, `<path class="around" d="M212 26H252V417H219"/><path class="head" d="M220 411v12l-7-6z"/>
${down(116, 96, 122)}${down(116, 222, 250)}${down(116, 362, 392)}${box(116, 2, 190, w.agent)}${lines(116, 70, w.does[0])}${you(116, 150, w)}${lines(116, 196, w.does[1])}${box(116, 251, 190, w.volee, 'chief')}${lines(116, 319, w.does[2])}${box(116, 393, 190, w.main)}
<path class="around" d="M116 461h40"/>${lines(136, 483, w.around)}`);

export const whoDoesWhat = (lang) => `<figure class="pictures who not-content" role="img" aria-label="${WORDS[lang].alt}">${beside(WORDS[lang])}${under(WORDS[lang])}</figure>`;
