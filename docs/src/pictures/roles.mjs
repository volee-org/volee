// The four situations of "Your way of working", drawn: you, and who gives work to whom.
// "You" is round. Every agent is the same box, with its role as its name: a lead, a coordinator and a worker are
// all agents. A mission is not an agent: it is a dashed frame around the agents it has. An arrow gives work.
const WORDS = {
  en: {
    you: 'you', agent: 'agent', worker: 'worker', lead: 'lead', coordinator: 'coordinator', mission: 'mission: refunds',
    tasks: [['fix', 'the menu'], ['update', 'the packages'], ['correct', 'the guide']], parts: ['in the site', 'in the API'], names: ['refunds', 'search', 'guide'],
    alt: 'With one task, you talk to one agent. With several unrelated tasks, you start one worker for each. With one goal too large for one agent, you open one mission yourself, without a lead: its coordinator shares it out between workers. With several goals, you talk to a lead, which follows all your missions at once: here three, one with a coordinator and two workers, one with a single agent, one over two projects, and there can be more. Lead, coordinator and worker are all agents.',
    titles: ['One task', 'Several unrelated tasks', 'One mission, without a lead', 'A lead and its missions'],
  },
  fr: {
    you: 'vous', agent: 'agent', worker: 'worker', lead: 'lead', coordinator: 'coordinateur', mission: 'mission : refunds',
    tasks: [['corriger', 'le menu'], ['mettre à jour', 'les paquets'], ['relire', 'le guide']], parts: ['dans le site', 'dans l’API'], names: ['refunds', 'search', 'guide'],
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
/** A mission: a frame around its agents, with its goal as its name. */
const frame = (x, y, width, height, name) => `<rect class="frame" x="${x}" y="${y}" width="${width}" height="${height}" rx="8"/>${text(x + 8, y + 16, name, 'left small')}`;
/** From (x1, y1) down to (x2, y2), square, with its head. */
const arrow = (x1, y1, x2, y2) => { const turn = Math.round((y1 + y2) / 2) - 2; return `<path class="line" d="M${x1} ${y1}${x1 === x2 ? '' : `V${turn}H${x2}`}V${y2 - 7}"/><path class="head" d="M${x2 - 6} ${y2 - 8}h12l-6 7z"/>`; };
const three = [45, MID, W - 45];
const workers = (w, y, tasks) => three.map((x, i) => box(w, x, y, w.worker) + text(x, y + 56, tasks[i][0]) + text(x, y + 72, tasks[i][1])).join('');
/** What is inside each of the three missions a lead follows, from the top left corner of its frame: each made
    its own way. `tall` is the height it needs. */
const INSIDE = [
  { tall: 150, draw: (w, x, y, wide) => { const mid = x + wide / 2; return [mid - 52, mid + 52].map((to) => arrow(mid, y + 64, to, y + 98)).join('') + box(w, mid, y + 26, w.coordinator) + [mid - 52, mid + 52].map((at) => box(w, at, y + 98, w.worker)).join(''); } },
  { tall: 88, draw: (w, x, y, wide) => box(w, x + wide / 2, y + 34, w.agent) },
  { tall: 110, draw: (w, x, y, wide) => [-52, 52].map((dx, i) => box(w, x + wide / 2 + dx, y + 34, w.worker) + text(x + wide / 2 + dx, y + 92, w.parts[i])).join('') },
];
/** A lead and its missions, side by side: the fourth drawing, wide enough for the words of every agent. */
const beside = (w) => {
  const wide = 208, top = 134, lefts = [8, 230, 452], width = 700, mid = width / 2;
  const inside = `<circle cx="${mid}" cy="26" r="25"/>${text(mid, 31, w.you, 'on')}${arrow(mid, 51, mid, 66)}`
    + lefts.map((x) => arrow(mid, 104, x + wide / 2, top)).join('') + box(w, mid, 66, w.lead)
    + lefts.map((x, i) => frame(x, top, wide, 150, w.names[i]) + INSIDE[i].draw(w, x, top, wide)).join('') + text(682, top + 80, '…', 'strong');
  return `<svg class="picture beside" viewBox="0 0 ${width} 292" width="${width}" height="292" aria-hidden="true">${inside}</svg>`;
};
/** The same for a phone: the lead above all, the missions one under the other. */
const under = (w) => {
  const x = 30, wide = W - x - 3, trunk = 12;
  let y = 118, inside = '';
  for (const [i, one] of INSIDE.entries()) {
    const at = y + one.tall / 2;
    inside += `<path class="line" d="M${trunk} ${at}H${x - 7}"/><path class="head" d="M${x - 8} ${at - 6}v12l7-6z"/>` + frame(x, y, wide, one.tall, w.names[i]) + one.draw(w, x, y, wide);
    y += one.tall + 12;
  }
  const end = y - 12 - INSIDE.at(-1).tall / 2;
  inside = `${arrow(MID, 51, MID, 62)}<path class="line" d="M${MID - BOX / 2} 81H${trunk}V${end}"/>${box(w, MID, 62, w.lead)}${inside}${text(x + wide / 2, y + 8, '…', 'strong')}${you(w)}`;
  return `<svg class="picture under" viewBox="0 0 ${W} ${y + 16}" width="${W}" height="${y + 16}" aria-hidden="true">${inside}</svg>`;
};

const DRAW = [
  (w) => arrow(MID, 51, MID, 150) + box(w, MID, 150, w.agent),
  (w) => three.map((x) => arrow(MID, 51, x, 146)).join('') + workers(w, 146, w.tasks),
  (w) => `${frame(3, 62, W - 6, H - 64, w.mission)}${arrow(MID, 51, MID, 90)}${[66, W - 66].map((x) => arrow(MID, 128, x, 160)).join('')}${box(w, MID, 90, w.coordinator)}${[66, W - 66].map((x, i) => box(w, x, 160, w.worker) + text(x, 216, w.parts[i])).join('')}`,
];
const svg = (inside) => `<svg class="picture who-does" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" aria-hidden="true">${inside}</svg>`;

/** The three drawings that stand side by side on the home page: one task, several tasks, one mission without a lead. */
export const panels = (lang) => DRAW.map((draw) => svg(draw(WORDS[lang]) + you(WORDS[lang])));
/** A lead and its missions, twice: side by side, and one under the other for a phone. The page shows one of them. */
export const leadMissions = (lang) => beside(WORDS[lang]) + under(WORDS[lang]);
/** The four together, with a title each, for a page of the documentation. */
export const roles = (lang) => `<figure class="pictures not-content" role="img" aria-label="${WORDS[lang].alt}">${[...panels(lang), under(WORDS[lang])].map((p, i) => `<div><b>${WORDS[lang].titles[i]}</b>${p}</div>`).join('')}</figure>`;
/** One drawing alone, for a guide: `<!-- PICTURE: one-mission -->` and `<!-- PICTURE: lead-missions -->`. */
const ALONE = {
  'one-mission': { draw: (lang) => panels(lang)[2], en: 'You open one mission yourself, without a lead: inside the mission, its coordinator shares the goal out between two workers, one in the site and one in the API. Coordinator and workers are agents.', fr: 'Vous ouvrez vous-même une mission, sans lead : dans la mission, son coordinateur partage l’objectif entre deux workers, un dans le site et un dans l’API. Coordinateur et workers sont des agents.' },
  'lead-missions': { draw: leadMissions, en: 'You talk to a lead, an agent, which follows all your missions at once. Here three: refunds, with a coordinator and two workers; search, with a single agent; guide, with two workers, one in the site and one in the API. There can be more. Every one of them is an agent.', fr: 'Vous parlez à un lead, un agent, qui suit toutes vos missions à la fois. Ici trois : refunds, avec un coordinateur et deux workers ; search, avec un seul agent ; guide, avec deux workers, un dans le site et un dans l’API. Il peut y en avoir d’autres. Chacun est un agent.' },
};
export const said = (name, lang) => ALONE[name][lang];
/* In a guide the page has no style for the two shapes of the lead's drawing: it comes with the figure. */
const SHAPES = '<style>.who .beside{display:block;width:100%;height:auto}.who .under{display:none}@media (max-width:760px){.who .beside{display:none}.who .under{display:block;margin-inline:auto}}</style>';
export const alone = (name, lang) => ALONE[name] && `<figure class="pictures who not-content" role="img" aria-label="${ALONE[name][lang]}">${name === 'lead-missions' ? SHAPES : ''}${ALONE[name].draw(lang)}</figure>`;
