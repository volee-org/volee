// The four situations of "Your way of working", drawn: you, and who gives work to whom.
// "You" is round. Every agent is the same box, with its role as its name: a lead, a coordinator and a worker are
// all agents. A mission is not an agent: it is a dashed frame around the agents it has. An arrow gives work.
const WORDS = {
  en: {
    you: 'you', agent: 'agent', worker: 'worker', lead: 'lead', coordinator: 'coordinator', mission: 'mission: refunds', an: 'an agent',
    tasks: [['fix', 'the menu'], ['update', 'the packages'], ['correct', 'the guide']], parts: ['in the site', 'in the API'], names: ['refunds', 'search', 'guide'], projects: ['site', 'API'],
    alt: 'With one task, you talk to one agent. With several unrelated tasks, you start one worker for each. With one goal too large for one agent, you open one mission yourself, without a lead: its coordinator shares it out between workers. With several goals, you talk to a lead, which follows all your missions at once: here three, one with a coordinator and two workers, one with a single agent, one over two projects, and there can be more. Lead, coordinator and worker are all agents.',
    titles: ['One task', 'Several unrelated tasks', 'One mission, without a lead', 'A lead and its missions'],
  },
  fr: {
    you: 'vous', agent: 'agent', worker: 'worker', lead: 'lead', coordinator: 'coordinateur', mission: 'mission : refunds', an: 'un agent',
    tasks: [['corriger', 'le menu'], ['mettre à jour', 'les paquets'], ['relire', 'le guide']], parts: ['dans le site', 'dans l’API'], names: ['refunds', 'search', 'guide'], projects: ['site', 'API'],
    alt: 'Avec une seule tâche, vous parlez à un agent. Avec plusieurs tâches sans lien, vous lancez un worker pour chacune. Avec un objectif trop gros pour un seul agent, vous ouvrez vous-même une mission, sans lead : son coordinateur la partage entre des workers. Avec plusieurs objectifs, vous parlez à un lead, qui suit toutes vos missions à la fois : ici trois, une avec un coordinateur et deux workers, une avec un seul agent, une sur deux projets, et il peut y en avoir d’autres. Lead, coordinateur et worker sont tous des agents.',
    titles: ['Une tâche', 'Plusieurs tâches sans lien', 'Une seule mission, sans lead', 'Un lead et ses missions'],
  },
};
const W = 272, H = 232, MID = W / 2, BOX = 84;
/** `small` and `role` are sizes of letters, said here: the style of the drawings is shared with other pages. */
const SIZE = { small: 11, role: 12.5 };
const text = (x, y, s, kind = '') => { const size = kind.split(' ').map((one) => SIZE[one]).find(Boolean); return `<text x="${x}" y="${y}"${kind && ` class="${kind}"`}${size ? ` style="font-size:${size}px"` : ''}>${s}</text>`; };
const you = (w) => `<circle cx="${MID}" cy="26" r="25"/>${text(MID, 31, w.you, 'on')}`;
/** An agent: the same box whatever its role, which is its name, with "agent" under it. */
const box = (w, x, y, role) => `<rect x="${x - BOX / 2}" y="${y}" width="${BOX}" height="38"/>${role === w.agent ? text(x, y + 24, role, 'strong') : text(x, y + 16, role, 'strong role') + text(x, y + 31, w.agent, 'dim small')}`;
/** The same box, small, where there is no room for a name. */
const small = (x, y) => `<rect x="${x - 13}" y="${y}" width="26" height="12"/>`;
/** A mission: a frame around its agents, with its goal as its name. */
const frame = (x, y, width, height, name) => `<rect class="frame" x="${x}" y="${y}" width="${width}" height="${height}" rx="8"/>${text(x + 8, y + 16, name, 'left small')}`;
/** From (x1, y1) down to (x2, y2), square, with its head. */
const arrow = (x1, y1, x2, y2) => { const turn = Math.round((y1 + y2) / 2) - 2; return `<path class="line" d="M${x1} ${y1}${x1 === x2 ? '' : `V${turn}H${x2}`}V${y2 - 7}"/><path class="head" d="M${x2 - 6} ${y2 - 8}h12l-6 7z"/>`; };
const three = [45, MID, W - 45];
const workers = (w, y, tasks) => three.map((x, i) => box(w, x, y, w.worker) + text(x, y + 56, tasks[i][0]) + text(x, y + 72, tasks[i][1])).join('');
/** What a lead follows: three missions, each made its own way, and a sign that there can be more. */
const missions = (w) => {
  const wide = 80, top = 120, tall = 78, lefts = [3, 89, 175], mids = lefts.map((x) => x + wide / 2), thin = (d) => `<path class="link" d="${d}"/>`;
  return mids.map((x) => arrow(MID, 100, x, top)).join('') + lefts.map((x, i) => frame(x, top, wide, tall, w.names[i])).join('')
    + thin(`M${mids[0]} ${top + 36}V${top + 43}M${mids[0] - 19} ${top + 50}V${top + 43}H${mids[0] + 19}V${top + 50}`) + small(mids[0], top + 24) + small(mids[0] - 19, top + 50) + small(mids[0] + 19, top + 50)
    + small(mids[1], top + 36)
    + [-19, 19].map((dx, i) => small(mids[2] + dx, top + 32) + text(mids[2] + dx, top + 60, w.projects[i], 'small')).join('')
    + text(W - 7, top + 44, '…', 'strong') + small(MID - 34, 210) + text(MID - 14, 221, `= ${w.an}`, 'left small');
};

const DRAW = [
  (w) => arrow(MID, 51, MID, 150) + box(w, MID, 150, w.agent),
  (w) => three.map((x) => arrow(MID, 51, x, 146)).join('') + workers(w, 146, w.tasks),
  (w) => `${frame(3, 62, W - 6, H - 64, w.mission)}${arrow(MID, 51, MID, 90)}${[66, W - 66].map((x) => arrow(MID, 128, x, 160)).join('')}${box(w, MID, 90, w.coordinator)}${[66, W - 66].map((x, i) => box(w, x, 160, w.worker) + text(x, 216, w.parts[i])).join('')}`,
  (w) => arrow(MID, 51, MID, 62) + box(w, MID, 62, w.lead) + missions(w),
];
const svg = (inside) => `<svg class="picture who-does" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" aria-hidden="true">${inside}</svg>`;

/** The four drawings, in the order of the page. */
export const panels = (lang) => DRAW.map((draw) => svg(draw(WORDS[lang]) + you(WORDS[lang])));
/** The four together, with a title each, for a page of the documentation. */
export const roles = (lang) => `<figure class="pictures not-content" role="img" aria-label="${WORDS[lang].alt}">${panels(lang).map((p, i) => `<div><b>${WORDS[lang].titles[i]}</b>${p}</div>`).join('')}</figure>`;
/** One of the four alone, for a guide: `<!-- PICTURE: one-mission -->` and `<!-- PICTURE: lead-missions -->`. */
const ALONE = {
  'one-mission': { at: 2, en: 'You open one mission yourself, without a lead: inside the mission, its coordinator shares the goal out between two workers, one in the site and one in the API. Coordinator and workers are agents.', fr: 'Vous ouvrez vous-même une mission, sans lead : dans la mission, son coordinateur partage l’objectif entre deux workers, un dans le site et un dans l’API. Coordinateur et workers sont des agents.' },
  'lead-missions': { at: 3, en: 'You talk to a lead, an agent, which follows all your missions at once: here three, one with a coordinator and two workers, one with a single agent, one over two projects, and there can be more.', fr: 'Vous parlez à un lead, un agent, qui suit toutes vos missions à la fois : ici trois, une avec un coordinateur et deux workers, une avec un seul agent, une sur deux projets, et il peut y en avoir d’autres.' },
};
export const alone = (name, lang) => ALONE[name] && `<figure class="pictures who not-content" role="img" aria-label="${ALONE[name][lang]}">${panels(lang)[ALONE[name].at]}</figure>`;
