// The four situations of the page "Roles", drawn: you, and who gives work to whom.
// "You" is round, an agent is a box, an arrow gives work. The words are the page's.
const WORDS = {
  en: {
    you: 'you', agent: 'agent', worker: 'worker', lead: 'lead', coordinator: 'coordinator', mission: 'mission: refunds',
    tasks: [['fix', 'the menu'], ['update', 'the packages'], ['correct', 'the guide']], goals: [['refunds', ''], ['a faster', 'search'], ['new', 'packages']], parts: ['in the site', 'in the API'],
    alt: 'With one task, you talk to one agent. With several unrelated tasks, you start one worker for each. With a lead, you talk to it only, and it starts the workers. With one big goal, a coordinator splits it between workers, inside one mission.',
    titles: ['One task', 'Several unrelated tasks', 'Several goals, for days', 'One big goal'],
  },
  fr: {
    you: 'vous', agent: 'agent', worker: 'worker', lead: 'lead', coordinator: 'coordinateur', mission: 'mission : refunds',
    tasks: [['corriger', 'le menu'], ['mettre à jour', 'les paquets'], ['relire', 'le guide']], goals: [['rembourser', ''], ['chercher', 'plus vite'], ['nouveaux', 'paquets']], parts: ['dans le site', 'dans l’API'],
    alt: 'Avec une seule tâche, vous parlez à un agent. Avec plusieurs tâches sans lien, vous lancez un worker pour chacune. Avec un lead, vous ne parlez qu’à lui et il lance les workers. Avec un gros objectif, un coordinateur le partage entre des workers, dans une seule mission.',
    titles: ['Une tâche', 'Plusieurs tâches sans lien', 'Plusieurs objectifs, sur plusieurs jours', 'Un gros objectif'],
  },
};
const W = 272, H = 232, MID = W / 2;
const text = (x, y, s, kind = '') => `<text x="${x}" y="${y}"${kind && ` class="${kind}"`}>${s}</text>`;
const you = (w) => `<circle cx="${MID}" cy="26" r="25"/>${text(MID, 31, w.you, 'on')}`;
const box = (x, y, s, kind = 'worker', width = 80) => `<rect class="${kind}" x="${x - width / 2}" y="${y}" width="${width}" height="34"/>${text(x, y + 22, s, 'strong')}`;
/** From (x1, y1) down to (x2, y2), square, with its head. */
const arrow = (x1, y1, x2, y2) => { const turn = Math.round((y1 + y2) / 2) - 2; return `<path class="line" d="M${x1} ${y1}${x1 === x2 ? '' : `V${turn}H${x2}`}V${y2 - 7}"/><path class="head" d="M${x2 - 6} ${y2 - 8}h12l-6 7z"/>`; };
const three = [46, MID, W - 46];
const workers = (w, y, tasks) => three.map((x, i) => box(x, y, w.worker) + text(x, y + 52, tasks[i][0]) + text(x, y + 68, tasks[i][1])).join('');

const DRAW = [
  (w) => arrow(MID, 51, MID, 150) + box(MID, 150, w.agent),
  (w) => three.map((x) => arrow(MID, 51, x, 150)).join('') + workers(w, 150, w.tasks),
  (w) => arrow(MID, 51, MID, 80) + three.map((x) => arrow(MID, 114, x, 150)).join('') + box(MID, 80, w.lead, 'chief') + workers(w, 150, w.goals),
  (w) => `<rect class="frame" x="3" y="62" width="${W - 6}" height="${H - 64}"/>${text(12, 80, w.mission, 'left')}${arrow(MID, 51, MID, 90)}${[66, W - 66].map((x) => arrow(MID, 124, x, 160)).join('')}<path class="link" d="M106 177H${W - 106}"/>${box(MID, 90, w.coordinator, 'chief', 112)}${[66, W - 66].map((x, i) => box(x, 160, w.worker) + text(x, 214, w.parts[i])).join('')}`,
];
const svg = (inside) => `<svg class="picture who-does" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" aria-hidden="true">${inside}</svg>`;

/** The four drawings, in the order of the page. */
export const panels = (lang) => DRAW.map((draw) => svg(draw(WORDS[lang]) + you(WORDS[lang])));
/** The four together, with a title each, for a page of the documentation. */
export const roles = (lang) => `<figure class="pictures not-content" role="img" aria-label="${WORDS[lang].alt}">${panels(lang).map((p, i) => `<div><b>${WORDS[lang].titles[i]}</b>${p}</div>`).join('')}</figure>`;
